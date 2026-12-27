use crate::flags::{self, Flags};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub motion: String,
    pub look: Look,
    pub performance: Performance,
    pub flags: Flags,
    pub profiles: Vec<Profile>,
    pub session: Session,
    pub install_dir: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub place_id: String,
    /// The code from a private server link. Never leaves this PC.
    pub server: String,
    pub flags: Flags,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Look { pub color: String, pub shape: String, pub quick: bool }
impl Default for Look { fn default() -> Self { Look { color: "blue".into(), shape: "starlite".into(), quick: false } } }

/// Standard Windows options for one program, the same ones Windows Settings offers.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Performance { pub gpu: bool, pub classic_fullscreen: bool, pub priority: String }
impl Default for Performance { fn default() -> Self { Performance { gpu: false, classic_fullscreen: false, priority: "normal".into() } } }

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Session {
    pub power_plan: bool,
    pub close_after: bool,
    pub discord: bool,
    /// Fetch Roblox updates after a session, so the next launch doesn't wait.
    pub update_ahead: bool,
    pub apps: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            motion: "full".into(),
            look: Look::default(),
            performance: Performance::default(),
            flags: Flags::new(),
            profiles: vec![],
            session: Session { close_after: true, ..Default::default() },
            install_dir: None,
        }
    }
}

const PREFIX: &str = "SL1.";
const MAX_CODE_BYTES: u64 = 256 * 1024;

impl Settings {
    pub fn sanitise(&mut self) {
        if self.motion != "reduced" { self.motion = "full".into(); }
        let known = |v: &mut String, all: &[&str]| if !all.contains(&v.as_str()) { *v = all[0].into(); };
        known(&mut self.look.color, &["blue", "violet", "rose", "gold", "mint"]);
        known(&mut self.look.shape, &["starlite", "swan", "crown", "fox"]);
        known(&mut self.performance.priority, &["normal", "above", "high"]);
        flags::sanitise(&mut self.flags, false);
        self.profiles.truncate(100);
        for (i, p) in self.profiles.iter_mut().enumerate() {
            p.name = p.name.trim().chars().take(60).collect();
            p.place_id.retain(|c| c.is_ascii_digit());
            p.place_id.truncate(20);
            p.server.retain(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            p.server.truncate(200);
            if p.id.is_empty() { p.id = format!("p{i}-{}", p.place_id); }
            flags::sanitise(&mut p.flags, true);
        }
        self.profiles.retain(|p| !p.name.is_empty() && !p.place_id.is_empty());
        self.session.apps.truncate(20);
    }

    /// An unreadable file is kept beside the new one, so nothing is lost silently.
    pub fn load(path: &Path) -> Settings {
        let Ok(text) = std::fs::read_to_string(path) else { return Settings::default() };
        match serde_json::from_str::<Settings>(&text) {
            Ok(mut s) => { s.sanitise(); s }
            Err(_) => {
                let _ = std::fs::rename(path, path.with_extension("broken.json"));
                Settings::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let go = || -> std::io::Result<()> {
            if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }
            let tmp = path.with_extension("tmp");
            std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
            std::fs::rename(&tmp, path)
        };
        go().map_err(|e| format!("Couldn't save your settings: {e}"))
    }

    /// Setup codes leave out app paths and folders: they're specific to one PC,
    /// and a code from someone else must never choose a program to run.
    pub fn to_code(&self) -> Result<String, String> {
        let mut shared = self.clone();
        shared.install_dir = None;
        shared.session.apps.clear();
        shared.profiles.iter_mut().for_each(|p| p.server.clear());
        let json = serde_json::to_vec(&shared).map_err(|e| e.to_string())?;
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::best());
        enc.write_all(&json).map_err(|e| e.to_string())?;
        Ok(format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(enc.finish().map_err(|e| e.to_string())?)))
    }

    /// Reads a code, keeping this PC's own app list and folder.
    pub fn from_code(code: &str, local: &Settings) -> Result<Settings, String> {
        let bad = || "That setup code isn't complete. Copy the whole code, starting with SL1.".to_string();
        let body: String = code.split_whitespace().collect();
        let body = body.strip_prefix(PREFIX).ok_or_else(bad)?;
        let bytes = URL_SAFE_NO_PAD.decode(body).map_err(|_| bad())?;
        let mut json = String::new();
        DeflateDecoder::new(&bytes[..]).take(MAX_CODE_BYTES).read_to_string(&mut json).map_err(|_| bad())?;
        let mut s: Settings = serde_json::from_str(&json).map_err(|_| bad())?;
        s.install_dir = local.install_dir.clone();
        s.session.apps = local.session.apps.clone();
        s.sanitise();
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Settings {
        let mut s = Settings::default();
        s.flags.insert("FFlagDebugSkyGray".into(), "True".into());
        s.profiles.push(Profile { id: "a".into(), name: "Arena".into(), place_id: "123".into(), server: "PRIVATE".into(), flags: Flags::new() });
        s.session.apps.push("C:\\mine.exe".into());
        s.install_dir = Some("D:\\Games".into());
        s
    }
    #[test]
    fn code_round_trips_without_local_paths() {
        let code = sample().to_code().unwrap();
        let got = Settings::from_code(&format!("  {code}\n"), &Settings::default()).unwrap();
        assert_eq!(got.flags, sample().flags);
        assert_eq!((got.profiles[0].place_id.as_str(), got.profiles[0].server.as_str()), ("123", ""));
        assert!(got.session.apps.is_empty() && got.install_dir.is_none());
    }
    #[test]
    fn hostile_code_cannot_add_programs_or_flags() {
        let json = r#"{"flags":{"FFlagEvil":"True"},"session":{"apps":["evil.exe"]},"install_dir":"X:\\"}"#;
        let mut e = DeflateEncoder::new(Vec::new(), Compression::best());
        e.write_all(json.as_bytes()).unwrap();
        let code = format!("SL1.{}", URL_SAFE_NO_PAD.encode(e.finish().unwrap()));
        let got = Settings::from_code(&code, &sample()).unwrap();
        assert!(got.flags.is_empty());
        assert_eq!(got.session.apps, sample().session.apps);
        assert_eq!(got.install_dir, sample().install_dir);
    }
    #[test]
    fn bad_codes_are_refused() {
        for c in ["", "hello", "SL1.", "SL1.!!!", "SL1.AAAA"] {
            assert!(Settings::from_code(c, &Settings::default()).is_err(), "{c}");
        }
    }
    #[test]
    fn saves_loads_and_keeps_broken_files() {
        let dir = std::env::temp_dir().join(format!("starlite-test-{}", std::process::id()));
        let p = dir.join("settings.json");
        sample().save(&p).unwrap();
        sample().save(&p).unwrap();
        assert_eq!(Settings::load(&p), sample());
        std::fs::write(&p, "{oops").unwrap();
        assert_eq!(Settings::load(&p), Settings::default());
        assert!(dir.join("settings.broken.json").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
