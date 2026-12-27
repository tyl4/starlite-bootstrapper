//! How long Roblox was open, kept in one small file on this PC.
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Entry {
    pub start: u64,
    pub secs: u64,
    /// The game a session was started for, when Starlite knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
}

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Totals { pub week: u64, pub all: u64 }

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
pub fn load(p: &Path) -> Vec<Entry> { std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }

/// Updates the running session's entry, so a crash loses a minute at most.
pub fn record(p: &Path, e: Entry) {
    let mut all = load(p);
    match all.last_mut() { Some(l) if l.start == e.start => *l = e, _ => all.push(e) }
    // Very old sessions are folded together so the file stays small.
    while all.len() > 2000 { let old = all.remove(0); all[0].secs += old.secs; }
    let tmp = p.with_extension("tmp");
    if let Ok(t) = serde_json::to_string(&all) { if std::fs::write(&tmp, t).is_ok() { let _ = std::fs::rename(tmp, p); } }
}
pub fn totals(p: &Path, now: u64) -> Totals {
    load(p).iter().fold(Totals::default(), |t, e| Totals { all: t.all + e.secs, week: t.week + if now.saturating_sub(e.start) < 7 * 86400 { e.secs } else { 0 } })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_time() {
        let p = std::env::temp_dir().join(format!("starlite-play-{}.json", std::process::id()));
        let n = 10_000_000;
        record(&p, Entry { start: 5, secs: 100, place: None });
        record(&p, Entry { start: n - 60, secs: 30, place: None });
        record(&p, Entry { start: n - 60, secs: 60, place: Some("42".into()) });
        assert_eq!(totals(&p, n), Totals { week: 60, all: 160 });
        std::fs::write(&p, r#"[{"start":1,"secs":2}]"#).unwrap();
        assert_eq!(load(&p)[0].place, None, "older files still load");
        let _ = std::fs::remove_file(p);
    }
}
