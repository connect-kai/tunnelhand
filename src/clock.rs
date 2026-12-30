//! Times as people say them, in this Mac's time zone.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// `3 h 12 min`, `41 min`, `12 s`.
pub fn span(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3600 => format!("{} min", seconds / 60),
        3600..86400 => match (seconds / 3600, seconds % 3600 / 60) {
            (h, 0) => format!("{h} h"),
            (h, m) => format!("{h} h {m} min"),
        },
        _ => match seconds / 86400 {
            1 => "1 day".to_owned(),
            d => format!("{d} days"),
        },
    }
}

fn parts(at: u64) -> libc::tm {
    // SAFETY: `localtime_r` fills the whole struct it is given.
    unsafe {
        let mut out = std::mem::zeroed();
        libc::localtime_r(&(at as libc::time_t), &mut out);
        out
    }
}

/// `09:12` today, `Yesterday`, else `27 Dec`.
pub fn moment(at: u64) -> String {
    let (then, today) = (parts(at), parts(now()));
    let day = |t: &libc::tm| (t.tm_year, t.tm_yday);
    if day(&then) == day(&today) {
        return format!("{:02}:{:02}", then.tm_hour, then.tm_min);
    }
    if day(&then) == day(&parts(now().saturating_sub(86400))) {
        return "Yesterday".to_owned();
    }
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!(
        "{} {}",
        then.tm_mday,
        MONTHS[then.tm_mon.clamp(0, 11) as usize]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_are_short() {
        let all = [5, 61, 3600, 11520, 90000, 200000].map(span);
        assert_eq!(
            all,
            ["5 s", "1 min", "1 h", "3 h 12 min", "1 day", "2 days"]
        );
    }

    #[test]
    fn today_is_a_time() {
        assert_eq!(moment(now()).len(), 5);
        assert_eq!(moment(now() - 86400), "Yesterday");
    }
}
