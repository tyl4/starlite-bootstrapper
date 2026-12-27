use serde::Serialize;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Serialize)]
pub struct Check {
    label: &'static str,
    value: String,
    note: String,
    state: &'static str,
}

const GB: f64 = 1024.0 * 1024.0 * 1024.0;

pub fn run(folder: &Path) -> Vec<Check> {
    let mut out = vec![connection()];
    out.extend(storage(folder));
    out.push(memory());
    out.extend(graphics());
    out
}

fn connection() -> Check {
    let best = ("www.roblox.com", 443).to_socket_addrs().ok().and_then(|a| {
        let addrs: Vec<_> = a.take(2).collect();
        addrs.iter().chain(addrs.iter()).filter_map(|addr| {
            let t = Instant::now();
            TcpStream::connect_timeout(addr, Duration::from_millis(1500)).ok().map(|_| t.elapsed())
        }).min()
    });
    match best {
        Some(d) => {
            let ms = d.as_millis().max(1);
            let slow = ms > 150;
            Check { label: "Connection", value: format!("{ms} ms"), state: if slow { "warn" } else { "ok" },
                note: if slow { "Slow response from roblox.com".into() } else { "To roblox.com, not a game server".into() } }
        }
        None => Check { label: "Connection", value: "No response".into(), state: "fail",
            note: "Couldn't reach roblox.com. Check your internet.".into() },
    }
}

/// Free bytes on the drive that holds `folder`.
pub fn free_space(folder: &Path) -> Option<u64> { disk(folder).map(|d| d.0) }

fn disk(folder: &Path) -> Option<(u64, String)> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks.iter().filter(|d| folder.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| (d.available_space(), d.mount_point().display().to_string()))
}

fn storage(folder: &Path) -> Option<Check> {
    let (bytes, place) = disk(folder)?;
    let free = bytes as f64 / GB;
    let low = free < 5.0;
    Some(Check { label: "Free space", value: format!("{free:.0} GB"), state: if low { "warn" } else { "ok" },
        note: if low { "Updates may fail below 5 GB".into() } else { format!("On {place}") } })
}

fn memory() -> Check {
    let mut s = sysinfo::System::new();
    s.refresh_memory();
    let free = s.available_memory() as f64 / GB;
    let low = free < 2.0;
    Check { label: "Free memory", value: format!("{free:.1} GB"), state: if low { "warn" } else { "ok" },
        note: if low { "Close a few apps before playing".into() } else { format!("Of {:.0} GB", s.total_memory() as f64 / GB) } }
}

#[cfg(windows)]
fn graphics() -> Option<Check> {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let class = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}").ok()?;
    let (_, name, date) = (0..10).filter_map(|i| {
        let k = class.open_subkey(format!("{i:04}")).ok()?;
        let name: String = k.get_value("DriverDesc").ok()?;
        let date: String = k.get_value("DriverDate").unwrap_or_default();
        let vram: u64 = k.get_value("HardwareInformation.qwMemorySize").unwrap_or(0);
        Some((vram, name, date))
    }).max_by_key(|g| g.0)?;
    let age = driver_age_months(&date);
    let old = age.is_some_and(|m| m > 12);
    Some(Check { label: "Graphics", value: name, state: if old { "warn" } else { "ok" },
        note: match age {
            Some(m) if old => format!("Driver is about {m} months old"),
            Some(_) => "Driver is less than a year old".into(),
            None => String::new(),
        } })
}
#[cfg(not(windows))]
fn graphics() -> Option<Check> { None }

/// Windows stores driver dates as month-day-year.
#[allow(dead_code)]
fn driver_age_months(date: &str) -> Option<i64> {
    let p: Vec<i64> = date.split('-').filter_map(|x| x.parse().ok()).collect();
    if p.len() != 3 { return None; }
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64 / 86400;
    let months_now = (days as f64 / 30.436_875) as i64;
    Some((months_now - ((p[2] - 1970) * 12 + p[0] - 1)).max(0))
}

#[cfg(test)]
mod tests {
    #[test]
    fn driver_dates() {
        assert!(super::driver_age_months("1-1-2020").unwrap() > 60);
        assert_eq!(super::driver_age_months("soon"), None);
    }
    #[test]
    fn runs_offline() { assert!(super::run(std::path::Path::new("/")).len() >= 2); }
}
