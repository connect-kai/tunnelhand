//! OpenAI's tunnel client: where it is, how to get it, and what is asked of it. It does the
//! tunnelling and supervises its own processes; nothing here speaks to OpenAI's tunnel service.

use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use serde::Deserialize;
use serde_json::Value;

use crate::config::{Kind, Tunnel, alias_of};

/// The first one with the health details this app reads.
const OLDEST: [u32; 3] = [0, 0, 22];
const RELEASE: &str = "https://github.com/openai/tunnel-client/releases/latest/download";
const KEY_NAME: &str = "CONTROL_PLANE_API_KEY";

#[derive(Clone, Debug, PartialEq)]
pub struct Client {
    pub path: PathBuf,
    pub version: String,
    /// This app downloaded it, and keeps it up to date.
    pub ours: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Looking,
    Missing,
    /// Found, but older than this app can use.
    Old(Client),
    /// Percent.
    Getting(u8),
    Failed(String),
    Ready(Client),
}

// --- The user's own environment ----------------------------------------------

/// The PATH of the user's shell. An app opened from Finder has only the system's, without
/// Homebrew, npm or uv.
pub fn path() -> &'static str {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| {
        let own = std::env::var("PATH").unwrap_or_default();
        let home = std::env::var("HOME").unwrap_or_default();
        let mut all: Vec<String> = shell_path()
            .unwrap_or_default()
            .split(':')
            .map(str::to_owned)
            .collect();
        all.extend(own.split(':').map(str::to_owned));
        all.extend([
            "/opt/homebrew/bin".to_owned(),
            "/usr/local/bin".to_owned(),
            format!("{home}/.local/bin"),
            "/usr/bin".to_owned(),
            "/bin".to_owned(),
        ]);
        let mut seen = std::collections::HashSet::new();
        all.retain(|p| p.starts_with('/') && seen.insert(p.clone()));
        all.join(":")
    })
}

fn shell_path() -> Option<String> {
    let shell = std::env::var("SHELL").ok().filter(|s| s.starts_with('/'))?;
    let mut child = Command::new(shell)
        .args([
            "-ilc",
            "printf '\\n__path__%s__end__\\n' \"$(/usr/bin/printenv PATH)\"",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let read = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = out.read_to_string(&mut text);
        text
    });
    // A profile that waits for something must not keep the tunnels waiting.
    let until = Instant::now() + Duration::from_secs(6);
    while child.try_wait().ok()?.is_none() {
        if Instant::now() > until {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    let text = read.join().ok()?;
    let from = text.find("__path__")? + 8;
    let to = text[from..].find("__end__")? + from;
    Some(text[from..to].to_owned())
}

fn is_program(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The program `name` runs, as a shell finds it.
pub fn find(name: &str) -> Option<PathBuf> {
    let name = match name.strip_prefix("~/") {
        Some(rest) => format!("{}/{rest}", std::env::var("HOME").unwrap_or_default()),
        None => name.to_owned(),
    };
    if name.contains('/') {
        return Some(PathBuf::from(name)).filter(|p| is_program(p));
    }
    path()
        .split(':')
        .map(|p| Path::new(p).join(&name))
        .find(|p| is_program(p))
}

// --- Finding and getting it ----------------------------------------------------

fn numbers(version: &str) -> [u32; 3] {
    let mut out = [0; 3];
    let version = version.trim().trim_start_matches('v');
    let version = version.split(['+', '-', ' ']).next().unwrap_or_default();
    for (slot, part) in out.iter_mut().zip(version.split('.')) {
        *slot = part.parse().unwrap_or(0);
    }
    out
}

fn examine(path: &Path, ours: bool) -> Option<Client> {
    let out = Command::new(path)
        .arg("--version")
        .env("PATH", self::path())
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let version = text.split_whitespace().find(|w| {
        w.trim_start_matches('v')
            .starts_with(|c: char| c.is_ascii_digit())
    })?;
    let version = version
        .trim_start_matches('v')
        .split('+')
        .next()?
        .to_owned();
    out.status.success().then(|| Client {
        path: path.to_owned(),
        version,
        ours,
    })
}

/// The chosen client, else one that is installed, else the one this app got before.
pub fn look(chosen: &str, folder: &Path) -> State {
    let own = folder.join("tunnel-client");
    let mut old = None;
    let places = [
        (!chosen.is_empty()).then(|| PathBuf::from(chosen)),
        find("tunnel-client"),
        Some(own.clone()).filter(|p| is_program(p)),
    ];
    for path in places.into_iter().flatten() {
        if let Some(client) = examine(&path, path == own) {
            if numbers(&client.version) >= OLDEST {
                return State::Ready(client);
            }
            old.get_or_insert(client);
        }
    }
    old.map_or(State::Missing, State::Old)
}

fn curl(address: &str) -> Command {
    let mut c = Command::new("/usr/bin/curl");
    c.args([
        "-fsSL",
        "--proto",
        "=https",
        "--retry",
        "2",
        "--connect-timeout",
        "15",
    ])
    .arg(address)
    .stdin(Stdio::null());
    c
}

fn said(out: &[u8]) -> String {
    let text = String::from_utf8_lossy(out);
    text.lines().last().unwrap_or_default().trim().to_owned()
}

/// The newest release's archive for this Mac: its name, version and SHA-256.
fn newest() -> Result<(String, String, String), String> {
    let out = curl(&format!("{RELEASE}/SHA256SUMS.txt"))
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("GitHub can’t be reached. Check your internet connection.".to_owned());
    }
    let chip = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "amd64"
    };
    pick(&String::from_utf8_lossy(&out.stdout), chip)
        .ok_or_else(|| "The newest release has no tunnel client for this Mac.".to_owned())
}

fn pick(sums: &str, chip: &str) -> Option<(String, String, String)> {
    sums.lines().find_map(|line| {
        let (sum, name) = line.split_once(char::is_whitespace)?;
        let name = name.trim().trim_start_matches('*');
        let version = name
            .strip_prefix("tunnel-client-v")?
            .strip_suffix(&format!("-darwin-{chip}.zip"))?;
        (sum.len() == 64).then(|| (name.to_owned(), version.to_owned(), sum.to_lowercase()))
    })
}

/// Downloads the newest client into `folder` and checks it against the release's checksums.
/// `None` when `has` is that version already.
pub fn get(
    folder: &Path,
    has: Option<&str>,
    progress: impl Fn(u8),
) -> Result<Option<Client>, String> {
    let (name, version, sum) = newest()?;
    if has.is_some_and(|has| numbers(has) >= numbers(&version)) {
        return Ok(None);
    }
    let broken = |e: std::io::Error| format!("The tunnel client could not be saved: {e}");
    let work = folder.join("download");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(broken)?;
    let result = (|| {
        let zip = work.join("client.zip");
        let address = format!("{RELEASE}/{name}");
        let head = curl(&address)
            .args(["-I"])
            .output()
            .map_err(|e| e.to_string())?;
        let size = String::from_utf8_lossy(&head.stdout)
            .lines()
            .filter_map(|l| {
                l.to_lowercase()
                    .strip_prefix("content-length:")?
                    .trim()
                    .parse::<u64>()
                    .ok()
            })
            .next_back()
            .filter(|s| *s > 0)
            .unwrap_or(30_000_000);
        let mut child = curl(&address)
            .arg("-o")
            .arg(&zip)
            .stderr(Stdio::null())
            .spawn()
            .map_err(broken)?;
        let status = loop {
            if let Some(status) = child.try_wait().map_err(broken)? {
                break status;
            }
            let done = fs::metadata(&zip).map_or(0, |m| m.len());
            progress((done * 95 / size).min(95) as u8);
            std::thread::sleep(Duration::from_millis(150));
        };
        if !status.success() {
            return Err("The download stopped. Check your internet connection.".to_owned());
        }
        let out = Command::new("/usr/bin/shasum")
            .args(["-a", "256"])
            .arg(&zip)
            .output()
            .map_err(broken)?;
        if !String::from_utf8_lossy(&out.stdout).starts_with(&sum) {
            return Err(
                "The download doesn’t match OpenAI’s checksum, so it was thrown away.".to_owned(),
            );
        }
        progress(97);
        let files = work.join("files");
        let out = Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(&zip)
            .arg(&files)
            .output()
            .map_err(broken)?;
        if !out.status.success() {
            return Err(format!(
                "The download could not be opened: {}",
                said(&out.stderr)
            ));
        }
        install(&files, folder).map_err(broken)?;
        examine(&folder.join("tunnel-client"), true)
            .map(Some)
            .ok_or_else(|| "The tunnel client doesn’t start on this Mac.".to_owned())
    })();
    let _ = fs::remove_dir_all(&work);
    result
}

/// Moves what is in the archive next to each other into `folder`: the client looks for its
/// companions beside itself. Running clients keep the files they have open.
fn install(files: &Path, folder: &Path) -> std::io::Result<()> {
    let mut from = files.to_owned();
    while !from.join("tunnel-client").is_file() {
        from = fs::read_dir(&from)?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.is_dir())
            .ok_or(std::io::ErrorKind::NotFound)?;
    }
    for entry in fs::read_dir(&from)?.flatten() {
        let to = folder.join(entry.file_name());
        if entry.path().is_dir() {
            let _ = fs::remove_dir_all(&to);
        }
        fs::rename(entry.path(), to)?;
    }
    fs::set_permissions(
        folder.join("tunnel-client"),
        fs::Permissions::from_mode(0o755),
    )
}

// --- What it knows ---------------------------------------------------------------

/// Where the client keeps its state, found as it finds it: the first folders are of older versions.
pub fn state_folder() -> PathBuf {
    let var = |name: &str| {
        let value = std::env::var(name).ok()?;
        Some(PathBuf::from(value.trim())).filter(|p| !p.as_os_str().is_empty())
    };
    if let Some(folder) = var("TUNNEL_CLIENT_STATE_DIR") {
        return folder;
    }
    let home = var("HOME").unwrap_or_default();
    let older = [
        var("CODEX_HOME").map(|codex| codex.join("tunnel-mcp")),
        Some(home.join(".codex/tunnel-mcp")),
        Some(home.join(".tunnel-client")),
    ];
    if let Some(folder) = older.into_iter().flatten().find(|p| p.is_dir()) {
        return folder;
    }
    var("XDG_STATE_HOME")
        .unwrap_or_else(|| home.join("Library/Application Support"))
        .join("tunnel-client")
}

pub fn log_file(alias: &str) -> PathBuf {
    state_folder().join("logs").join(format!("{alias}.log"))
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Alias {
    alias: String,
    tunnel_id: String,
    profile_name: String,
    name: String,
    organization_ids: Option<Vec<String>>,
    workspace_ids: Option<Vec<String>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Process {
    target_kind: String,
    target_value: String,
}

fn table<T: for<'a> Deserialize<'a>>(name: &str, field: &str) -> BTreeMap<String, T> {
    let read = || {
        let text = fs::read_to_string(state_folder().join(name)).ok()?;
        let mut all: Value = serde_json::from_str(&text).ok()?;
        let entries = match all.get_mut(field) {
            Some(entries) => entries.take(),
            None => all,
        };
        let entries = entries.as_object()?.clone();
        Some(
            entries
                .into_iter()
                .filter_map(|(k, v)| Some((k, serde_json::from_value(v).ok()?)))
                .collect(),
        )
    };
    read().unwrap_or_default()
}

/// A connection made with the tunnel client that is not in this app.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub tunnel: Tunnel,
    pub running: bool,
}

pub fn aliases() -> Vec<String> {
    table::<Alias>("aliases.yaml", "aliases")
        .into_keys()
        .collect()
}

/// Everything the client on this Mac was used for.
pub fn found() -> Vec<Found> {
    let mut processes = table::<Process>("processes.yaml", "processes");
    table::<Alias>("aliases.yaml", "aliases")
        .into_iter()
        .filter_map(|(key, a)| {
            let process = processes.remove(&key).unwrap_or_default();
            let alias = if a.alias.is_empty() { key } else { a.alias };
            let mut tunnel = Tunnel {
                // A tunnel that has no name at OpenAI is called by its ID.
                name: if a.name.is_empty() || a.name == a.tunnel_id {
                    alias.clone()
                } else {
                    a.name
                },
                tunnel_id: a.tunnel_id,
                profile: a.profile_name,
                workspace: one(a.workspace_ids),
                organisation: one(a.organization_ids),
                ..Tunnel::default()
            };
            if tunnel.profile == alias {
                tunnel.profile.clear();
            }
            if process.target_kind == "command" {
                (tunnel.command, tunnel.arguments) =
                    crate::config::split_command(&process.target_value);
            } else {
                tunnel.kind = Kind::Http;
                tunnel.url = process.target_value;
            }
            let running = matches!(health(&alias), Health::Up(_));
            tunnel.alias = alias;
            (!tunnel.tunnel_id.is_empty()).then_some(Found { tunnel, running })
        })
        .collect()
}

fn one(ids: Option<Vec<String>>) -> String {
    ids.unwrap_or_default()
        .into_iter()
        .next()
        .unwrap_or_default()
}

/// Another connection on this Mac that runs `tunnel_id` now.
fn rival(tunnel: &Tunnel) -> Option<String> {
    table::<Alias>("aliases.yaml", "aliases")
        .into_iter()
        .filter(|(alias, a)| *alias != tunnel.alias && a.tunnel_id == tunnel.tunnel_id)
        .map(|(alias, _)| alias)
        .find(|alias| matches!(health(alias), Health::Up(_)))
}

// --- Health ------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub ready: bool,
    /// OpenAI took the key and knows the tunnel.
    pub polled: bool,
    pub polling: bool,
    /// Seconds since the client started.
    pub uptime: u64,
    /// The web server gave no answer when the client started, and it never asks OpenAI for work
    /// after that.
    pub stuck: bool,
    /// The last poll OpenAI answered.
    pub last_success: String,
    /// Polls that failed since then.
    pub failures: u64,
    pub status: u64,
    pub reason: String,
    pub mcp: String,
    pub transport: String,
    pub server: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Health {
    /// Nothing runs under this alias.
    Down,
    /// It runs, and doesn't answer.
    Silent,
    Up(Snapshot),
}

/// Asks the runtime of `alias` on this Mac how it is. It answers from what it saw; asking starts
/// nothing and sends nothing to OpenAI.
pub fn health(alias: &str) -> Health {
    let file = state_folder().join("health").join(format!("{alias}.url"));
    let Some(address) = fs::read_to_string(file).ok().and_then(|text| {
        let host = text
            .trim()
            .strip_prefix("http://")?
            .split('/')
            .next()?
            .to_owned();
        host.replace("localhost", "127.0.0.1")
            .parse::<SocketAddr>()
            .ok()
    }) else {
        return Health::Down;
    };
    match local_get(address, "/health?details=true") {
        Err(None) => Health::Down,
        Err(Some(())) => Health::Silent,
        Ok(body) => match serde_json::from_str::<Value>(&body) {
            Ok(v) if v.get("components").is_some() => {
                let mut seen = read(&v);
                // The first poll is answered when there is something to do, up to half a minute
                // later. The client signs in with the same key before that, and its log says so.
                if !seen.polled && seen.polling && seen.failures == 0 {
                    let id = v["runtime"]["instance_id"].as_str().unwrap_or_default();
                    seen.polled = crate::logs::signed_in(&log_file(alias), id);
                }
                Health::Up(seen)
            }
            // Something else has that port now.
            _ => Health::Down,
        },
    }
}

/// `Err(None)` when nothing listens there.
fn local_get(address: SocketAddr, path: &str) -> Result<String, Option<()>> {
    if !address.ip().is_loopback() {
        return Err(None);
    }
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_millis(800))
        .map_err(|e| (e.kind() == std::io::ErrorKind::TimedOut).then_some(()))?;
    let slow = Some(Duration::from_secs(3));
    let _ = (
        stream.set_read_timeout(slow),
        stream.set_write_timeout(slow),
    );
    let ask = format!("GET {path} HTTP/1.0\r\nHost: {address}\r\n\r\n");
    stream.write_all(ask.as_bytes()).map_err(|_| Some(()))?;
    let mut answer = String::new();
    stream
        .take(512 * 1024)
        .read_to_string(&mut answer)
        .map_err(|_| Some(()))?;
    Ok(answer
        .split_once("\r\n\r\n")
        .map_or(String::new(), |(_, body)| body.to_owned()))
}

fn read(v: &Value) -> Snapshot {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let poll = &v["components"]["control-plane"];
    let mcp = &v["components"]["mcp"];
    Snapshot {
        ready: v["ready"].as_bool().unwrap_or(false),
        polled: poll["details"]["last_success"].is_string(),
        uptime: v["runtime"]["uptime_seconds"].as_f64().unwrap_or(0.0) as u64,
        polling: poll["state"] == "polling",
        stuck: poll["state"] == "starting" && v["components"]["oauth"]["state"] == "failed",
        last_success: text(&poll["details"]["last_success"]),
        failures: poll["details"]["consecutive_failures"]
            .as_u64()
            .unwrap_or(0),
        status: poll["details"]["http_status"].as_u64().unwrap_or(0),
        reason: text(&poll["reason_code"]),
        mcp: text(&mcp["state"]),
        transport: text(&mcp["details"]["transport"]),
        server: text(&mcp["details"]["initialize"]["server_name"]),
    }
}

// --- What is asked of it ---------------------------------------------------------------

/// Why a tunnel is not connected, with what the user can do about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trouble {
    NoClient,
    NoKey,
    Keychain,
    KeyRefused,
    NoTunnel,
    NoCommand,
    SecretInCommand,
    ServerSilent,
    ServerStopped,
    InUse,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub trouble: Trouble,
    /// A name to say it with: the command, the address, the other connection.
    pub about: String,
}

impl Problem {
    pub fn new(trouble: Trouble, about: impl Into<String>) -> Self {
        Self {
            trouble,
            about: about.into(),
        }
    }
}

/// What the client takes from its environment before it looks at a tunnel's profile. The app decides
/// these for each tunnel: one that was exported in a shell would otherwise hold for all of them.
/// What describes the network, such as a gateway, a proxy or a certificate, is left as it is.
const DECIDED_HERE: [&str; 38] = [
    "ADMIN_UI_BASE_PATH",
    "ADMIN_UI_ENABLED",
    "ADMIN_UI_PUBLIC_ORIGIN",
    "ALLOW_REMOTE_UI",
    "CLOUDFLARED_MANAGED",
    "CLOUDFLARED_PATH",
    "CLOUDFLARED_TUNNEL_TOKEN",
    "CONTROL_PLANE_API_KEY",
    "CONTROL_PLANE_AWS_IDENTITY_PROVIDER_ID",
    "CONTROL_PLANE_AWS_SERVICE_ACCOUNT_ID",
    "CONTROL_PLANE_ORGANIZATION_ID",
    "CONTROL_PLANE_POLL_CHANNELS",
    "CONTROL_PLANE_TUNNEL_ID",
    "HARPOON_ADDITIONAL_TRANSPORTS",
    "HARPOON_HOSTS_INCLUDE_LOOPBACK",
    "HARPOON_HOSTS_INCLUDE_PRIVATE",
    "HARPOON_HOSTS_INCLUDE_REGEX",
    "HARPOON_HOSTS_INCLUDE_SUFFIX",
    "HARPOON_TARGETS",
    "HEALTH_LISTEN_ADDR",
    "HEALTH_SHOW_DETAILS",
    "HEALTH_UNIX_SOCKET",
    "HEALTH_URL_FILE",
    "LOG_FILE",
    "LOG_FORMAT",
    "LOG_HTTP_RAW_UNSAFE",
    "LOG_LEVEL",
    "MCP_COMMAND",
    "MCP_DISCOVERY_EXTRA_HEADERS",
    "MCP_EXTRA_HEADERS",
    "MCP_SERVER_URL",
    "OPENAI_ADMIN_KEY",
    "OPENAI_WORKSPACE_ID",
    "OPEN_WEB_UI",
    "PID_FILE",
    "TUNNEL_CLIENT_CONFIG",
    "TUNNEL_CLIENT_PROFILE",
    "TUNNEL_CLIENT_PROFILE_FILE",
];

fn command(client: &Client) -> Command {
    let mut c = Command::new(&client.path);
    for name in DECIDED_HERE {
        c.env_remove(name);
    }
    c.env("PATH", path());
    c
}

/// The client locks its state while it works, so it is asked one thing at a time.
static ONE: Mutex<()> = Mutex::new(());

fn ask(client: &Client, words: &[&str], more: &[(String, String)]) -> Result<Value, String> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let out = command(client)
        .args(words)
        .arg("--json")
        .envs(more.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    let answer = serde_json::from_slice(&out.stdout);
    match answer {
        Ok(v) if out.status.success() || out.status.code() == Some(2) => Ok(v),
        _ => Err(format!(
            "{}{}",
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        )),
    }
}

/// Whose tunnel it is. A tunnel can belong to both, but the client refuses to be told both; like the
/// client itself, this names the organisation first.
fn owner(tunnel: &Tunnel) -> Option<[&str; 2]> {
    [
        ["--organization-id", tunnel.organisation.trim()],
        ["--workspace-id", tunnel.workspace.trim()],
    ]
    .into_iter()
    .find(|[_, id]| !id.is_empty())
}

/// Starts the runtime of `tunnel`, or finds it running.
pub fn connect(
    client: &Client,
    tunnel: &Tunnel,
    key: &str,
    variables: Vec<(String, String)>,
) -> Result<(), Problem> {
    if let Some(other) = rival(tunnel) {
        return Err(Problem::new(Trouble::InUse, other));
    }
    let line = tunnel.command_line();
    let mut words = vec![
        "runtimes",
        "connect",
        "--alias",
        &tunnel.alias,
        "--profile",
        tunnel.profile(),
        "--tunnel-id",
        tunnel.tunnel_id.trim(),
        "--runtime-api-key",
        "env:CONTROL_PLANE_API_KEY",
    ];
    match tunnel.kind {
        Kind::Http => words.extend(["--mcp-server-url", tunnel.url.trim()]),
        Kind::Command => {
            let program = tunnel.command.trim();
            if find(program.trim_matches(['"', '\''])).is_none() {
                return Err(Problem::new(Trouble::NoCommand, program));
            }
            words.extend(["--mcp-command", &line]);
        }
    }
    words.extend(owner(tunnel).into_iter().flatten());
    trim_log(&tunnel.alias);
    let mut more = variables;
    more.push((KEY_NAME.to_owned(), key.to_owned()));
    ask(client, &words, &more)
        .map(drop)
        .map_err(|text| explain(&text, tunnel))
}

pub fn stop(client: &Client, alias: &str) -> Result<(), String> {
    match ask(client, &["runtimes", "stop", alias], &[]) {
        Ok(v) => match v["stop_error"].as_str().unwrap_or_default() {
            "" => Ok(()),
            why => Err(why.to_owned()),
        },
        // It never ran.
        Err(text) if text.contains("is not known") => Ok(()),
        Err(text) => Err(text),
    }
}

/// Removes what the client keeps about a stopped connection. The tunnel in the user's OpenAI
/// account stays.
pub fn forget(client: &Client, alias: &str) {
    if let Err(why) = ask(client, &["runtimes", "rm", alias], &[])
        && !why.contains("is not known")
    {
        log::warn!("the tunnel client kept {}: {}", alias_of(alias), why.trim());
    }
}

/// The client only ever adds to its log.
fn trim_log(alias: &str) {
    let file = log_file(alias);
    if fs::metadata(&file).is_ok_and(|m| m.len() > 20_000_000)
        && matches!(health(alias), Health::Down)
    {
        let _ = fs::rename(&file, file.with_extension("old.log"));
    }
}

/// What the client's words mean for the user.
pub fn explain(text: &str, tunnel: &Tunnel) -> Problem {
    let low = text.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
    log::warn!("{} did not connect: {}", tunnel.alias, text.trim());
    if has(&["inline secret"]) {
        Problem::new(Trouble::SecretInCommand, "")
    } else if has(&[
        "status 401",
        "status 403",
        "unauthorized",
        "invalid api key",
        "invalid_api_key",
    ]) {
        Problem::new(Trouble::KeyRefused, "")
    } else if has(&["status 404", "tunnel not found", "tunnel_not_found"]) {
        Problem::new(Trouble::NoTunnel, "")
    } else if has(&[
        "executable file not found",
        "stdio mcp executable",
        "stdio mcp command",
    ]) {
        Problem::new(Trouble::NoCommand, tunnel.command.trim())
    } else if tunnel.kind == Kind::Http && has(&["connection refused", "mcp probe", "initialize"]) {
        Problem::new(Trouble::ServerSilent, tunnel.url.trim())
    } else {
        let last = text
            .lines()
            .rev()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or_default();
        Problem::new(Trouble::Unknown, last.chars().take(160).collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tunnel_exported_in_a_shell_is_not_used_for_every_tunnel() {
        let client = Client {
            path: "/usr/bin/true".into(),
            version: String::new(),
            ours: false,
        };
        let mut c = command(&client);
        let gone = |c: &Command, name: &str| c.get_envs().any(|(k, v)| k == name && v.is_none());
        assert!(DECIDED_HERE.iter().all(|name| gone(&c, name)));
        assert!(!gone(&c, "CONTROL_PLANE_BASE_URL"));
        // What a tunnel is given itself still counts.
        c.env("CONTROL_PLANE_API_KEY", "its own");
        assert!(!gone(&c, "CONTROL_PLANE_API_KEY"));
    }

    #[test]
    fn the_client_is_told_one_owner() {
        let mut t = Tunnel::default();
        assert_eq!(owner(&t), None);
        t.workspace = "ws".into();
        assert_eq!(owner(&t), Some(["--workspace-id", "ws"]));
        t.organisation = "org".into();
        assert_eq!(owner(&t), Some(["--organization-id", "org"]));
    }

    #[test]
    fn the_right_archive_is_picked() {
        let sum = "a".repeat(64);
        let sums = format!(
            "{sum}  tunnel-client-runtime-v0.0.23-darwin-arm64.zip\n\
             {sum}  tunnel-client-v0.0.23-darwin-arm64.spdx.json\n\
             {sum}  tunnel-client-v0.0.23-darwin-amd64.zip\n\
             {sum} *tunnel-client-v0.0.23-darwin-arm64.zip\n"
        );
        let (name, version, _) = pick(&sums, "arm64").unwrap();
        assert_eq!(name, "tunnel-client-v0.0.23-darwin-arm64.zip");
        assert_eq!(version, "0.0.23");
        assert_eq!(pick(&sums, "riscv"), None);
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(numbers("0.0.22+a6b182") >= OLDEST);
        assert!(numbers("v0.1.0") > numbers("0.0.23"));
        assert!(numbers("0.0.9") < OLDEST);
    }

    #[test]
    fn health_is_read_from_the_clients_own_words() {
        let v = serde_json::json!({
            "ready": true,
            "components": {
                "control-plane": {"status": "degraded", "state": "backoff", "reason_code": "http_status",
                    "details": {"consecutive_failures": 3, "http_status": 401}},
                "mcp": {"state": "not_observed", "details": {"transport": "stdio"}}
            }
        });
        let s = read(&v);
        assert_eq!((s.failures, s.status, s.polled), (3, 401, false));
        assert_eq!(s.transport, "stdio");
    }

    #[test]
    fn errors_say_what_to_do() {
        let t = Tunnel::default();
        let of = |text| explain(text, &t).trouble;
        assert_eq!(of("unexpected status 401: no"), Trouble::KeyRefused);
        assert_eq!(of("unexpected status 404"), Trouble::NoTunnel);
        assert_eq!(
            of("mcp command appears to contain inline secret material"),
            Trouble::SecretInCommand
        );
        assert_eq!(of("boom"), Trouble::Unknown);
    }
}
