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

const TAIL: u64 = 96 * 1024;
const MOST: usize = 200;

/// The last lines of `file`, oldest first.
pub fn read(file: &Path) -> Vec<Line> {
    let tail = || -> std::io::Result<Vec<u8>> {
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
    };
    let bytes = tail().unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<Line> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(line)
        .collect();
    lines[lines.len().saturating_sub(MOST)..].to_vec()
}

fn line(raw: &str) -> Line {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return Line {
            time: String::new(),
            words: raw.to_owned(),
            bad: false,
        };
    };
    let text = |name: &str| v[name].as_str().unwrap_or_default();
    let mut words = text("msg").to_owned();
    if let Some(first) = words.get(..1) {
        words = first.to_uppercase() + &words[1..];
    }
    for part in ["rpc_method", "error", "reason"] {
        if !text(part).is_empty() {
            words = format!("{words}: {}", text(part));
        }
    }
    Line {
        time: text("time").get(11..19).unwrap_or_default().to_owned(),
        words,
        bad: matches!(text("level"), "WARN" | "ERROR"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_becomes_a_sentence() {
        let l = line(
            r#"{"time":"2026-12-29T19:38:58.7-05:00","level":"WARN","msg":"poll failed","error":"network_error","tunnel_id":"x"}"#,
        );
        assert_eq!(
            (l.time.as_str(), l.words.as_str(), l.bad),
            ("19:38:58", "Poll failed: network_error", true)
        );
        assert_eq!(line("plain").words, "plain");
    }
}
