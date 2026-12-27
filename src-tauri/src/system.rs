//! Small, reversible things Starlite asks the operating system to do.
use std::path::Path;

/// True while the Roblox player is running. Reads the process list only, and
/// never opens a handle to Roblox itself.
#[cfg(windows)]
pub fn running(exe: &str) -> bool {
    use windows_sys::Win32::{Foundation::*, System::Diagnostics::ToolHelp::*};
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE { return false; }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let (mut ok, mut found) = (Process32FirstW(snap, &mut e), false);
        while ok != 0 && !found {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            found = String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(exe);
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
        found
    }
}
#[cfg(not(windows))]
pub fn running(exe: &str) -> bool {
    std::process::Command::new("pgrep").args(["-f", &format!("/{exe}")]).output().is_ok_and(|o| o.status.success())
}

/// Starts Roblox and lets go of it straight away.
#[cfg_attr(not(windows), allow(unused_variables))]
pub fn start_player(exe: &Path, link: Option<&str>, priority: &str) -> Result<(), String> {
    #[cfg(all(not(windows), not(debug_assertions)))]
    return Err("Opening Roblox on Linux isn’t built yet.".into());
    #[allow(unreachable_code)]
    let mut c = std::process::Command::new(exe);
    if let Some(d) = exe.parent() { c.current_dir(d); }
    if let Some(l) = link { c.arg(l); }
    #[cfg(windows)] {
        use std::os::windows::process::CommandExt;
        match priority { "above" => { c.creation_flags(0x8000); } "high" => { c.creation_flags(0x80); } _ => {} }
    }
    match c.spawn() {
        Ok(_child) => Ok(()),
        Err(e) if e.raw_os_error() == Some(740) =>
            Err("Windows is set to run Roblox as administrator. Turn that off in the file’s compatibility settings.".into()),
        Err(e) => Err(format!("Windows couldn’t open Roblox: {e}")),
    }
}

/// Opens an app the way a double-click would, so shortcuts work too.
#[cfg(windows)]
pub fn open_app(path: &str) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWMINNOACTIVE};
    let w = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (file, dir) = (w(path.as_ref()), w(Path::new(path).parent().unwrap_or(Path::new("")).as_os_str()));
    unsafe { ShellExecuteW(std::ptr::null_mut(), std::ptr::null(), file.as_ptr(), std::ptr::null(), dir.as_ptr(), SW_SHOWMINNOACTIVE) as isize > 32 }
}
#[cfg(not(windows))]
pub fn open_app(path: &str) -> bool { std::process::Command::new(path).spawn().is_ok() }

const HIGH: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

#[cfg(windows)]
fn powercfg(args: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let o = std::process::Command::new("powercfg").args(args).creation_flags(0x0800_0000).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}
#[cfg(not(windows))]
fn powercfg(_: &[&str]) -> Option<String> { None }

fn plan_id(text: &str) -> Option<String> {
    text.split(|c: char| !(c.is_ascii_hexdigit() || c == '-'))
        .find(|w| w.len() == 36 && w.matches('-').count() == 4).map(|s| s.to_ascii_lowercase())
}
/// Plans already as fast or faster are left alone.
fn already_fast(text: &str) -> bool {
    let t = text.to_lowercase();
    t.contains(HIGH) || t.contains("ultimate") || t.contains("high performance")
}

/// Switches to High performance. The old plan is written to disk first, so it
/// can be put back even if the PC loses power mid-game.
pub fn boost_power(note: &Path) {
    let Some(now) = powercfg(&["/getactivescheme"]) else { return };
    if already_fast(&now) { return; }
    let Some(id) = plan_id(&now) else { return };
    if std::fs::write(note, &id).is_ok() && powercfg(&["/setactive", HIGH]).is_none() { let _ = std::fs::remove_file(note); }
}
/// Puts the old plan back, unless you've picked a different one since.
pub fn restore_power(note: &Path) {
    let Some(old) = std::fs::read_to_string(note).ok().and_then(|t| plan_id(&t)) else { return };
    if let Some(now) = powercfg(&["/getactivescheme"]) {
        if now.to_lowercase().contains(HIGH) && powercfg(&["/setactive", &old]).is_none() { return; }
        let _ = std::fs::remove_file(note);
    }
}

/// Adds or removes one option in Windows' compatibility list, keeping any others.
#[cfg_attr(not(windows), allow(dead_code))]
fn with_option(now: &str, option: &str, on: bool) -> Option<String> {
    let mut all: Vec<&str> = now.split_whitespace().filter(|w| *w != "~" && !w.eq_ignore_ascii_case(option)).collect();
    if on { all.push(option); }
    (!all.is_empty()).then(|| format!("~ {}", all.join(" ")))
}

/// Applies per-program Windows options to the current player. Each Roblox
/// update lives at a new path, so settings are carried over and old ones cleared.
#[cfg(windows)]
pub fn tune(versions: &Path, exe: Option<&Path>, gpu: bool, classic_fullscreen: bool) -> std::io::Result<()> {
    use winreg::{enums::*, RegKey};
    const FAST: &str = "GpuPreference=2;";
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let root = format!("{}\\", versions.display()).to_lowercase();
    let mine = exe.map(|e| e.display().to_string());
    for (path, compat) in [(r"Software\Microsoft\DirectX\UserGpuPreferences", false), (r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers", true)] {
        let wanted = if compat { classic_fullscreen } else { gpu };
        if !wanted && user.open_subkey(path).is_err() { continue; }
        let (key, _) = user.create_subkey(path)?;
        let old: Vec<(String, String)> = key.enum_values().flatten().map(|(n, _)| n).filter(|n| n.to_lowercase().starts_with(&root))
            .map(|n| { let v = key.get_value(&n).unwrap_or_default(); (n, v) }).collect();
        let now = old.iter().find(|(n, _)| Some(n) == mine.as_ref()).or(old.last()).map(|o| o.1.clone()).unwrap_or_default();
        for (n, _) in &old { key.delete_value(n)?; }
        let Some(me) = &mine else { continue };
        let new = if compat { with_option(&now, "DISABLEDXMAXIMIZEDWINDOWEDMODE", wanted) }
            else if wanted { Some(FAST.to_string()) } else { Some(now).filter(|v| !v.is_empty() && v != FAST) };
        if let Some(v) = new { key.set_value(me, &v)?; }
    }
    Ok(())
}
#[cfg(not(windows))]
pub fn tune(_: &Path, _: Option<&Path>, _: bool, _: bool) -> std::io::Result<()> { Ok(()) }

/// A file name Windows accepts, made from a game's name.
pub fn file_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.trim_matches(['.', ' ']);
    if s.is_empty() { "Roblox game".into() } else { format!("Play {s}") }
}

#[cfg(windows)]
pub fn shortcut(file: &Path, exe: &Path, args: &str) -> Result<(), String> {
    use windows::{core::{Interface, HSTRING}, Win32::System::Com::*, Win32::UI::Shell::{IShellLinkW, ShellLink}};
    let (file, exe, args) = (file.to_owned(), exe.to_owned(), args.to_owned());
    std::thread::spawn(move || unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let made = (|| -> windows::core::Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(exe.as_os_str()))?;
            link.SetArguments(&HSTRING::from(args))?;
            link.SetIconLocation(&HSTRING::from(exe.as_os_str()), 0)?;
            if let Some(d) = exe.parent() { link.SetWorkingDirectory(&HSTRING::from(d.as_os_str()))?; }
            link.cast::<IPersistFile>()?.Save(&HSTRING::from(file.as_os_str()), true)
        })();
        CoUninitialize();
        made
    }).join().map_err(|_| "Windows couldn’t make the shortcut.".to_string())?.map_err(|e| format!("Windows couldn’t make the shortcut: {}", e.message()))
}
#[cfg(not(windows))]
pub fn shortcut(_: &Path, _: &Path, _: &str) -> Result<(), String> { Err("Shortcuts aren’t available on Linux yet.".into()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compatibility_options_keep_the_others() {
        assert_eq!(with_option("~ HIGHDPIAWARE", "X", true).as_deref(), Some("~ HIGHDPIAWARE X"));
        assert_eq!(with_option("~ X HIGHDPIAWARE", "X", false).as_deref(), Some("~ HIGHDPIAWARE"));
        assert_eq!(with_option("~ X", "X", false), None);
    }
    #[test]
    fn shortcut_names_are_safe() {
        assert_eq!(file_name("Tower: Defense / 2?"), "Play Tower Defense 2");
        assert!(!file_name("..\\..\\x").contains('\\'));
        assert_eq!(file_name("???"), "Roblox game");
    }
    #[test]
    fn reads_power_plans() {
        let t = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)";
        assert_eq!(plan_id(t).as_deref(), Some("381b4222-f694-41f0-9685-ff5bb260df2e"));
        assert!(!already_fast(t) && already_fast("GUID: x (Ultimate Performance)"));
        assert_eq!(plan_id("nothing"), None);
    }
}
