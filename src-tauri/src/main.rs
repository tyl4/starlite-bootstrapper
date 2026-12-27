#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod discord;
mod flags;
mod launch;
mod links;
mod playtime;
mod preflight;
mod roblox;
mod settings;
mod system;

use launch::{Event, Launcher, Paths, Request};
use serde::Serialize;
use settings::Settings;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::window::{ProgressBarState, ProgressBarStatus};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::DialogExt;

type Res<T> = Result<T, String>;

#[tauri::command]
fn load_settings(paths: State<Paths>) -> Settings { Settings::load(&paths.settings()) }

#[tauri::command]
fn save_settings(paths: State<Paths>, mut settings: Settings) -> Res<()> {
    settings.sanitise();
    settings.save(&paths.settings())
}

#[tauri::command]
fn check_flags(text: String) -> Res<flags::Checked> { flags::check(&text) }

/// Exactly what will be written to ClientAppSettings.json for a given game.
#[tauri::command]
fn flag_file(settings: Settings, profile: Option<String>) -> Res<String> {
    let over = settings.profiles.iter().find(|p| Some(&p.id) == profile.as_ref()).map(|p| p.flags.clone()).unwrap_or_default();
    let mut all = flags::merge(&settings.flags, &over);
    flags::sanitise(&mut all, false);
    serde_json::to_string_pretty(&all).map_err(|e| e.to_string())
}

#[tauri::command]
fn export_code(settings: Settings) -> Res<String> { settings.to_code() }

#[tauri::command]
fn import_code(paths: State<Paths>, code: String) -> Res<Settings> { Settings::from_code(&code, &Settings::load(&paths.settings())) }

#[tauri::command]
async fn run_preflight(paths: State<'_, Paths>) -> Res<Vec<preflight::Check>> {
    let root = paths.root(&Settings::load(&paths.settings()));
    tauri::async_runtime::spawn_blocking(move || preflight::run(&root)).await.map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct Status { version: Option<String>, links: bool, links_available: bool, root: String, cache: u64, playing: bool, playtime: playtime::Totals }

#[tauri::command]
fn status(paths: State<Paths>, launcher: State<Launcher>) -> Status {
    let s = Settings::load(&paths.settings());
    let root = paths.root(&s);
    Status {
        version: roblox::Installed::load(&paths.installed()).filter(|i| i.root == root && i.exe().exists()).map(|i| i.version),
        links: links::active(&home_exe(&paths)), links_available: cfg!(windows),
        cache: roblox::cache_size(&root), playing: launcher.session.load(Ordering::SeqCst),
        root: root.display().to_string(), playtime: playtime::totals(&paths.playtime(), playtime::now()),
    }
}

/// Opening links needs a copy that stays put, even if the downloaded folder is moved or deleted.
fn home_exe(paths: &Paths) -> PathBuf { paths.local.join("Starlite").join("App").join("Starlite.exe") }

fn copy_home(paths: &Paths) -> std::io::Result<()> {
    let (me, home) = (std::env::current_exe()?, home_exe(paths));
    if same(&me, &home) { return Ok(()); }
    let dir = home.parent().unwrap();
    std::fs::create_dir_all(dir)?;
    std::fs::copy(&me, &home)?;
    let dll = me.with_file_name("WebView2Loader.dll");
    if dll.exists() { std::fs::copy(dll, dir.join("WebView2Loader.dll"))?; }
    Ok(())
}
/// The backup file exists only while you have website launches turned on, so it
/// says what you chose even if Roblox has since claimed the links back.
fn keep_links(paths: &Paths) {
    // Shortcuts point at the home copy too, so keep it current either way.
    if !paths.links().exists() { if home_exe(paths).exists() { let _ = copy_home(paths); } return; }
    let r = copy_home(paths).map_err(|e| e.to_string()).and_then(|_| if links::active(&home_exe(paths)) { Ok(()) } else { links::enable(&home_exe(paths), &paths.links()) });
    if let Err(e) = r { paths.log(&e); }
}
fn same(a: &Path, b: &Path) -> bool { matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b) }

#[tauri::command]
fn set_links(paths: State<Paths>, on: bool) -> Res<()> {
    if on {
        if cfg!(windows) { copy_home(&paths).map_err(|e| format!("Couldn’t set up Starlite’s own folder: {e}"))?; }
        links::enable(&home_exe(&paths), &paths.links())
    } else { links::restore(&paths.links()) }
}

#[tauri::command]
async fn remove_roblox(paths: State<'_, Paths>) -> Res<()> {
    if system::running(roblox::EXE) { return Err("Close Roblox before removing it.".into()); }
    if paths.links().exists() { links::restore(&paths.links())?; }
    if let Some(i) = roblox::Installed::load(&paths.installed()) { roblox::remove(&i.root)?; }
    roblox::remove(&paths.root(&Settings::load(&paths.settings())))?;
    let _ = system::tune(&paths.root(&Settings::load(&paths.settings())).join("Versions"), None, false, false);
    let _ = std::fs::remove_file(paths.installed());
    Ok(())
}

#[tauri::command]
fn clear_cache(paths: State<Paths>, launcher: State<Launcher>) -> Res<()> {
    let _turn = launcher.busy.try_lock().map_err(|_| "Roblox is updating. Try again when it’s done.")?;
    roblox::clear_cache(&paths.root(&Settings::load(&paths.settings())))
}

#[tauri::command]
fn history(paths: State<Paths>) -> Vec<playtime::Entry> { playtime::load(&paths.playtime()) }

#[tauri::command]
fn clear_history(paths: State<Paths>, launcher: State<Launcher>) -> Res<()> {
    if launcher.session.load(Ordering::SeqCst) { return Err("Close Roblox first. It’s being counted right now.".into()); }
    match std::fs::remove_file(paths.playtime()) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Couldn’t clear your history: {e}")), _ => Ok(()) }
}

/// A desktop shortcut for one game, or a Start menu entry for Starlite itself.
#[tauri::command]
fn make_shortcut(app: AppHandle, paths: State<Paths>, profile: Option<String>) -> Res<()> {
    if cfg!(windows) { copy_home(&paths).map_err(|e| format!("Couldn’t set up Starlite’s own folder: {e}"))?; }
    let (file, args) = match profile {
        Some(id) => {
            let s = Settings::load(&paths.settings());
            let p = s.profiles.iter().find(|p| p.id == id).ok_or("That game isn’t saved any more.")?;
            let link = links::to_game(&p.place_id, &p.server).ok_or("That game doesn’t have a valid place ID.")?;
            (app.path().desktop_dir().map_err(|e| e.to_string())?.join(system::file_name(&p.name) + ".lnk"), link)
        }
        None => (app.path().data_dir().map_err(|e| e.to_string())?.join("Microsoft/Windows/Start Menu/Programs/Starlite.lnk"), String::new()),
    };
    system::shortcut(&file, &home_exe(&paths), &args)
}

#[tauri::command]
fn start_launch(app: AppHandle, launcher: State<Launcher>, paths: State<Paths>, place: Option<String>, server: Option<String>, repair: bool, retry: bool) -> Res<()> {
    let link = if retry { launcher.last.lock().unwrap().clone() } else { match place {
        Some(p) => Some(links::to_game(&p, server.as_deref().unwrap_or("")).ok_or("That game doesn’t have a valid place ID.")?),
        None => launcher.waiting.lock().unwrap().take(),
    } };
    *launcher.last.lock().unwrap() = link.clone();
    let (sizes, done) = (std::sync::Mutex::new((vec![], vec![])), app.clone());
    launcher.start(paths.inner().clone(), Request { link, repair }, move |e| {
        let mut s = sizes.lock().unwrap();
        let bar = match &e {
            Event::Plan { sizes, .. } => { *s = (sizes.clone(), vec![0; sizes.len()]); Some(0) }
            Event::Progress { i, bytes } => { s.1[*i] = *bytes; None }
            Event::Verified { i } => { s.1[*i] = s.0[*i]; None }
            Event::Failed { .. } | Event::Running { .. } | Event::Repaired => Some(100),
            _ => None,
        };
        let part = if s.0.is_empty() { 0 } else { 100 * s.1.iter().sum::<u64>() / s.0.iter().sum::<u64>().max(1) };
        if let Some(w) = app.get_webview_window("main") {
            let status = if bar == Some(100) { ProgressBarStatus::None } else { ProgressBarStatus::Normal };
            let _ = w.set_progress_bar(ProgressBarState { status: Some(status), progress: Some(part.min(100)) });
        }
        let _ = app.emit("launch", e);
    }, move || {
        keep_links(&done.state::<Paths>());
        let _ = done.emit("session-ended", ());
        if done.webview_windows().is_empty() { done.exit(0); }
    });
    Ok(())
}

#[tauri::command]
fn cancel_launch(app: AppHandle, launcher: State<Launcher>) {
    launcher.cancel();
    if let Some(w) = app.get_webview_window("main") { let _ = w.set_progress_bar(ProgressBarState { status: Some(ProgressBarStatus::None), progress: None }); }
}

/// True when a website link opened Starlite, so the interface goes straight to launching.
#[tauri::command]
fn has_link(launcher: State<Launcher>) -> bool { launcher.waiting.lock().unwrap().is_some() }

#[tauri::command]
async fn pick_app(app: AppHandle) -> Option<String> {
    let d = app.dialog().file();
    #[cfg(windows)]
    let d = d.add_filter("Programs", &["exe", "lnk"]);
    d.blocking_pick_file().map(|f| f.to_string())
}

#[tauri::command]
async fn pick_folder(app: AppHandle) -> Option<String> { app.dialog().file().blocking_pick_folder().map(|f| f.to_string()) }

#[tauri::command]
fn show_window(window: WebviewWindow) { let _ = window.show(); let _ = window.set_focus(); }
#[tauri::command]
fn minimise(window: WebviewWindow) { let _ = window.minimize(); }
#[tauri::command]
fn quit(app: AppHandle) { leave(&app); }

/// During a session only the window goes, which frees nearly all of its memory.
/// The small helper left behind restores the power plan and counts playtime.
fn leave(app: &AppHandle) {
    let l = app.state::<Launcher>();
    if l.session.load(Ordering::SeqCst) {
        if let Some(w) = app.get_webview_window("main") { let _ = w.destroy(); }
    } else { app.exit(0); }
}

/// Windows can lock up if a window is made inside an event handler, so this uses its own thread.
fn open_window(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(w) = app.get_webview_window("main") { let _ = w.unminimize(); let _ = w.show(); let _ = w.set_focus(); let _ = w.emit("link", ()); return; }
        let config = app.config().app.windows[0].clone();
        if let Err(e) = tauri::WebviewWindowBuilder::from_config(&app, &config).and_then(|b| b.build()) {
            app.state::<Paths>().log(&format!("Window failed: {e}"));
        }
    });
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if let Some(l) = links::from_args(&args) { *app.state::<Launcher>().waiting.lock().unwrap() = Some(l); }
            open_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(Launcher::default())
        .setup(|app| {
            let paths = Paths { config: app.path().app_config_dir()?, local: app.path().local_data_dir()? };
            std::fs::create_dir_all(&paths.config)?;
            // A power plan left behind by a crash or power cut goes back first.
            if !system::running(roblox::EXE) { system::restore_power(&paths.power()); }
            keep_links(&paths);
            *app.state::<Launcher>().waiting.lock().unwrap() = links::from_args(&std::env::args().collect::<Vec<_>>());
            app.manage(paths);
            open_window(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Let the interface play its closing animation, but never depend on it to quit.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.emit("closing", ());
                let app = window.app_handle().clone();
                std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(1800)); leave(&app); });
            }
        })
        .invoke_handler(tauri::generate_handler![
            load_settings, save_settings, check_flags, flag_file, export_code, import_code, run_preflight, status,
            set_links, remove_roblox, clear_cache, history, clear_history, make_shortcut, start_launch, cancel_launch, has_link, pick_app, pick_folder, show_window, minimise, quit
        ])
        .build(tauri::generate_context!())
        .expect("Starlite couldn't start")
        .run(|app, event| {
            // No code means the last window closed, rather than a request to exit.
            if let RunEvent::ExitRequested { api, code: None, .. } = event {
                if app.state::<Launcher>().session.load(Ordering::SeqCst) { api.prevent_exit(); }
            }
        });
}
