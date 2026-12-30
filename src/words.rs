//! What the app says about a tunnel.

use crate::{
    client::{Problem, Trouble},
    clock,
    engine::{Check, Live, Phase},
};

pub fn phase(phase: Phase) -> &'static str {
    match phase {
        Phase::Disconnected => "Disconnected",
        Phase::Connecting => "Connecting",
        Phase::Connected => "Connected",
        Phase::Reconnecting => "Reconnecting",
        Phase::Failed => "Failed",
    }
}

/// What went wrong, and more about it.
pub fn problem(p: &Problem) -> (String, String) {
    let about = &p.about;
    let (title, note) = match p.trouble {
        Trouble::NoClient => (
            "The tunnel client is missing",
            "Tunnelhand needs it to connect. It can get it from OpenAI again.".to_owned(),
        ),
        Trouble::NoKey => (
            "The runtime key is missing",
            "It isn’t in Keychain any more. Choose another key to connect again.".to_owned(),
        ),
        Trouble::Keychain => (
            "Keychain didn’t give the runtime key",
            "Try again, and choose Always Allow when macOS asks.".to_owned(),
        ),
        Trouble::KeyRefused => (
            "OpenAI refused the runtime key",
            "It may have been revoked, or it can’t use this tunnel. Choose another key to connect again.".to_owned(),
        ),
        Trouble::NoTunnel => (
            "OpenAI doesn’t know this tunnel",
            "Check the tunnel ID, and that the key belongs to the same organisation.".to_owned(),
        ),
        Trouble::NoCommand => (
            "The MCP server didn’t start",
            format!("The command “{about}” wasn’t found on this Mac."),
        ),
        Trouble::SecretInCommand => (
            "There is a secret in the command",
            "The tunnel client doesn’t accept one there. Put it in an environment variable.".to_owned(),
        ),
        Trouble::ServerSilent => (
            "The MCP server doesn’t answer",
            format!("Nothing answers at {about}. Start it, and the tunnel connects by itself."),
        ),
        Trouble::ServerStopped => (
            "The MCP server stopped answering",
            format!("“{about}” ended or gave an answer that isn’t MCP. The log says more."),
        ),
        Trouble::InUse => (
            "Something else runs this tunnel",
            format!("The tunnel client already runs it as “{about}”. Stop that one first."),
        ),
        Trouble::Unknown => (
            "The tunnel client stopped",
            if about.is_empty() { "The log says more.".to_owned() } else { about.clone() },
        ),
    };
    (title.to_owned(), note)
}

/// The button that leads to what fixes it.
pub fn fix(trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::NoClient => "Get the tunnel client",
        Trouble::NoKey | Trouble::KeyRefused | Trouble::Keychain => "Choose a key",
        Trouble::NoTunnel => "Check the tunnel ID",
        Trouble::NoCommand | Trouble::SecretInCommand | Trouble::ServerStopped => {
            "Check the command"
        }
        Trouble::ServerSilent => "Check the address",
        Trouble::InUse | Trouble::Unknown => "Show the log",
    }
}

/// One line under the name.
pub fn line(live: &Live, online: bool) -> String {
    match live.phase {
        Phase::Connected => match clock::now().saturating_sub(live.since) {
            0..60 => "Connected just now".to_owned(),
            s => format!("Connected for {}", clock::span(s)),
        },
        Phase::Failed => live
            .problem
            .as_ref()
            .map_or("Failed".to_owned(), |p| problem(p).0),
        Phase::Connecting | Phase::Reconnecting if !online => "Waiting for the network".to_owned(),
        Phase::Connecting => "Connecting…".to_owned(),
        Phase::Reconnecting => "Reconnecting…".to_owned(),
        Phase::Disconnected => "Disconnected".to_owned(),
    }
}

pub const CHECKS: [&str; 3] = ["Tunnel client", "OpenAI", "MCP server"];

pub fn check(at: usize, live: &Live, online: bool) -> String {
    let words = match (live.checks[at], at) {
        (Check::Good, 0) => "Running",
        (Check::Good, 1) => "Tunnel accepted",
        (Check::Good, _) if live.unproven => "Ready for the first request",
        (Check::Good, _) if live.server.is_empty() => "Answering",
        (Check::Good, _) => return live.server.clone(),
        (Check::Doing, 0) if !online => "Waiting for the network",
        (Check::Doing, 0) => "Starting…",
        (Check::Doing, 1) if !online => "Waiting for the network",
        (Check::Doing, 1) => "Connecting…",
        (Check::Doing, _) => "Waiting for an answer…",
        (Check::Waiting, 0) => "Not running",
        (Check::Waiting, _) => "–",
        (Check::Bad, _) => match live.problem.as_ref().map(|p| p.trouble) {
            Some(Trouble::KeyRefused) => "Refused the key",
            Some(Trouble::NoTunnel) => "Unknown tunnel",
            Some(Trouble::NoKey | Trouble::Keychain) => "No key",
            Some(Trouble::NoClient) => "Missing",
            Some(Trouble::InUse) => "In use elsewhere",
            Some(Trouble::NoCommand | Trouble::SecretInCommand) => "Didn’t start",
            Some(Trouble::ServerSilent) => "No answer",
            _ => "Stopped",
        },
    };
    words.to_owned()
}
