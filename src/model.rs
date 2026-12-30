//! What the menu bar panel and the windows share.

use std::{collections::BTreeMap, path::PathBuf, sync::mpsc};

use nsh_core::{
    element::{desktop::quit, effect},
    prelude::*,
};
use tokio::sync::oneshot;

use crate::{
    client::{self, Client, Found, Trouble},
    config::{self, Config, Key, Tunnel},
    engine::{Live, Order, Phase},
    updates::Update,
    vault,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Place {
    Tunnel(String),
    Keys,
    #[default]
    General,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tab {
    #[default]
    Setup,
    Health,
    Log,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Step {
    #[default]
    Hello,
    Import,
    Tunnel,
    Server,
    Connect,
    Done,
}

#[derive(Clone, Copy)]
pub struct Model {
    pub config: Signal<Config>,
    pub live: Signal<BTreeMap<String, Live>>,
    pub client: Signal<client::State>,
    pub found: Signal<Vec<Found>>,
    /// Counts the answers, as nothing found is one too.
    pub finds: Signal<u32>,
    pub online: Memo<bool>,
    pub update: Signal<Update>,

    pub settings: Signal<bool>,
    pub place: Signal<Place>,
    pub tab: Signal<Tab>,
    /// Counts the requests to bring an open window to the front.
    pub calls: Signal<u32>,
    pub adding: Signal<bool>,
    pub step: Signal<Step>,
    pub panel: Signal<bool>,
    pub quitting: Signal<bool>,
    orders: Stored<mpsc::Sender<Order>>,
    app: Stored<Owner>,
}

impl Model {
    pub fn new(file: PathBuf, orders: mpsc::Sender<Order>) -> Self {
        let model = Self {
            config: signal(config::load(&file)),
            live: signal(BTreeMap::new()),
            client: signal(client::State::Looking),
            found: signal(Vec::new()),
            finds: signal(0),
            online: computed(|| network().online()),
            update: signal(Update::default()),
            settings: signal(false),
            place: signal(Place::default()),
            tab: signal(Tab::default()),
            calls: signal(0),
            adding: signal(false),
            step: signal(Step::default()),
            panel: signal(false),
            quitting: signal(false),
            orders: stored(orders),
            app: stored(Owner::current()),
        };
        let first = stored(true);
        effect(move || {
            let config = model.config.get();
            if !first.replace(false)
                && let Err(why) = config::save(&file, &config)
            {
                log::error!("the settings could not be saved: {why}");
            }
            model.order(Order::Settings(Box::new(config)));
        });
        model
    }

    pub fn order(&self, order: Order) {
        // The thread that takes them lives as long as the app.
        let _ = self.orders.with(|orders| orders.send(order));
    }

    /// Runs `work` to its end, whatever window closes meanwhile.
    pub fn go(&self, work: impl Future<Output = ()> + 'static) {
        self.app.with(|app| app.run(|| drop(spawn(work))));
    }

    pub fn tunnel(&self, id: &str) -> Option<Tunnel> {
        self.config.with(|c| c.tunnel(id).cloned())
    }

    pub fn live_of(&self, id: impl Into<String>) -> Memo<Live> {
        let (live, id) = (self.live, id.into());
        computed(move || live.with(|l| l.get(&id).cloned().unwrap_or_default()))
    }

    pub fn ready_client(&self) -> Option<Client> {
        self.client.with(|c| match c {
            client::State::Ready(client) => Some(client.clone()),
            _ => None,
        })
    }

    pub fn turn(&self, id: &str, on: bool) {
        self.config.update(|c| {
            if let Some(t) = c.tunnels.iter_mut().find(|t| t.id == id) {
                t.on = on;
            }
        });
    }

    pub fn turn_all_off(&self) {
        self.config
            .update(|c| c.tunnels.iter_mut().for_each(|t| t.on = false));
    }

    pub fn open_settings(&self, place: Place, tab: Tab) {
        self.place.set(place);
        self.tab.set(tab);
        self.settings.set(true);
        self.calls.update(|n| *n += 1);
        self.panel.set(false);
    }

    pub fn open_adding(&self, step: Step) {
        // Not over one that is being filled in.
        if !self.adding.get_untracked() {
            self.step.set(step);
            self.adding.set(true);
        }
        self.calls.update(|n| *n += 1);
        self.panel.set(false);
    }

    /// Leads to what fixes `trouble`.
    pub fn fix(&self, id: &str, trouble: Trouble) {
        match trouble {
            Trouble::NoClient => {
                self.order(Order::Get);
                self.open_settings(Place::General, Tab::Setup);
            }
            Trouble::InUse | Trouble::Unknown => {
                self.open_settings(Place::Tunnel(id.to_owned()), Tab::Log);
            }
            _ => self.open_settings(Place::Tunnel(id.to_owned()), Tab::Setup),
        }
    }

    /// Puts secrets into Keychain.
    pub async fn keep(self, changes: Vec<(String, Option<String>)>) -> Result<(), String> {
        if changes.is_empty() {
            return Ok(());
        }
        let (say, answer) = oneshot::channel();
        self.order(Order::Keep(
            changes,
            Box::new(move |done| drop(say.send(done))),
        ));
        answer
            .await
            .unwrap_or_else(|_| Err("Tunnelhand is closing".to_owned()))
    }

    pub fn remove(&self, id: &str) {
        let Some(tunnel) = untracked(|| self.tunnel(id)) else {
            return;
        };
        self.config.update(|c| c.tunnels.retain(|t| t.id != id));
        let secrets = tunnel.variables.iter().filter(|v| v.secret);
        let gone = secrets
            .map(|v| (vault::variable(id, &v.name), None))
            .collect();
        self.forget(gone);
    }

    pub fn remove_key(&self, id: &str) {
        self.config.update(|c| c.keys.retain(|k| k.id != id));
        self.forget(vec![(vault::key(id), None)]);
    }

    /// Takes secrets that nothing uses any more out of Keychain.
    fn forget(&self, gone: Vec<(String, Option<String>)>) {
        let said = |done: Result<(), String>| {
            if let Err(why) = done {
                log::warn!("Keychain kept what was removed: {why}");
            }
        };
        self.order(Order::Keep(gone, Box::new(said)));
    }

    /// Disconnects what is connected, and ends the app. Its tunnels stay switched on for the next
    /// time.
    pub fn quit(&self) {
        if self.quitting.get_untracked() {
            return;
        }
        self.quitting.set(true);
        let (say, left) = oneshot::channel();
        self.order(Order::Leave(say));
        // A tunnel client that hangs must not keep the app open.
        self.go(async {
            timer(std::time::Duration::from_secs(12)).await;
            log::warn!("quit before every tunnel was disconnected");
            quit();
        });
        self.go(async {
            let _ = left.await;
            quit();
        });
    }
}

/// How all tunnels are together, in a word.
pub fn overall(config: &Config, live: &BTreeMap<String, Live>, online: bool) -> (Phase, String) {
    let phases: Vec<Phase> = config
        .tunnels
        .iter()
        .filter(|t| t.on)
        .map(|t| live.get(&t.id).map_or(Phase::Connecting, |l| l.phase))
        .collect();
    let count = |phase| phases.iter().filter(|p| **p == phase).count();
    if phases.is_empty() {
        let words = if config.tunnels.is_empty() {
            "Off"
        } else {
            "All off"
        };
        return (Phase::Disconnected, words.to_owned());
    }
    match (count(Phase::Failed), count(Phase::Connected)) {
        (0, all) if all == phases.len() => (Phase::Connected, format!("{all} connected")),
        (0, _) if !online => (Phase::Reconnecting, "Offline".to_owned()),
        (0, _) if count(Phase::Reconnecting) > 0 => {
            (Phase::Reconnecting, "Reconnecting".to_owned())
        }
        (0, _) => (Phase::Connecting, "Connecting".to_owned()),
        (failed, _) => (Phase::Failed, format!("{failed} failed")),
    }
}

/// Adds a key of `secret` named `name`, and gives its ID.
pub async fn add_key(model: Model, name: &str, secret: &str) -> Result<String, String> {
    let (id, secret) = (config::new_id(), secret.trim().to_owned());
    let key = Key {
        id: id.clone(),
        name: name.trim().to_owned(),
        tail: tail(&secret),
    };
    model.keep(vec![(vault::key(&id), Some(secret))]).await?;
    model.config.update(|c| c.keys.push(key));
    Ok(id)
}

pub fn tail(secret: &str) -> String {
    let from = secret.char_indices().rev().nth(3).map_or(0, |(at, _)| at);
    secret[from..].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_failure_is_said_before_everything_else() {
        let tunnel = |id: &str, on| Tunnel {
            id: id.into(),
            on,
            ..Tunnel::default()
        };
        let config = Config {
            tunnels: vec![tunnel("a", true), tunnel("b", true), tunnel("c", false)],
            ..Config::default()
        };
        let of = |a, b, online| {
            let live = [("a", a), ("b", b)].map(|(id, phase)| {
                (
                    id.to_owned(),
                    Live {
                        phase,
                        ..Live::default()
                    },
                )
            });
            overall(&config, &live.into(), online)
        };
        use Phase::{Connected, Failed, Reconnecting};
        assert_eq!(
            of(Connected, Connected, true),
            (Connected, "2 connected".into())
        );
        assert_eq!(of(Failed, Reconnecting, true), (Failed, "1 failed".into()));
        assert_eq!(
            of(Connected, Reconnecting, false),
            (Reconnecting, "Offline".into())
        );
        assert_eq!(overall(&Config::default(), &BTreeMap::new(), true).1, "Off");
    }

    #[test]
    fn a_key_shows_its_last_four_characters() {
        assert_eq!(tail("sk-abcdefgh"), "efgh");
        assert_eq!(tail("é"), "é");
    }
}
