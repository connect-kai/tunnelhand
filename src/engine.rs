//! Keeps what runs the same as what the user wants. One thread looks at every tunnel, compares it
//! with the settings, and starts or stops the tunnel client's own runtimes; those carry the
//! traffic and outlive this app if it dies.

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    client::{self, Client, Found, Health, Problem, Snapshot, Trouble},
    clock,
    config::{Config, Kind, Tunnel},
    vault::{self, Vault},
};

/// How often a connected tunnel is looked at, and one on its way.
const CALM: Duration = Duration::from_secs(5);
const BUSY: Duration = Duration::from_millis(700);
/// A runtime that has not reached OpenAI by then is started again.
const PATIENCE: Duration = Duration::from_secs(60);
/// After waking, a poll that was open before is mostly dead without knowing it. If nothing was heard
/// by then, a new start is faster than waiting for it to give up.
const WAKING: Duration = Duration::from_secs(10);
/// Starts in a row that led nowhere before the user is told.
const TRIES: u32 = 4;
const KEPT_EVENTS: usize = 40;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// Seconds since 1970.
    pub at: u64,
    pub words: String,
}

/// The three things a connection needs, in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Check {
    #[default]
    Waiting,
    Doing,
    Good,
    Bad,
}

/// What the interface shows of one tunnel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub phase: Phase,
    /// Since when it is connected, in seconds since 1970.
    pub since: u64,
    pub problem: Option<Problem>,
    pub checks: [Check; 3],
    /// The MCP server was used, and called itself this.
    pub server: String,
    /// A command that nobody asked anything yet has not shown whether it answers.
    pub unproven: bool,
    pub events: Vec<Event>,
}

pub enum Order {
    Settings(Box<Config>),
    /// Start it again, now, whatever happened before.
    Reconnect(String),
    ReconnectAll,
    Woke,
    Online(bool),
    /// Look for the client again.
    Look,
    /// Download the client.
    Get,
    /// Is there a newer client, if this app got the one in use?
    Renew,
    /// Secrets to keep, then what to do with the answer.
    Keep(
        Vec<(String, Option<String>)>,
        Box<dyn FnOnce(Result<(), String>) + Send>,
    ),
    Find,
    /// Disconnect everything, then say so.
    Leave(tokio::sync::oneshot::Sender<()>),
    Done(Done),
}

pub enum Done {
    Started(String, Tunnel, Result<(), Problem>),
    Stopped(String, Result<(), String>),
    Client(client::State),
    Found(Vec<Found>),
}

pub enum News {
    Live(BTreeMap<String, Live>),
    Client(client::State),
    Found(Vec<Found>),
}

/// One tunnel, as this thread knows it.
#[derive(Default)]
struct Run {
    live: Live,
    /// What the runtime was started with. `None` for one found running: it is taken as it is.
    started: Option<Tunnel>,
    /// The client is starting or stopping it now.
    working: bool,
    /// Stop it before it starts again.
    replace: bool,
    /// Its alias before the user changed it: that runtime goes first.
    retired: Option<String>,
    /// Starts since it was last connected.
    tries: u32,
    next: Option<Instant>,
    /// Since when it runs without reaching OpenAI.
    waiting: Option<Instant>,
    /// It was connected before, or was meant to be when the app opened.
    again: bool,
    /// Why it was interrupted, for the event that says it is back.
    cause: &'static str,
    lost: Option<Instant>,
    /// The last answer from OpenAI before the Mac slept.
    slept: Option<(Instant, String)>,
}

impl Run {
    fn say(&mut self, words: impl Into<String>) {
        self.live.events.insert(
            0,
            Event {
                at: clock::now(),
                words: words.into(),
            },
        );
        self.live.events.truncate(KEPT_EVENTS);
    }

    fn on_its_way(&mut self, checks: [Check; 3]) {
        self.live.phase = if self.again {
            Phase::Reconnecting
        } else {
            Phase::Connecting
        };
        self.live.problem = None;
        self.live.checks = checks;
    }

    fn fail(&mut self, problem: Problem) {
        use Check::{Bad, Good, Waiting};
        self.live.checks = match problem.trouble {
            Trouble::NoClient | Trouble::InUse | Trouble::Unknown => [Bad, Waiting, Waiting],
            Trouble::NoKey | Trouble::Keychain | Trouble::KeyRefused | Trouble::NoTunnel => {
                [Good, Bad, Waiting]
            }
            Trouble::NoCommand
            | Trouble::SecretInCommand
            | Trouble::ServerSilent
            | Trouble::ServerStopped => [Good, Good, Bad],
        };
        if self.live.phase != Phase::Failed || self.live.problem.as_ref() != Some(&problem) {
            self.say(crate::words::problem(&problem).0);
        }
        self.live.phase = Phase::Failed;
        self.live.problem = Some(problem);
        self.lost.get_or_insert_with(Instant::now);
    }

    fn interrupted(&mut self, cause: &'static str) {
        if self.lost.is_none() {
            self.lost = Some(Instant::now());
            self.cause = cause;
        }
    }

    /// It is connected; `uptime` is for how long the client runs.
    fn arrived(&mut self, uptime: u64) {
        // It ran before the app opened, so nothing happened now.
        let taken_over = !self.again && self.tries == 0 && self.lost.is_none();
        if self.live.phase != Phase::Connected && taken_over {
            self.live.since = clock::now().saturating_sub(uptime);
        } else if self.live.phase != Phase::Connected {
            let words = match self.lost.filter(|_| self.again) {
                Some(lost) => {
                    let took = clock::span(lost.elapsed().as_secs().max(1));
                    format!("Reconnected in {took}{}", self.cause)
                }
                None => "Connected".to_owned(),
            };
            self.say(words);
            self.live.since = clock::now();
        }
        self.live.phase = Phase::Connected;
        self.live.problem = None;
        self.again = true;
        self.tries = 0;
        self.next = None;
        self.waiting = None;
        self.lost = None;
        self.cause = "";
    }
}

/// How long to wait before start number `tries`.
fn pause(tries: u32) -> Duration {
    Duration::from_secs(match tries {
        0 => 0,
        1 => 2,
        2 => 5,
        3 => 15,
        4 => 60,
        _ => 300,
    })
}

struct Engine {
    config: Config,
    runs: BTreeMap<String, Run>,
    client: client::State,
    online: bool,
    folder: PathBuf,
    vault: Arc<Vault>,
    back: mpsc::Sender<Order>,
    news: UnboundedSender<News>,
    told: BTreeMap<String, Live>,
    leaving: Option<tokio::sync::oneshot::Sender<()>>,
}

/// Starts the thread; it ends with the app.
pub fn run(folder: PathBuf, vault: Arc<Vault>, news: UnboundedSender<News>) -> mpsc::Sender<Order> {
    let (send, orders) = mpsc::channel();
    let engine = Engine {
        config: Config::default(),
        runs: BTreeMap::new(),
        client: client::State::Looking,
        online: true,
        folder,
        vault,
        back: send.clone(),
        news,
        told: BTreeMap::new(),
        leaving: None,
    };
    std::thread::Builder::new()
        .name("tunnels".into())
        .spawn(move || engine.live(&orders))
        .expect("a thread");
    send
}

impl Engine {
    fn live(mut self, orders: &mpsc::Receiver<Order>) {
        for (id, events) in read_events(&self.folder) {
            self.runs.entry(id).or_default().live.events = events;
        }
        loop {
            let calm = self.runs.values().all(|r| {
                !r.working
                    && matches!(
                        r.live.phase,
                        Phase::Connected | Phase::Disconnected | Phase::Failed
                    )
            });
            match orders.recv_timeout(if calm { CALM } else { BUSY }) {
                Ok(order) => {
                    self.take(order);
                    while let Ok(order) = orders.try_recv() {
                        self.take(order);
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
            self.look();
        }
    }

    fn aside(&self, work: impl FnOnce() -> Done + Send + 'static) {
        let back = self.back.clone();
        std::thread::spawn(move || {
            let _ = back.send(Order::Done(work()));
        });
    }

    fn take(&mut self, order: Order) {
        match order {
            Order::Settings(config) => {
                let chosen =
                    config.client != self.config.client || self.client == client::State::Looking;
                for tunnel in &config.tunnels {
                    let known = self.config.tunnel(&tunnel.id).is_some();
                    let run = self.runs.entry(tunnel.id.clone()).or_default();
                    if let Some(old) = self.config.tunnel(&tunnel.id).map(|t| &t.alias)
                        && *old != tunnel.alias
                    {
                        run.retired.get_or_insert_with(|| old.clone());
                    }
                    // A change may be what a failed one waited for.
                    if known && self.config.tunnel(&tunnel.id) != Some(tunnel) {
                        run.tries = 0;
                        run.next = None;
                        if run.live.phase == Phase::Failed {
                            run.live.phase = Phase::Connecting;
                            run.live.problem = None;
                        }
                    }
                }
                self.remove_missing(&config);
                // After an update macOS asks whether this app may read its Keychain item. Better at
                // once than when a connection drops and nobody is there to answer.
                if self.config.tunnels.is_empty() && config.tunnels.iter().any(|t| t.on) {
                    let vault = self.vault.clone();
                    std::thread::spawn(move || vault.get(""));
                }
                self.config = *config;
                if chosen {
                    self.take(Order::Look);
                }
            }
            Order::Reconnect(id) => self.again(&id, ""),
            Order::ReconnectAll => {
                for id in self.on() {
                    self.again(&id, "");
                }
            }
            Order::Woke => {
                for id in self.on() {
                    let run = self.runs.entry(id).or_default();
                    run.next = None;
                    run.tries = 0;
                    if run.live.phase == Phase::Connected {
                        run.slept = Some((Instant::now(), String::new()));
                    }
                    run.interrupted(" after this Mac woke up");
                }
            }
            Order::Online(online) => {
                if online && !self.online {
                    for run in self.runs.values_mut() {
                        run.next = None;
                        run.tries = 0;
                        run.waiting = None;
                    }
                }
                self.online = online;
            }
            Order::Look => {
                let (chosen, folder) = (self.config.client.clone(), self.folder.clone());
                self.aside(move || Done::Client(client::look(&chosen, &folder)));
            }
            Order::Get => self.get(None),
            Order::Renew => {
                if let client::State::Ready(Client {
                    version,
                    ours: true,
                    ..
                }) = &self.client
                {
                    self.get(Some(version.clone()));
                }
            }
            Order::Keep(changes, answer) => {
                let vault = self.vault.clone();
                std::thread::spawn(move || answer(vault.change(changes)));
            }
            Order::Find => self.aside(|| Done::Found(client::found())),
            Order::Leave(ready) => {
                self.leaving = Some(ready);
            }
            Order::Done(done) => self.done(done),
        }
    }

    fn done(&mut self, done: Done) {
        match done {
            Done::Started(id, with, result) => {
                let Some(run) = self.runs.get_mut(&id) else {
                    // Removed while it started.
                    return self.retire(&with.alias, |_| {});
                };
                run.working = false;
                run.started = Some(with);
                run.waiting = Some(Instant::now());
                if let Err(problem) = result {
                    let lasting = problem.trouble != Trouble::Unknown;
                    run.tries = if lasting { TRIES } else { run.tries };
                    run.next = Some(Instant::now() + pause(run.tries + 1));
                    if lasting || run.tries >= TRIES {
                        run.fail(problem);
                    }
                }
            }
            Done::Stopped(id, result) => {
                let Some(run) = self.runs.get_mut(&id) else {
                    return;
                };
                run.working = false;
                match result {
                    Ok(()) => {
                        run.replace = false;
                        run.started = None;
                        run.waiting = None;
                    }
                    Err(why) => {
                        log::warn!("a tunnel could not be stopped: {why}");
                        run.next = Some(Instant::now() + Duration::from_secs(5));
                    }
                }
            }
            Done::Client(state) => {
                self.client = state.clone();
                let _ = self.news.send(News::Client(state));
                for run in self.runs.values_mut() {
                    if run
                        .live
                        .problem
                        .as_ref()
                        .is_some_and(|p| p.trouble == Trouble::NoClient)
                    {
                        run.next = None;
                        run.live.phase = Phase::Connecting;
                    }
                }
            }
            Done::Found(found) => {
                let _ = self.news.send(News::Found(found));
            }
        }
    }

    fn on(&self) -> Vec<String> {
        let on = self.config.tunnels.iter().filter(|t| t.on);
        on.map(|t| t.id.clone()).collect()
    }

    fn again(&mut self, id: &str, cause: &'static str) {
        let run = self.runs.entry(id.to_owned()).or_default();
        run.tries = 0;
        run.next = None;
        run.replace = true;
        run.slept = None;
        run.lost = None;
        run.interrupted(cause);
        run.live.phase = if run.again {
            Phase::Reconnecting
        } else {
            Phase::Connecting
        };
        run.live.problem = None;
    }

    fn remove_missing(&mut self, next: &Config) {
        for tunnel in &self.config.tunnels {
            if next.tunnel(&tunnel.id).is_some() {
                continue;
            }
            self.runs.remove(&tunnel.id);
            self.retire(&tunnel.alias, |_| {});
        }
    }

    /// Stops the runtime of `alias` and makes the tunnel client forget it.
    fn retire(&self, alias: &str, then: impl FnOnce(Result<(), String>) + Send + 'static) {
        let client::State::Ready(client) = &self.client else {
            return;
        };
        let (client, alias) = (client.clone(), alias.to_owned());
        std::thread::spawn(move || {
            let done = client::stop(&client, &alias);
            match &done {
                Ok(()) => client::forget(&client, &alias),
                Err(why) => log::warn!("{alias} could not be stopped: {why}"),
            }
            then(done);
        });
    }

    /// Downloads the client in the background, unless `has` is the newest.
    fn get(&mut self, has: Option<String>) {
        if matches!(self.client, client::State::Getting(_)) {
            return;
        }
        let quiet = has.is_some();
        if !quiet {
            self.client = client::State::Getting(0);
            let _ = self.news.send(News::Client(self.client.clone()));
        }
        let (folder, news, chosen) = (
            self.folder.clone(),
            self.news.clone(),
            self.config.client.clone(),
        );
        self.aside(move || {
            let progress = |p| {
                if !quiet {
                    let _ = news.send(News::Client(client::State::Getting(p)));
                }
            };
            Done::Client(match client::get(&folder, has.as_deref(), progress) {
                Ok(Some(client)) => client::State::Ready(client),
                Ok(None) => client::look(&chosen, &folder),
                Err(why) if quiet => {
                    log::warn!("the tunnel client was not renewed: {why}");
                    client::look(&chosen, &folder)
                }
                Err(why) => client::State::Failed(why),
            })
        });
    }

    fn look(&mut self) {
        let client = match &self.client {
            client::State::Ready(client) => Ok(client.clone()),
            // Not known yet.
            client::State::Looking | client::State::Getting(_) => Err(false),
            _ => Err(true),
        };
        for tunnel in self.config.tunnels.clone() {
            let mut run = self.runs.remove(&tunnel.id).unwrap_or_default();
            if !run.working {
                self.step(&tunnel, &mut run, &client);
            }
            self.runs.insert(tunnel.id, run);
        }
        self.tell();
        if self.leaving.is_some()
            && self
                .runs
                .values()
                .all(|r| !r.working && r.live.phase == Phase::Disconnected)
        {
            self.leaving.take().map(|ready| ready.send(()));
        }
    }

    fn step(&mut self, tunnel: &Tunnel, run: &mut Run, client: &Result<Client, bool>) {
        use Check::{Bad, Doing, Good, Waiting};
        let now = Instant::now();
        if client.is_ok()
            && let Some(old) = run.retired.take()
        {
            run.working = true;
            let (back, id) = (self.back.clone(), tunnel.id.clone());
            return self.retire(&old, move |done| {
                let _ = back.send(Order::Done(Done::Stopped(id, done)));
            });
        }
        let health = client::health(&tunnel.alias);

        if !tunnel.on || self.leaving.is_some() {
            if health != Health::Down
                && let Ok(client) = client
                && run.next.is_none_or(|n| n <= now)
            {
                run.working = true;
                self.stop(tunnel, client);
                return;
            }
            if !tunnel.on && run.live.phase != Phase::Disconnected {
                run.say("Disconnected by you");
            }
            let events = std::mem::take(&mut run.live.events);
            *run = Run::default();
            run.live.events = events;
            return;
        }

        let changed = run.started.as_ref().is_some_and(|s| !s.connects_as(tunnel));
        let up = match health {
            Health::Up(s) if !run.replace && !changed => Some(s),
            Health::Down => None,
            Health::Silent
                if !run.replace
                    && !changed
                    && run
                        .waiting
                        .is_none_or(|w| w.elapsed() < Duration::from_secs(20)) =>
            {
                run.waiting.get_or_insert(now);
                run.on_its_way([Doing, Waiting, Waiting]);
                return;
            }
            // It has to go before it starts again.
            _ => {
                if let Ok(client) = client {
                    run.interrupted("");
                    // A failed one that is tried again stays failed until that worked.
                    if run.live.phase != Phase::Failed {
                        run.on_its_way([Doing, Waiting, Waiting]);
                    }
                    run.working = true;
                    self.stop(tunnel, client);
                }
                return;
            }
        };

        let Some(seen) = up else {
            // Nothing runs.
            if run.live.phase == Phase::Connected {
                run.interrupted(" after it stopped unexpectedly");
                run.say("The tunnel client stopped unexpectedly");
            }
            if run.live.phase != Phase::Failed {
                run.on_its_way([Doing, Waiting, Waiting]);
            }
            let client = match client {
                Ok(client) => client,
                Err(true) => return run.fail(Problem::new(Trouble::NoClient, "")),
                Err(false) => return,
            };
            if !self.online {
                return;
            }
            if run.next.is_some_and(|n| n > now) {
                return;
            }
            run.replace = false;
            run.tries += 1;
            run.working = true;
            run.slept = None;
            return self.start(tunnel, client);
        };

        run.live.server.clone_from(&seen.server);
        run.live.unproven = tunnel.kind == Kind::Command && seen.mcp == "not_observed";
        run.started.get_or_insert_with(|| tunnel.clone());
        match judge(&seen, tunnel) {
            Verdict::Failing(problem) => {
                run.waiting = None;
                run.fail(problem);
            }
            Verdict::Good => {
                if let Some((at, before)) = &mut run.slept {
                    if before.is_empty() {
                        before.clone_from(&seen.last_success);
                    }
                    if *before == seen.last_success {
                        // That it was fine before the sleep says nothing about now.
                        let late = at.elapsed() > WAKING;
                        run.on_its_way([Good, Doing, Waiting]);
                        run.live.phase = Phase::Reconnecting;
                        if late {
                            run.slept = None;
                            run.replace = true;
                        }
                        return;
                    }
                }
                run.slept = None;
                run.arrived(seen.uptime);
                run.live.checks = [Good, Good, Good];
            }
            Verdict::ServerDown(problem) => {
                // The client brings a server back by itself when it is asked; an address it can't
                // reach is looked at again by a new runtime.
                run.fail(problem);
                run.live.checks = [Good, Good, Bad];
                if tunnel.kind == Kind::Http
                    && run.waiting.get_or_insert(now).elapsed() > Duration::from_secs(20)
                {
                    run.waiting = None;
                    run.replace = true;
                }
            }
            Verdict::Waiting
                if run.live.phase == Phase::Failed
                    && run.waiting.get_or_insert(now).elapsed() < Duration::from_secs(10) => {}
            Verdict::Waiting => {
                run.interrupted(if self.online {
                    " after a break in the connection"
                } else {
                    " after the network came back"
                });
                run.on_its_way([Good, Doing, Waiting]);
                let since = *run.waiting.get_or_insert(now);
                if self.online && since.elapsed() > PATIENCE * run.tries.clamp(1, 5) {
                    run.tries += 1;
                    run.waiting = None;
                    run.replace = true;
                }
            }
        }
    }

    fn stop(&self, tunnel: &Tunnel, client: &Client) {
        let (client, id, alias) = (client.clone(), tunnel.id.clone(), tunnel.alias.clone());
        self.aside(move || Done::Stopped(id, client::stop(&client, &alias)));
    }

    fn start(&self, tunnel: &Tunnel, client: &Client) {
        let (client, tunnel, vault) = (client.clone(), tunnel.clone(), self.vault.clone());
        self.aside(move || {
            let started = secrets(&tunnel, &vault)
                .and_then(|(key, variables)| client::connect(&client, &tunnel, &key, variables));
            Done::Started(tunnel.id.clone(), tunnel, started)
        });
    }

    fn tell(&mut self) {
        let now: BTreeMap<String, Live> = self
            .config
            .tunnels
            .iter()
            .filter_map(|t| Some((t.id.clone(), self.runs.get(&t.id)?.live.clone())))
            .collect();
        if now == self.told {
            return;
        }
        let events = |all: &BTreeMap<String, Live>| -> BTreeMap<String, Vec<Event>> {
            all.iter()
                .map(|(k, v)| (k.clone(), v.events.clone()))
                .collect()
        };
        let new = events(&now);
        if new != events(&self.told) {
            write_events(&self.folder, &new);
        }
        self.told.clone_from(&now);
        let _ = self.news.send(News::Live(now));
    }
}

fn secrets(tunnel: &Tunnel, vault: &Vault) -> Result<(String, Vec<(String, String)>), Problem> {
    let read = |name: String| {
        vault.get(&name).map_err(|why| {
            log::warn!("Keychain: {why}");
            Problem::new(Trouble::Keychain, "")
        })
    };
    let key = read(vault::key(&tunnel.key))?.ok_or(Problem::new(Trouble::NoKey, ""))?;
    let mut variables = Vec::new();
    for v in tunnel
        .variables
        .iter()
        .filter(|v| !v.name.trim().is_empty())
    {
        let value = if v.secret {
            read(vault::variable(&tunnel.id, &v.name))?.unwrap_or_default()
        } else {
            v.value.clone()
        };
        variables.push((v.name.trim().to_owned(), value));
    }
    Ok((key, variables))
}

enum Verdict {
    Good,
    Waiting,
    Failing(Problem),
    ServerDown(Problem),
}

fn judge(seen: &Snapshot, tunnel: &Tunnel) -> Verdict {
    if seen.failures > 0 {
        return match seen.status {
            401 | 403 => Verdict::Failing(Problem::new(Trouble::KeyRefused, "")),
            404 => Verdict::Failing(Problem::new(Trouble::NoTunnel, "")),
            _ => Verdict::Waiting,
        };
    }
    if tunnel.kind == Kind::Http && (seen.stuck || !seen.ready && seen.mcp == "failed") {
        return Verdict::ServerDown(Problem::new(Trouble::ServerSilent, tunnel.url.trim()));
    }
    if tunnel.kind == Kind::Command && seen.mcp == "failed" {
        return Verdict::ServerDown(Problem::new(Trouble::ServerStopped, tunnel.command.trim()));
    }
    if seen.polled {
        Verdict::Good
    } else {
        Verdict::Waiting
    }
}

// --- What happened, for the next time the app opens ---------------------------------

fn events_file(folder: &std::path::Path) -> PathBuf {
    folder.join("events.json")
}

fn read_events(folder: &std::path::Path) -> BTreeMap<String, Vec<Event>> {
    std::fs::read_to_string(events_file(folder))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_events(folder: &std::path::Path, events: &BTreeMap<String, Vec<Event>>) {
    let _ = std::fs::create_dir_all(folder);
    let text = serde_json::to_vec(events).expect("plain data");
    if let Err(why) = std::fs::write(events_file(folder), text) {
        log::warn!("the events could not be saved: {why}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen() -> Snapshot {
        Snapshot {
            ready: true,
            polled: true,
            ..Snapshot::default()
        }
    }

    #[test]
    fn a_refused_key_fails_and_a_broken_network_waits() {
        let t = Tunnel::default();
        let of = |failures, status| {
            judge(
                &Snapshot {
                    failures,
                    status,
                    ..seen()
                },
                &t,
            )
        };
        assert!(matches!(of(0, 0), Verdict::Good));
        assert!(matches!(of(1, 0), Verdict::Waiting));
        assert!(matches!(of(1, 503), Verdict::Waiting));
        assert!(matches!(of(1, 401), Verdict::Failing(p) if p.trouble == Trouble::KeyRefused));
        assert!(matches!(of(1, 404), Verdict::Failing(p) if p.trouble == Trouble::NoTunnel));
    }

    #[test]
    fn a_web_server_that_was_not_there_at_the_start_is_said() {
        let s = Snapshot {
            polled: false,
            stuck: true,
            ..seen()
        };
        let t = Tunnel {
            kind: Kind::Http,
            ..Tunnel::default()
        };
        let Verdict::ServerDown(p) = judge(&s, &t) else {
            panic!("it is down")
        };
        assert_eq!(p.trouble, Trouble::ServerSilent);
    }

    #[test]
    fn it_is_not_connected_before_openai_answered() {
        let s = Snapshot {
            polled: false,
            ..seen()
        };
        assert!(matches!(judge(&s, &Tunnel::default()), Verdict::Waiting));
    }

    #[test]
    fn pauses_grow() {
        assert!((0..8).map(pause).is_sorted());
    }

    #[test]
    fn an_event_says_how_long_and_why() {
        let mut run = Run {
            again: true,
            ..Run::default()
        };
        run.interrupted(" after this Mac woke up");
        run.arrived(0);
        assert_eq!(
            run.live.events[0].words,
            "Reconnected in 1 s after this Mac woke up"
        );
        run.arrived(0);
        assert_eq!(run.live.events.len(), 1);
    }

    #[test]
    fn one_that_ran_already_is_connected_since_then() {
        let mut run = Run::default();
        run.arrived(3600);
        assert!(run.live.events.is_empty() && clock::now() - run.live.since >= 3600);
    }
}
