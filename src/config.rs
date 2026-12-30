//! What the user set up, kept in one readable file. Nothing secret is in it: runtime keys and
//! hidden variables are in Keychain ([`crate::vault`]).

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    #[default]
    Command,
    Http,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Variable {
    pub name: String,
    /// Empty for a secret one: its value is in Keychain.
    pub value: String,
    pub secret: bool,
    /// While it is edited: the name whose value Keychain has.
    #[serde(skip)]
    pub kept: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tunnel {
    /// Made here, and never changes.
    pub id: String,
    pub name: String,
    pub tunnel_id: String,
    pub key: String,
    pub kind: Kind,
    pub command: String,
    pub arguments: String,
    pub variables: Vec<Variable>,
    pub url: String,
    pub workspace: String,
    pub organisation: String,
    /// What the tunnel client calls this connection.
    pub alias: String,
    /// The tunnel client's profile, when it isn't named as the alias.
    pub profile: String,
    /// The user wants it connected.
    pub on: bool,
    /// Counts replaced secrets, so that a new value reconnects the tunnel.
    pub secrets: u32,
}

impl Tunnel {
    pub fn profile(&self) -> &str {
        if self.profile.is_empty() {
            &self.alias
        } else {
            &self.profile
        }
    }

    /// Whether going from `self` to `other` needs a new connection.
    pub fn connects_as(&self, other: &Self) -> bool {
        let plain = |t: &Self| Self {
            name: String::new(),
            on: false,
            ..t.clone()
        };
        plain(self) == plain(other)
    }

    /// The command line as the tunnel client takes it, with `~` for the home folder.
    pub fn command_line(&self) -> String {
        let home = std::env::var("HOME").unwrap_or_default();
        let line = format!("{} {}", quoted(&at_home(self.command.trim(), &home)), {
            let arguments = self.arguments.trim();
            let mut line = String::with_capacity(arguments.len());
            for (i, part) in arguments.split(' ').enumerate() {
                if i > 0 {
                    line.push(' ');
                }
                line.push_str(&at_home(part, &home));
            }
            line
        });
        line.trim_end().to_owned()
    }
}

fn at_home(word: &str, home: &str) -> String {
    match word.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            format!("{}{rest}", home.replace(' ', "\\ "))
        }
        _ => word.to_owned(),
    }
}

/// A command may be a path with spaces; one that is quoted already stays as it is.
fn quoted(command: &str) -> String {
    if command.contains(' ') && !command.contains(['"', '\'', '\\']) {
        format!("\"{command}\"")
    } else {
        command.to_owned()
    }
}

/// Splits what someone pasted into the command field: `npx -y server` is a command and arguments.
pub fn split_command(line: &str) -> (String, String) {
    let line = line.trim();
    if line.starts_with(['"', '\'', '/', '~']) && Path::new(line).exists() {
        return (line.to_owned(), String::new());
    }
    let mut quote = None;
    let mut escaped = false;
    for (at, c) in line.char_indices() {
        match (quote, c) {
            _ if escaped => escaped = false,
            (_, '\\') => escaped = true,
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, ' ') => {
                return (
                    line[..at].trim_matches(['"', '\'']).to_owned(),
                    line[at..].trim().to_owned(),
                );
            }
            _ => {}
        }
    }
    (line.trim_matches(['"', '\'']).to_owned(), String::new())
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Key {
    pub id: String,
    pub name: String,
    /// The last characters, to tell keys apart.
    pub tail: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Look {
    #[default]
    Automatic,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub tunnels: Vec<Tunnel>,
    pub keys: Vec<Key>,
    pub look: Look,
    pub notify: bool,
    pub update: bool,
    /// The tunnel client the user chose; empty to find one.
    pub client: String,
    /// The app asked once whether to open at login.
    pub welcomed: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            tunnels: Vec::new(),
            keys: Vec::new(),
            look: Look::default(),
            notify: true,
            update: true,
            client: String::new(),
            welcomed: false,
        }
    }
}

impl Config {
    pub fn tunnel(&self, id: &str) -> Option<&Tunnel> {
        self.tunnels.iter().find(|t| t.id == id)
    }

    /// The other tunnel that has this tunnel ID.
    pub fn twin(&self, id: &str, tunnel_id: &str) -> Option<&Tunnel> {
        let tunnel_id = tunnel_id.trim();
        self.tunnels
            .iter()
            .find(|t| t.id != id && !tunnel_id.is_empty() && t.tunnel_id == tunnel_id)
    }

    /// An alias made of `name` that no tunnel has, here or in `taken`.
    pub fn free_alias(&self, id: &str, name: &str, taken: &[String]) -> String {
        let base = alias_of(name);
        let used = |alias: &str| {
            taken.iter().any(|t| t == alias)
                || self.tunnels.iter().any(|t| t.id != id && t.alias == alias)
        };
        std::iter::once(base.clone())
            .chain((2..).map(|n| format!("{base}-{n}")))
            .find(|alias| !used(alias))
            .expect("numbers don't end")
    }
}

/// As the tunnel client writes aliases: lower case letters, digits and single hyphens.
pub fn alias_of(name: &str) -> String {
    let mut alias = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            alias.push(c);
        } else if !alias.ends_with('-') {
            alias.push('-');
        }
    }
    match alias.trim_matches('-') {
        "" => "tunnel".to_owned(),
        alias => alias.to_owned(),
    }
}

/// As the tunnel client has it: `tunnel_`, sometimes four letters or digits and another `_`, and 32
/// letters or digits.
pub fn valid_tunnel_id(id: &str) -> bool {
    let small = |s: &str, count: usize| {
        s.len() == count
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    id.trim()
        .strip_prefix("tunnel_")
        .is_some_and(|rest| match rest.split_once('_') {
            Some((space, rest)) => small(space, 4) && small(rest, 32),
            None => small(rest, 32),
        })
}

pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("{nanos:x}{n:x}")
}

/// Reads `path`. A file that can't be read is set aside, never written over.
pub fn load(path: &Path) -> Config {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(why) => {
            if why.kind() != io::ErrorKind::NotFound {
                log::warn!("the settings could not be read: {why}");
            }
            return Config::default();
        }
    };
    serde_json::from_str(&text).unwrap_or_else(|why| {
        log::warn!("the settings are damaged and were set aside: {why}");
        let _ = fs::rename(path, path.with_extension("damaged.json"));
        Config::default()
    })
}

/// Writes all of the file or none of it, for this user only.
pub fn save(path: &Path, config: &Config) -> io::Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let part: PathBuf = path.with_extension("part");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&part)?;
    file.write_all(&serde_json::to_vec_pretty(config)?)?;
    file.sync_all()?;
    fs::rename(part, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_does_not_reconnect_but_a_server_does() {
        let one = Tunnel {
            name: "One".into(),
            url: "http://localhost/mcp".into(),
            ..Tunnel::default()
        };
        let renamed = Tunnel {
            name: "Two".into(),
            on: true,
            ..one.clone()
        };
        assert!(one.connects_as(&renamed));
        let moved = Tunnel {
            url: "http://localhost:1/mcp".into(),
            ..one.clone()
        };
        assert!(!one.connects_as(&moved));
        let new_secret = Tunnel {
            secrets: 1,
            ..one.clone()
        };
        assert!(!one.connects_as(&new_secret));
    }

    #[test]
    fn aliases_are_as_the_client_writes_them_and_never_shared() {
        assert_eq!(alias_of("Project  files!"), "project-files");
        assert_eq!(alias_of("日本"), "tunnel");
        let config = Config {
            tunnels: vec![Tunnel {
                id: "a".into(),
                alias: "notes".into(),
                ..Tunnel::default()
            }],
            ..Config::default()
        };
        assert_eq!(
            config.free_alias("b", "Notes", &["notes-2".into()]),
            "notes-3"
        );
        assert_eq!(config.free_alias("a", "Notes", &[]), "notes");
    }

    #[test]
    fn a_pasted_command_line_is_split() {
        let split = |line| {
            let (command, arguments) = split_command(line);
            format!("{command}|{arguments}")
        };
        assert_eq!(
            split("npx -y my-server --stdio"),
            "npx|-y my-server --stdio"
        );
        assert_eq!(split("  uvx  "), "uvx|");
        assert_eq!(split("\"/a b/c\" serve"), "/a b/c|serve");
    }

    #[test]
    fn command_lines_keep_paths_with_spaces_whole() {
        let tunnel = Tunnel {
            command: "/Applications/My App/serve".into(),
            arguments: "--root \"a b\"".into(),
            ..Tunnel::default()
        };
        assert_eq!(
            tunnel.command_line(),
            "\"/Applications/My App/serve\" --root \"a b\""
        );
        let home = std::env::var("HOME").unwrap();
        let tunnel = Tunnel {
            command: "files".into(),
            arguments: "~/Projects a~b".into(),
            ..Tunnel::default()
        };
        assert_eq!(tunnel.command_line(), format!("files {home}/Projects a~b"));
    }

    #[test]
    fn tunnel_ids_are_told_from_other_ids() {
        let id = "68c1f0a94be27d3568c1f0a94be27d35";
        assert!(valid_tunnel_id(&format!(" tunnel_{id} ")));
        assert!(valid_tunnel_id(&format!("tunnel_ab12_{id}")));
        for wrong in [
            "tunnel_".to_owned(),
            format!("asst_{id}"),
            format!("tunnel_{}", &id[1..]),
            format!("tunnel_{}", id.to_uppercase()),
            format!("tunnel_abc_{id}"),
        ] {
            assert!(!valid_tunnel_id(&wrong), "{wrong}");
        }
    }

    #[test]
    fn settings_survive_a_round_trip_and_damage_is_set_aside() {
        let folder = std::env::temp_dir().join(format!("tunnelhand-{}", new_id()));
        let path = folder.join("settings.json");
        let config = Config {
            tunnels: vec![Tunnel {
                id: "a".into(),
                on: true,
                ..Tunnel::default()
            }],
            notify: false,
            ..Config::default()
        };
        save(&path, &config).unwrap();
        assert_eq!(load(&path), config);
        fs::write(&path, "{").unwrap();
        assert_eq!(load(&path), Config::default());
        assert!(path.with_extension("damaged.json").exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
