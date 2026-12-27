//! One launch, start to finish: update, apply graphics, open Roblox, and look
//! after the session until it closes.
use crate::{discord, flags, links, playtime, roblox, settings::{Profile, Settings}, system};
use roblox::{Client, Fail, Installed, Servers, Step};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::Duration;

#[derive(Clone)]
pub struct Paths { pub config: PathBuf, pub local: PathBuf }
impl Paths {
    pub fn settings(&self) -> PathBuf { self.config.join("settings.json") }
    pub fn installed(&self) -> PathBuf { self.config.join("installed.json") }
    pub fn links(&self) -> PathBuf { self.config.join("links-before.json") }
    pub fn power(&self) -> PathBuf { self.config.join("power-before.txt") }
    pub fn playtime(&self) -> PathBuf { self.config.join("playtime.json") }
    /// Always a folder of Starlite's own, even inside a folder you chose.
    pub fn root(&self, s: &Settings) -> PathBuf { s.install_dir.as_ref().map(PathBuf::from).unwrap_or_else(|| self.local.clone()).join("Starlite") }
    pub fn log(&self, text: &str) {
        use std::io::Write;
        let p = self.config.join("starlite.log");
        if std::fs::metadata(&p).is_ok_and(|m| m.len() > 200_000) { let _ = std::fs::remove_file(&p); }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{} {text}", playtime::now()); }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Event {
    Plan { sizes: Vec<u64>, update: bool },
    Progress { i: usize, bytes: u64 },
    Verified { i: usize },
    Finishing,
    /// Nothing to download.
    Current,
    Running { close: bool },
    Repaired,
    Failed { message: String },
}

#[derive(Clone, Default)]
pub struct Launcher {
    run: Arc<AtomicU64>,
    pub busy: Arc<Mutex<()>>,
    game: Arc<Mutex<Option<String>>>,
    pub session: Arc<AtomicBool>,
    pub waiting: Arc<Mutex<Option<String>>>,
    pub last: Arc<Mutex<Option<String>>>,
}

pub struct Request { pub link: Option<String>, pub repair: bool }

impl Launcher {
    pub fn cancel(&self) { self.run.fetch_add(1, Ordering::SeqCst); }

    /// A new launch cancels the one before it, then waits for it to let go of its files.
    pub fn start(&self, paths: Paths, req: Request, send: impl Fn(Event) + Send + Sync + 'static, ended: impl Fn() + Send + 'static) {
        let id = self.run.fetch_add(1, Ordering::SeqCst) + 1;
        let me = self.clone();
        std::thread::spawn(move || {
            let _turn = me.busy.lock().unwrap_or_else(|e| e.into_inner());
            let live = || me.run.load(Ordering::SeqCst) == id;
            if !live() { return; }
            let settings = Settings::load(&paths.settings());
            match run(&paths, &settings, &req, &live, &send) {
                Ok(()) if req.repair => send(Event::Repaired),
                Ok(()) => {
                    *me.game.lock().unwrap() = req.link.as_deref().and_then(links::place_id);
                    // Mark the session first: it's what keeps the helper alive once the window closes.
                    if !me.session.swap(true, Ordering::SeqCst) {
                        let me = me.clone(); let (p, s) = (paths.clone(), settings.clone());
                        std::thread::spawn(move || { look_after(&p, &s, &me.game); me.update_ahead(&p); me.session.store(false, Ordering::SeqCst); ended(); });
                    }
                    send(Event::Running { close: settings.session.close_after });
                }
                Err(Fail::Cancelled) => {}
                Err(Fail::Message(message)) => { paths.log(&message); if live() { send(Event::Failed { message }); } }
            }
        });
    }
}

impl Launcher {
    /// Quietly fetches a new version after a session. Any launch takes over from it.
    fn update_ahead(&self, paths: &Paths) {
        let s = Settings::load(&paths.settings());
        if !s.session.update_ahead { return; }
        let id = self.run.load(Ordering::SeqCst);
        let Ok(_turn) = self.busy.try_lock() else { return };
        match ready(paths, &s, links::saved_channel(), false, &|| self.run.load(Ordering::SeqCst) == id, &|_| {}) {
            Err(Fail::Message(m)) => paths.log(&format!("Update after playing: {m}")),
            _ => {}
        }
    }
}

type Live<'a> = &'a (dyn Fn() -> bool + Sync);
type Send_<'a> = &'a (dyn Fn(Event) + Sync);

/// Makes sure the newest Roblox is in place.
fn ready(paths: &Paths, settings: &Settings, channel: Option<String>, repair: bool, live: Live, send: Send_) -> Result<Installed, Fail> {
    let root = paths.root(settings);
    let client = Client::new(Servers::default());
    let (latest, used) = client.latest(channel.as_deref())?;
    if channel.is_some() { links::save_channel(used.as_deref()); }
    if !live() { return Err(Fail::Cancelled); }

    let before = Installed::load(&paths.installed());
    if let Some(i) = before.clone().filter(|i| !repair && i.guid == latest.client_version_upload && i.root == root && i.exe().exists()) {
        send(Event::Current);
        return Ok(i);
    }
    if repair && system::running(roblox::EXE) { return Err("Close Roblox before repairing it.".into()); }
    let update = !repair && before.as_ref().is_some_and(|i| i.exe().exists());
    let made = client.install(&root, &latest, live, &|s| send(match s {
        Step::Plan(p) => Event::Plan { sizes: p.iter().map(|x| x.packed).collect(), update },
        Step::Progress(i, bytes) => Event::Progress { i, bytes },
        Step::Verified(i) => Event::Verified { i },
        Step::Finishing => Event::Finishing,
    }))?;
    made.save(&paths.installed()).map_err(|e| format!("Couldn’t save the install record: {e}"))?;
    if let Some(b) = before.filter(|b| b.root != root) { let _ = roblox::remove(&b.root); }
    Ok(made)
}

/// The saved game a link belongs to. A matching private server wins, then the plain entry.
fn profile_for<'a>(all: &'a [Profile], link: &str) -> Option<&'a Profile> {
    let place = links::place_id(link)?;
    let mine = || all.iter().filter(|p| p.place_id == place);
    mine().find(|p| !p.server.is_empty() && link.contains(&p.server)).or_else(|| mine().find(|p| p.server.is_empty())).or_else(|| mine().next())
}

fn run(paths: &Paths, settings: &Settings, req: &Request, live: Live, send: Send_) -> Result<(), Fail> {
    let channel = req.link.as_deref().and_then(links::channel).or_else(links::saved_channel);
    let installed = ready(paths, settings, channel, req.repair, live, send)?;
    if req.repair { return Ok(()); }

    let over = req.link.as_deref().and_then(|l| profile_for(&settings.profiles, l)).map(|p| p.flags.clone()).unwrap_or_default();
    let mut all = flags::merge(&settings.flags, &over);
    flags::sanitise(&mut all, false);
    roblox::write_flags(&installed.folder(), &all).map_err(|e| format!("Couldn’t apply your graphics settings: {e}"))?;
    let perf = &settings.performance;
    if let Err(e) = system::tune(&installed.root.join("Versions"), Some(&installed.exe()), perf.gpu, perf.classic_fullscreen) { paths.log(&format!("Windows options: {e}")); }

    if !live() { return Err(Fail::Cancelled); }
    system::start_player(&installed.exe(), req.link.as_deref(), &perf.priority)?;
    // Give it a moment, so a player that closes straight away is reported rather than ignored.
    for _ in 0..12 {
        sleep(Duration::from_millis(250));
        if system::running(roblox::EXE) { sleep(Duration::from_millis(600)); if system::running(roblox::EXE) { return Ok(()); } }
    }
    Err("Roblox closed as soon as it opened. Try Repair in Preferences.".into())
}

fn look_after(paths: &Paths, s: &Settings, game: &Mutex<Option<String>>) {
    if s.session.power_plan { system::boost_power(&paths.power()); }
    for a in &s.session.apps {
        let name = Path::new(a).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if !system::running(&name) && !system::open_app(a) { paths.log(&format!("Couldn't open {name}")); }
    }
    let stop = Arc::new(AtomicBool::new(false));
    if s.session.discord { let p = paths.clone(); discord::share(playtime::now(), stop.clone(), move |m| p.log(m)); }
    let playing = || game.lock().unwrap().clone();
    let (mut start, mut place, mut gone, mut tick) = (playtime::now(), playing(), 0, 0u32);
    let step = if cfg!(debug_assertions) { 1 } else { 4 };
    let note = |start: u64, place: &Option<String>, less: u64|
        playtime::record(&paths.playtime(), playtime::Entry { start, secs: (playtime::now() - start).saturating_sub(less), place: place.clone() });
    // Two misses in a row, so switching games doesn't end the session.
    while gone < 2 {
        sleep(Duration::from_secs(step));
        gone = if system::running(roblox::EXE) { 0 } else { gone + 1 };
        tick += 1;
        let now = playing();
        if now != place { note(start, &place, 0); start = playtime::now(); place = now; }
        else if gone == 0 && tick % 15 == 0 { note(start, &place, 0); }
    }
    stop.store(true, Ordering::SeqCst);
    note(start, &place, step * 2);
    system::restore_power(&paths.power());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_find_their_game() {
        let p = |id: &str, server: &str| Profile { id: id.into(), name: id.into(), place_id: "42".into(), server: server.into(), ..Default::default() };
        let all = [p("vip", "CODE1"), p("plain", "")];
        let id = |l: &str| profile_for(&all, l).map(|p| p.id.as_str());
        assert_eq!(id("roblox://experiences/start?placeId=42&linkCode=CODE1"), Some("vip"));
        assert_eq!(id("roblox://experiences/start?placeId=42"), Some("plain"));
        assert_eq!(id("roblox://experiences/start?placeId=7"), None);
        assert_eq!(profile_for(&all[..1], "roblox://experiences/start?placeId=42").map(|p| p.id.as_str()), Some("vip"));
    }
}
