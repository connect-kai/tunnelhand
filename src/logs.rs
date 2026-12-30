//! The tunnel client's log, read for people.

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Line {
    pub time: String,
    pub words: String,
    pub bad: bool,
}

const TAIL: u64 = 256 * 1024;
const MOST: usize = 200;

fn tail(file: &Path) -> std::io::Result<Vec<u8>> {
    let mut f = File::open(file)?;
    let size = f.metadata()?.len();
    f.seek(SeekFrom::Start(size.saturating_sub(TAIL)))?;
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    if size > TAIL {
        // The first line is cut.
        let end = bytes.iter().position(|b| *b == b'\n').map_or(0, |n| n + 1);
        bytes.drain(..end);
    }
    Ok(bytes)
}

/// OpenAI told the client that runs as `instance` about its tunnel.
pub fn signed_in(file: &Path, instance: &str) -> bool {
    let bytes = tail(file).unwrap_or_default();
    !instance.is_empty()
        && String::from_utf8_lossy(&bytes)
            .lines()
            .any(|l| l.contains("\"tunnel metadata fetched\"") && l.contains(instance))
}

/// How the client puts itself together, which says nothing to anyone else.
fn wiring(v: &Value) -> bool {
    let msg = v["msg"].as_str().unwrap_or_default();
    v.get("stacktrace").is_some()
        || v.get("callee").is_some()
        || ["invoking", "invoked", "run", "started", "decorated"].contains(&msg)
        || msg.contains("fxevent")
}

/// The last lines of `file`, oldest first.
pub fn read(file: &Path) -> Vec<Line> {
    let bytes = tail(file).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<Line> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(line)
        .collect();
    lines[lines.len().saturating_sub(MOST)..].to_vec()
}

fn line(raw: &str) -> Option<Line> {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return Some(Line {
            time: String::new(),
            words: raw.to_owned(),
            bad: false,
        });
    };
    if wiring(&v) {
        return None;
    }
    let text = |name: &str| v[name].as_str().unwrap_or_default();
    // It puts a picture before some of them.
    let mut words = text("msg")
        .trim_start_matches(|c: char| !c.is_ascii() || c == ' ')
        .to_owned();
    if let Some(first) = words.get(..1) {
        words = first.to_uppercase() + &words[1..];
    }
    for part in ["rpc_method", "error", "reason"] {
        if !text(part).is_empty() {
            words = format!("{words}: {}", text(part));
        }
    }
    Some(Line {
        time: text("time").get(11..19).unwrap_or_default().to_owned(),
        words,
        bad: matches!(text("level"), "WARN" | "ERROR"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_becomes_a_sentence() {
        let l = line(
            r#"{"time":"2026-12-29T19:38:58.7-05:00","level":"WARN","msg":"poll failed","error":"network_error","tunnel_id":"x"}"#,
        )
        .unwrap();
        assert_eq!(
            (l.time.as_str(), l.words.as_str(), l.bad),
            ("19:38:58", "Poll failed: network_error", true)
        );
        assert_eq!(line("plain").unwrap().words, "plain");
        assert_eq!(line(r#"{"msg":"provided","stacktrace":{}}"#), None);
    }
}
