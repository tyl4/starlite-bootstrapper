//! Downloads Roblox from Roblox's own servers and unpacks it unmodified, the
//! same way the official bootstrapper does. Package layout and endpoints were
//! checked against Corestrap (MIT, github.com/selvoxel/corestrap).
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const EXE: &str = "RobloxPlayerBeta.exe";
const APP_SETTINGS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Settings>\r\n\t<ContentFolder>content</ContentFolder>\r\n\t<BaseUrl>http://www.roblox.com</BaseUrl>\r\n</Settings>\r\n";

/// Where each package unpacks to, inside the version folder.
const FOLDERS: [(&str, &str); 23] = [
    ("RobloxApp.zip", ""), ("Libraries.zip", ""), ("redist.zip", ""), ("WebView2.zip", ""),
    ("shaders.zip", "shaders"), ("ssl.zip", "ssl"),
    ("content-avatar.zip", "content/avatar"), ("content-configs.zip", "content/configs"),
    ("content-fonts.zip", "content/fonts"), ("content-sky.zip", "content/sky"),
    ("content-sounds.zip", "content/sounds"), ("content-textures2.zip", "content/textures"),
    ("content-models.zip", "content/models"),
    ("content-textures3.zip", "PlatformContent/pc/textures"), ("content-terrain.zip", "PlatformContent/pc/terrain"),
    ("content-platform-fonts.zip", "PlatformContent/pc/fonts"),
    ("content-platform-dictionaries.zip", "PlatformContent/pc/shared_compression_dictionaries"),
    ("extracontent-luapackages.zip", "ExtraContent/LuaPackages"), ("extracontent-translations.zip", "ExtraContent/translations"),
    ("extracontent-models.zip", "ExtraContent/models"), ("extracontent-textures.zip", "ExtraContent/textures"),
    ("extracontent-places.zip", "ExtraContent/places"),
    // Starlite itself needs WebView2, so it's always present already.
    ("WebView2RuntimeInstaller.zip", "-"),
];

#[derive(Clone, Debug)]
pub struct Servers {
    pub version: Vec<String>,
    pub files: Vec<String>,
    pub https_only: bool,
}

impl Default for Servers {
    fn default() -> Self {
        // Debug builds can be pointed at a local stand-in for testing.
        #[cfg(debug_assertions)]
        if let Ok(u) = std::env::var("STARLITE_TEST_SERVER") {
            return Servers { version: vec![u.clone()], files: vec![u], https_only: false };
        }
        let own = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        Servers {
            version: own(&["https://clientsettingscdn.roblox.com", "https://clientsettings.roblox.com"]),
            files: own(&["https://setup.rbxcdn.com", "https://setup-aws.rbxcdn.com", "https://setup-ak.rbxcdn.com",
                "https://roblox-setup.cachefly.net", "https://s3.amazonaws.com/setup.roblox.com"]),
            https_only: true,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Fail {
    Cancelled,
    Message(String),
}
impl<T: Into<String>> From<T> for Fail { fn from(s: T) -> Self { Fail::Message(s.into()) } }
type Res<T> = Result<T, Fail>;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Installed {
    pub guid: String,
    pub version: String,
    pub root: PathBuf,
}
impl Installed {
    pub fn load(path: &Path) -> Option<Installed> { serde_json::from_str(&fs::read_to_string(path).ok()?).ok() }
    pub fn save(&self, path: &Path) -> std::io::Result<()> { fs::write(path, serde_json::to_string_pretty(self)?) }
    pub fn folder(&self) -> PathBuf { self.root.join("Versions").join(&self.guid) }
    pub fn exe(&self) -> PathBuf { self.folder().join(EXE) }
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Latest {
    pub version: String,
    pub client_version_upload: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Package { pub name: String, pub md5: String, pub packed: u64, pub size: u64 }

/// Progress reports for the interface.
pub enum Step { Plan(Vec<Package>), Progress(usize, u64), Verified(usize), Finishing }

pub struct Client { http: ureq::Agent, servers: Servers }

impl Client {
    pub fn new(servers: Servers) -> Client {
        let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        let http = ureq::Agent::config_builder().tls_config(tls).https_only(servers.https_only)
            .timeout_connect(Some(Duration::from_secs(8))).timeout_recv_response(Some(Duration::from_secs(20)))
            .timeout_recv_body(Some(Duration::from_secs(900))).build().into();
        Client { http, servers }
    }

    /// Asks Roblox for the current version, and says which channel it came from.
    /// A channel the account can't use falls back to the public one.
    pub fn latest(&self, channel: Option<&str>) -> Res<(Latest, Option<String>)> {
        let mut tail = "/v2/client-version/WindowsPlayer".to_string();
        if let Some(c) = channel { tail.push_str(&format!("/channel/{c}")); }
        for base in &self.servers.version {
            match self.http.get(format!("{base}{tail}")).call() {
                Ok(r) => {
                    let text = r.into_body().read_to_string().map_err(|_| "Roblox’s version service sent an incomplete answer. Try again.")?;
                    let v: Latest = serde_json::from_str(&text).map_err(|_| "Roblox’s version service sent something Starlite doesn’t understand.")?;
                    if !valid_guid(&v.client_version_upload) { return Err("Roblox’s version service sent an unexpected version name.".into()); }
                    return Ok((v, channel.map(String::from)));
                }
                Err(ureq::Error::StatusCode(401 | 403 | 404)) if channel.is_some() => return self.latest(None),
                Err(_) => {}
            }
        }
        Err("Couldn’t reach Roblox to check for updates. Check your internet, then try again.".into())
    }

    pub fn manifest(&self, guid: &str) -> Res<Vec<Package>> {
        for base in &self.servers.files {
            if let Ok(r) = self.http.get(format!("{base}/channel/common/{guid}-rbxPkgManifest.txt")).call() {
                if let Ok(text) = r.into_body().read_to_string() { return Ok(parse_manifest(&text)?); }
            }
        }
        Err("Couldn’t get Roblox’s file list. Check your internet, then try again.".into())
    }

    /// Downloads, verifies and unpacks a version. Nothing replaces a working
    /// install until every package has passed its check.
    pub fn install(&self, root: &Path, latest: &Latest, live: &(dyn Fn() -> bool + Sync), report: &(dyn Fn(Step) + Sync)) -> Res<Installed> {
        let guid = &latest.client_version_upload;
        let mut packages = self.manifest(guid)?;
        packages.retain(|p| folder_for(&p.name) != Some("-"));
        if let Some(p) = packages.iter().find(|p| folder_for(&p.name).is_none()) {
            return Err(format!("Roblox added a package this version of Starlite doesn’t know ({}). Starlite needs an update first.", p.name).into());
        }
        if !packages.iter().any(|p| p.name == "RobloxApp.zip") { return Err("Roblox’s file list is missing the player.".into()); }

        let (versions, cache) = (root.join("Versions"), root.join("Downloads"));
        let staging = versions.join(format!(".new-{guid}"));
        let io = |what: &str, e: std::io::Error| Fail::Message(format!("Couldn’t {what}: {e}"));
        fs::create_dir_all(&cache).map_err(|e| io("create the install folder", e))?;
        clear_partials(&cache);
        if staging.exists() { fs::remove_dir_all(&staging).map_err(|e| io("clear an unfinished install", e))?; }
        fs::create_dir_all(&staging).map_err(|e| io("create the install folder", e))?;

        let need: u64 = packages.iter().map(|p| p.size + if cache.join(&p.md5).exists() { 0 } else { p.packed }).sum();
        if let Some(free) = crate::preflight::free_space(root) {
            if free < need + 100_000_000 {
                return Err(format!("Roblox needs {:.1} GB free here, and there’s {:.1} GB.", (need as f64 + 1e8) / 1e9, free as f64 / 1e9).into());
            }
        }
        report(Step::Plan(packages.clone()));

        let next = AtomicUsize::new(0);
        let failed: Mutex<Option<Fail>> = Mutex::new(None);
        let going = || live() && failed.lock().unwrap().is_none();
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(p) = packages.get(i) else { return };
                    if !going() { return; }
                    let done = self.fetch(guid, p, &cache, &going, &|n| report(Step::Progress(i, n)))
                        .and_then(|zip| unpack(&zip, &staging.join(folder_for(&p.name).unwrap_or("")), &going)
                            .map_err(|e| match e { Fail::Message(m) => Fail::Message(format!("Couldn’t unpack {}: {m}", p.name)), c => c }));
                    match done {
                        Ok(()) => report(Step::Verified(i)),
                        Err(e) => { failed.lock().unwrap().get_or_insert(e); return; }
                    }
                });
            }
        });
        let result = (|| {
            if !live() { return Err(Fail::Cancelled); }
            if let Some(e) = failed.into_inner().unwrap() { return Err(e); }
            report(Step::Finishing);
            fs::write(staging.join("AppSettings.xml"), APP_SETTINGS).map_err(|e| io("finish the install", e))?;
            if !staging.join(EXE).exists() { return Err("The download didn’t contain the Roblox player.".into()); }
            #[cfg(all(unix, debug_assertions))] { use std::os::unix::fs::PermissionsExt; let _ = fs::set_permissions(staging.join(EXE), fs::Permissions::from_mode(0o755)); }
            let target = versions.join(guid);
            if target.exists() { fs::remove_dir_all(&target).map_err(|_| "Roblox is using its files. Close Roblox, then try again.")?; }
            // Antivirus scanners can hold a new folder open for a moment.
            let mut tries = 0;
            while let Err(e) = fs::rename(&staging, &target) {
                tries += 1;
                if tries > 10 { return Err(io("finish the install", e)); }
                std::thread::sleep(Duration::from_millis(300));
            }
            Ok(Installed { guid: guid.clone(), version: latest.version.clone(), root: root.to_path_buf() })
        })();
        match &result {
            Ok(_) => tidy(root, guid, &packages),
            Err(_) => { let _ = fs::remove_dir_all(&staging); }
        }
        result
    }

    fn fetch(&self, guid: &str, p: &Package, cache: &Path, live: &dyn Fn() -> bool, progress: &dyn Fn(u64)) -> Res<PathBuf> {
        let target = cache.join(&p.md5);
        if target.exists() {
            if file_md5(&target).is_ok_and(|h| h == p.md5) { return Ok(target); }
            let _ = fs::remove_file(&target);
        }
        let mut why = String::new();
        for attempt in 0..5 {
            if !live() { return Err(Fail::Cancelled); }
            let base = &self.servers.files[attempt % self.servers.files.len()];
            match self.try_fetch(&format!("{base}/channel/common/{guid}-{}", p.name), p, &target, live, progress) {
                Ok(()) => return Ok(target),
                Err(Fail::Cancelled) => return Err(Fail::Cancelled),
                Err(Fail::Message(m)) => why = m,
            }
            progress(0);
            std::thread::sleep(Duration::from_millis(if cfg!(test) { 1 } else { 400 * attempt as u64 }));
        }
        Err(format!("Couldn’t download {}: {why}", p.name).into())
    }

    fn try_fetch(&self, url: &str, p: &Package, target: &Path, live: &dyn Fn() -> bool, progress: &dyn Fn(u64)) -> Res<()> {
        let part = target.with_extension(format!("part{}", std::process::id()));
        let go = || -> Res<()> {
            let mut body = self.http.get(url).call().map_err(|e| e.to_string())?.into_body().into_reader();
            let mut file = File::create(&part).map_err(|e| e.to_string())?;
            let (mut hash, mut got, mut buf, mut last) = (Md5::new(), 0u64, vec![0u8; 64 * 1024], Instant::now());
            loop {
                if !live() { return Err(Fail::Cancelled); }
                let n = body.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 { break; }
                got += n as u64;
                if got > p.packed { return Err("the file was larger than expected".into()); }
                hash.update(&buf[..n]);
                file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                if last.elapsed() > Duration::from_millis(60) { progress(got); last = Instant::now(); }
            }
            file.flush().map_err(|e| e.to_string())?;
            if hex(&hash.finalize()) != p.md5 { return Err("the file didn’t match Roblox’s checksum".into()); }
            Ok(())
        };
        let r = go().and_then(|_| fs::rename(&part, target).map_err(|e| Fail::Message(e.to_string())));
        if r.is_err() { let _ = fs::remove_file(&part); }
        r
    }
}

pub fn valid_guid(g: &str) -> bool {
    g.strip_prefix("version-").is_some_and(|h| (8..=64).contains(&h.len()) && h.chars().all(|c| c.is_ascii_alphanumeric()))
}
fn folder_for(package: &str) -> Option<&'static str> { FOLDERS.iter().find(|f| f.0.eq_ignore_ascii_case(package)).map(|f| f.1) }
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn file_md5(p: &Path) -> std::io::Result<String> {
    let (mut f, mut h, mut buf) = (File::open(p)?, Md5::new(), vec![0u8; 64 * 1024]);
    loop { let n = f.read(&mut buf)?; if n == 0 { return Ok(hex(&h.finalize())); } h.update(&buf[..n]); }
}

fn parse_manifest(text: &str) -> Result<Vec<Package>, String> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    if lines.first() != Some(&"v0") { return Err("Roblox changed its file list format. Starlite needs an update first.".into()); }
    let mut out = vec![];
    for c in lines[1..].chunks_exact(4) {
        if !c[0].to_ascii_lowercase().ends_with(".zip") { continue; }
        let bad = || format!("Roblox’s file list has a problem at {}.", c[0]);
        if c[1].len() != 32 || !c[1].chars().all(|x| x.is_ascii_hexdigit()) { return Err(bad()); }
        out.push(Package { name: c[0].into(), md5: c[1].to_ascii_lowercase(),
            packed: c[2].parse().map_err(|_| bad())?, size: c[3].parse().map_err(|_| bad())? });
    }
    Ok(out)
}

/// Turns a name inside a zip into a safe relative path. Roblox's zips use backslashes.
fn inner_path(name: &str) -> Option<PathBuf> {
    let name = name.replace('\\', "/");
    let mut out = PathBuf::new();
    for part in name.split('/').filter(|p| !p.is_empty() && *p != ".") {
        if part == ".." || part.contains(':') { return None; }
        out.push(part);
    }
    Some(out)
}

fn unpack(zip: &Path, into: &Path, live: &dyn Fn() -> bool) -> Res<()> {
    let mut z = zip::ZipArchive::new(File::open(zip).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    fs::create_dir_all(into).map_err(|e| e.to_string())?;
    for i in 0..z.len() {
        if !live() { return Err(Fail::Cancelled); }
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().to_string();
        let path = into.join(inner_path(&name).ok_or("it contains an unsafe path")?);
        if name.ends_with(['/', '\\']) { fs::create_dir_all(&path).map_err(|e| e.to_string())?; continue; }
        if let Some(d) = path.parent() { fs::create_dir_all(d).map_err(|e| e.to_string())?; }
        std::io::copy(&mut f, &mut File::create(&path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn clear_partials(cache: &Path) {
    for f in fs::read_dir(cache).into_iter().flatten().flatten() {
        if f.file_name().to_string_lossy().contains(".part") { let _ = fs::remove_file(f.path()); }
    }
}

/// Removes older versions and packages no longer used. Unchanged packages stay, so updates are small.
fn tidy(root: &Path, keep: &str, packages: &[Package]) {
    for f in fs::read_dir(root.join("Versions")).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().to_string();
        if name != keep && (valid_guid(&name) || name.starts_with(".new-version-")) { let _ = fs::remove_dir_all(f.path()); }
    }
    let used: HashSet<&str> = packages.iter().map(|p| p.md5.as_str()).collect();
    for f in fs::read_dir(root.join("Downloads")).into_iter().flatten().flatten() {
        if !used.contains(f.file_name().to_string_lossy().as_ref()) { let _ = fs::remove_file(f.path()); }
    }
}

pub fn cache_size(root: &Path) -> u64 {
    fs::read_dir(root.join("Downloads")).into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum()
}
pub fn clear_cache(root: &Path) -> Result<(), String> {
    let p = root.join("Downloads");
    if p.exists() { fs::remove_dir_all(p).map_err(|e| format!("Couldn’t clear the cache: {e}"))?; }
    Ok(())
}

/// Deletes only the folders Starlite made inside `root`.
pub fn remove(root: &Path) -> Result<(), String> {
    for d in ["Versions", "Downloads"] {
        let p = root.join(d);
        if p.exists() { fs::remove_dir_all(&p).map_err(|_| "Some Roblox files are in use. Close Roblox, then try again.".to_string())?; }
    }
    let _ = fs::remove_dir(root);
    Ok(())
}

/// Writes the allowed flags for this launch, or clears the file when there are none.
pub fn write_flags(folder: &Path, flags: &crate::flags::Flags) -> std::io::Result<()> {
    let file = folder.join("ClientSettings").join("ClientAppSettings.json");
    if flags.is_empty() { return if file.exists() { fs::remove_file(file) } else { Ok(()) }; }
    fs::create_dir_all(file.parent().unwrap())?;
    fs::write(file, serde_json::to_string_pretty(flags)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::net::TcpListener;
    use std::sync::{atomic::AtomicBool, Arc};

    fn zipped(files: &[(&str, &str)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        for (n, c) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(c.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }
    type Site = Arc<Mutex<HashMap<String, Vec<u8>>>>;
    /// A tiny stand-in for Roblox's servers. Returns its address and a log of requests.
    fn serve(site: Site) -> (String, Arc<Mutex<Vec<String>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = format!("http://{}", l.local_addr().unwrap());
        let log = Arc::new(Mutex::new(vec![]));
        let seen = log.clone();
        std::thread::spawn(move || for c in l.incoming().flatten() {
            let (site, seen) = (site.clone(), seen.clone());
            std::thread::spawn(move || {
                let mut c = c; let mut buf = [0u8; 4096]; let n = c.read(&mut buf).unwrap_or(0);
                let path = String::from_utf8_lossy(&buf[..n]).split(' ').nth(1).unwrap_or("").to_string();
                seen.lock().unwrap().push(path.clone());
                let body = site.lock().unwrap().get(&path).cloned();
                let head = |s: &str, n: usize| format!("HTTP/1.1 {s}\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n");
                match body { Some(b) => { let _ = c.write_all(head("200 OK", b.len()).as_bytes()); let _ = c.write_all(&b); }
                    None => { let _ = c.write_all(head("404 Not Found", 0).as_bytes()); } }
            });
        });
        (addr, log)
    }
    fn publish(site: &Site, guid: &str, packs: &[(&str, Vec<u8>)]) -> Latest {
        let mut s = site.lock().unwrap();
        let mut man = "v0\r\n".to_string();
        for (n, b) in packs {
            man += &format!("{n}\r\n{}\r\n{}\r\n{}\r\n", hex(&Md5::digest(b)), b.len(), b.len() * 2);
            s.insert(format!("/channel/common/{guid}-{n}"), b.clone());
        }
        s.insert(format!("/channel/common/{guid}-rbxPkgManifest.txt"), man.into_bytes());
        s.insert("/v2/client-version/WindowsPlayer".into(), format!(r#"{{"version":"0.700.1","clientVersionUpload":"{guid}","bootstrapperVersion":"1"}}"#).into_bytes());
        Latest { version: "0.700.1".into(), client_version_upload: guid.into() }
    }
    fn root(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("starlite-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p); p
    }
    fn client(u: &str) -> Client { Client::new(Servers { version: vec![u.into()], files: vec![u.into()], https_only: false }) }
    fn app() -> Vec<u8> { zipped(&[(EXE, "player")]) }

    #[test]
    fn installs_updates_reuses_and_tidies() {
        let site = Site::default(); let (u, log) = serve(site.clone()); let c = client(&u); let r = root("install");
        let sky = zipped(&[("sub\\a.tex", "sky")]);
        publish(&site, "version-aaaaaaaa1", &[("RobloxApp.zip", app()), ("content-sky.zip", sky.clone()), ("WebView2RuntimeInstaller.zip", vec![1, 2, 3])]);
        let l = c.latest(None).unwrap().0;
        let verified = AtomicUsize::new(0);
        let a = c.install(&r, &l, &|| true, &|s| if let Step::Verified(_) = s { verified.fetch_add(1, Ordering::SeqCst); }).unwrap();
        assert_eq!(verified.load(Ordering::SeqCst), 2);
        assert!(a.exe().exists());
        assert_eq!(fs::read_to_string(a.folder().join("content/sky/sub/a.tex")).unwrap(), "sky");
        assert!(a.folder().join("AppSettings.xml").exists());
        assert!(!log.lock().unwrap().iter().any(|p| p.contains("RuntimeInstaller")));

        log.lock().unwrap().clear();
        let l = publish(&site, "version-bbbbbbbb2", &[("RobloxApp.zip", zipped(&[(EXE, "newer")])), ("content-sky.zip", sky)]);
        let b = c.install(&r, &l, &|| true, &|_| {}).unwrap();
        assert!(!a.folder().exists() && b.exe().exists());
        assert!(!log.lock().unwrap().iter().any(|p| p.contains("content-sky")), "unchanged package was downloaded again");
        assert_eq!(fs::read_dir(r.join("Downloads")).unwrap().count(), 2);
        // Repairing the same version replaces damaged files.
        fs::write(b.exe(), "damaged").unwrap();
        c.install(&r, &l, &|| true, &|_| {}).unwrap();
        assert_eq!(fs::read_to_string(b.exe()).unwrap(), "newer");
        remove(&r).unwrap(); assert!(!r.exists());
    }

    #[test]
    fn a_tampered_download_never_replaces_a_working_install() {
        let site = Site::default(); let (u, _) = serve(site.clone()); let c = client(&u); let r = root("tamper");
        let l = publish(&site, "version-aaaaaaaa1", &[("RobloxApp.zip", app())]);
        let a = c.install(&r, &l, &|| true, &|_| {}).unwrap();
        let l = publish(&site, "version-cccccccc3", &[("RobloxApp.zip", zipped(&[(EXE, "good")]))]);
        let mut evil = zipped(&[(EXE, "evil")]); evil.truncate(evil.len());
        site.lock().unwrap().insert("/channel/common/version-cccccccc3-RobloxApp.zip".into(), evil);
        let Err(Fail::Message(m)) = c.install(&r, &l, &|| true, &|_| {}) else { panic!() };
        assert!(m.contains("checksum"), "{m}");
        assert!(a.exe().exists() && !r.join("Versions/version-cccccccc3").exists() && !r.join("Versions/.new-version-cccccccc3").exists());
        let _ = fs::remove_dir_all(r);
    }

    #[test]
    fn cancelling_leaves_nothing_half_installed() {
        let site = Site::default(); let (u, _) = serve(site.clone()); let c = client(&u); let r = root("cancel");
        let l = publish(&site, "version-aaaaaaaa1", &[("RobloxApp.zip", app()), ("ssl.zip", zipped(&[("c.pem", "x")]))]);
        let live = AtomicBool::new(true);
        let got = c.install(&r, &l, &|| live.load(Ordering::SeqCst), &|s| if let Step::Plan(_) = s { live.store(false, Ordering::SeqCst) });
        assert_eq!(got, Err(Fail::Cancelled));
        assert_eq!(fs::read_dir(r.join("Versions")).unwrap().count(), 0);
        let _ = fs::remove_dir_all(r);
    }

    #[test]
    fn unknown_packages_and_channels() {
        let site = Site::default(); let (u, log) = serve(site.clone()); let c = client(&u); let r = root("unknown");
        let l = publish(&site, "version-aaaaaaaa1", &[("RobloxApp.zip", app()), ("content-new.zip", app())]);
        assert!(matches!(c.install(&r, &l, &|| true, &|_| {}), Err(Fail::Message(m)) if m.contains("content-new.zip")));
        let (l, used) = c.latest(Some("zsecret")).unwrap();
        assert_eq!((l.client_version_upload.as_str(), used), ("version-aaaaaaaa1", None));
        assert!(log.lock().unwrap().iter().any(|p| p.ends_with("/channel/zsecret")));
        let _ = fs::remove_dir_all(r);
    }

    #[test]
    fn unsafe_names_are_refused() {
        assert!(inner_path("..\\..\\evil.dll").is_none() && inner_path("C:\\evil").is_none());
        assert_eq!(inner_path("\\a\\b.txt"), Some(PathBuf::from("a/b.txt")));
        assert!(!valid_guid("version-../../x") && !valid_guid("hello") && valid_guid("version-824aa25849794d67"));
        assert!(parse_manifest("v1\n").is_err());
    }

    #[test]
    fn flags_are_written_and_cleared() {
        let r = root("flags"); fs::create_dir_all(&r).unwrap();
        let mut f = crate::flags::Flags::new(); f.insert("FFlagDebugSkyGray".into(), "True".into());
        write_flags(&r, &f).unwrap();
        assert!(fs::read_to_string(r.join("ClientSettings/ClientAppSettings.json")).unwrap().contains("SkyGray"));
        write_flags(&r, &Default::default()).unwrap();
        assert!(!r.join("ClientSettings/ClientAppSettings.json").exists());
        let _ = fs::remove_dir_all(r);
    }
}
