//! Website Play buttons open `roblox-player:` links. Starlite handles them only
//! after you turn that on, and puts back whatever was there before.
use std::path::Path;

/// Links carry a one-time sign-in ticket, so they're never logged or saved.
pub fn is_link(s: &str) -> bool {
    let s = s.to_ascii_lowercase();
    s.starts_with("roblox-player:") || s.starts_with("roblox:")
}

pub fn from_args(args: &[String]) -> Option<String> { args.iter().skip(1).find(|a| is_link(a)).cloned() }

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(a), Some(c)) = (hex(b[i + 1]), hex(b[i + 2])) { out.push((a * 16 + c) as u8); i += 3; continue; }
        }
        out.push(b[i]); i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn place_id(link: &str) -> Option<String> {
    let text = decode(link).to_ascii_lowercase();
    let from = text.find("placeid=")? + 8;
    let id: String = text[from..].chars().take_while(char::is_ascii_digit).collect();
    (!id.is_empty()).then_some(id)
}

/// A link that opens a game, and its private server when there's a code.
pub fn to_game(place: &str, server: &str) -> Option<String> {
    let ok = !place.is_empty() && place.chars().all(|c| c.is_ascii_digit()) && server.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| format!("roblox://experiences/start?placeId={place}{}", if server.is_empty() { String::new() } else { format!("&linkCode={server}") }))
}

/// The release channel Roblox put in the link, if any.
pub fn channel(link: &str) -> Option<String> {
    let text = link.to_ascii_lowercase();
    let from = text.find("+channel:")? + 9;
    let c: String = text[from..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    (!c.is_empty() && c != "production").then_some(c)
}

#[cfg(windows)]
mod os {
    use super::*;
    use serde::{Deserialize, Serialize};
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    const KEYS: [&str; 2] = ["roblox-player", "roblox"];
    const CHANNEL: &str = r"SOFTWARE\ROBLOX Corporation\Environments\RobloxPlayer\Channel";

    #[derive(Serialize, Deserialize, Default)]
    struct Before { key: String, command: Option<String>, icon: Option<String> }

    fn hkcu() -> RegKey { RegKey::predef(HKEY_CURRENT_USER) }
    fn base(k: &str) -> String { format!(r"Software\Classes\{k}") }
    fn command(k: &str) -> Option<String> { hkcu().open_subkey(format!(r"{}\shell\open\command", base(k))).ok()?.get_value("").ok() }
    fn ours(exe: &Path) -> String { format!("\"{}\" \"%1\"", exe.display()) }

    pub fn active(exe: &Path) -> bool { KEYS.iter().all(|k| command(k).is_some_and(|c| c.eq_ignore_ascii_case(&ours(exe)))) }

    fn write(k: &str, cmd: &str, icon: &str) -> std::io::Result<()> {
        let (root, _) = hkcu().create_subkey(base(k))?;
        root.set_value("", &"URL: Roblox Protocol")?;
        root.set_value("URL Protocol", &"")?;
        root.create_subkey("DefaultIcon")?.0.set_value("", &icon)?;
        root.create_subkey(r"shell\open\command")?.0.set_value("", &cmd)
    }

    pub fn enable(exe: &Path, backup: &Path) -> Result<(), String> {
        let go = || -> std::io::Result<()> {
            if !backup.exists() {
                let before: Vec<Before> = KEYS.iter().map(|k| Before { key: k.to_string(), command: command(k),
                    icon: hkcu().open_subkey(format!(r"{}\DefaultIcon", base(k))).and_then(|r| r.get_value("")).ok() }).collect();
                std::fs::write(backup, serde_json::to_string_pretty(&before)?)?;
            }
            for k in KEYS { write(k, &ours(exe), &exe.display().to_string())?; }
            Ok(())
        };
        go().map_err(|e| format!("Windows didn’t let Starlite open Roblox links: {e}"))
    }

    fn program(cmd: &str) -> &str {
        let c = cmd.trim();
        if let Some(rest) = c.strip_prefix('"') { rest.split('"').next().unwrap_or("") } else { c.split(" %1").next().unwrap_or(c).trim() }
    }

    pub fn restore(backup: &Path) -> Result<(), String> {
        let before: Vec<Before> = std::fs::read_to_string(backup).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        // The official player moves folders when it updates, so ask Windows where it is now.
        let official = hkcu().open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\roblox-player").ok()
            .and_then(|k| k.get_value::<String, _>("InstallLocation").ok())
            .map(|d| Path::new(&d).join(crate::roblox::EXE)).filter(|p| p.exists());
        for k in KEYS {
            let old = before.iter().find(|b| b.key == k);
            let done = if let Some((c, b)) = old.and_then(|b| b.command.as_ref().map(|c| (c, b))).filter(|(c, _)| Path::new(program(c)).exists()) {
                write(k, c, b.icon.as_deref().unwrap_or(program(c)))
            } else if let Some(p) = &official {
                write(k, &format!("\"{}\" %1", p.display()), &p.display().to_string())
            } else {
                match hkcu().delete_subkey_all(base(k)) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) }
            };
            done.map_err(|e| format!("Couldn’t restore Roblox links: {e}"))?;
        }
        let _ = std::fs::remove_file(backup);
        Ok(())
    }

    pub fn saved_channel() -> Option<String> {
        hkcu().open_subkey(CHANNEL).ok()?.get_value::<String, _>("www.roblox.com").ok()
            .filter(|c| !c.is_empty() && c != "production" && c.chars().all(|x| x.is_ascii_alphanumeric() || x == '-' || x == '_'))
    }

    /// Records the channel Roblox chose, as the official launcher does, so the player agrees with it.
    pub fn save_channel(c: Option<&str>) {
        if let Ok((k, _)) = hkcu().create_subkey(CHANNEL) { let _ = k.set_value("www.roblox.com", &c.unwrap_or("")); }
    }

    #[cfg(test)]
    #[test]
    fn finds_the_program() {
        assert_eq!(program(r#""C:\a b\R.exe" %1"#), r"C:\a b\R.exe");
        assert_eq!(program(r"C:\a\R.exe %1"), r"C:\a\R.exe");
    }
}

#[cfg(not(windows))]
mod os {
    use super::*;
    // Lets the interface be exercised on Linux. A real handler comes with Linux support.
    pub fn active(_: &Path) -> bool { false }
    pub fn enable(_: &Path, _: &Path) -> Result<(), String> { Err("Website launching isn’t available on Linux yet.".into()) }
    pub fn restore(_: &Path) -> Result<(), String> { Ok(()) }
    pub fn saved_channel() -> Option<String> { None }
    pub fn save_channel(_: Option<&str>) {}
}
pub use os::*;

#[cfg(test)]
mod tests {
    use super::*;
    const WEB: &str = "roblox-player:1+launchmode:play+gameinfo:SECRET+placelauncherurl:https%3A%2F%2Fwww.roblox.com%2FGame%2FPlaceLauncher.ashx%3Frequest%3DRequestGame%26placeId%3D286090429%26isPlayTogetherGame%3Dfalse+channel:zLive+LaunchExp:InApp";
    #[test]
    fn reads_links() {
        assert_eq!(place_id(WEB).as_deref(), Some("286090429"));
        assert_eq!(channel(WEB).as_deref(), Some("zlive"));
        assert_eq!(place_id("roblox://experiences/start?placeId=42&x=1").as_deref(), Some("42"));
        assert_eq!(place_id("roblox-player:1+launchmode:app"), None);
        assert_eq!(channel("roblox-player:1+channel:production"), None);
        assert_eq!(channel("roblox-player:1+channel:+x:y"), None);
        assert_eq!(decode("100%"), "100%"); assert_eq!(decode("a%2"), "a%2"); assert_eq!(decode("%41"), "A");
    }
    #[test]
    fn builds_game_links() {
        assert_eq!(to_game("42", "").as_deref(), Some("roblox://experiences/start?placeId=42"));
        assert_eq!(place_id(&to_game("42", "a-B_9").unwrap()).as_deref(), Some("42"));
        assert!(to_game("4 2", "").is_none() && to_game("42", "a&b=c").is_none() && to_game("", "").is_none());
    }
    #[test]
    fn only_accepts_roblox_links() {
        let a = |s: &str| from_args(&["Starlite.exe".into(), s.into()]);
        assert!(a("--help").is_none() && a("https://evil").is_none() && a("roblox-studio:1").is_none());
        assert!(a("Roblox-Player:1").is_some());
    }
}
