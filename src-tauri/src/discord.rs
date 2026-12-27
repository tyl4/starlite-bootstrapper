//! Discord status over its local connection. Sends only that Roblox is open and
//! since when, never which game or account.
use serde_json::{json, Value};
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const APP_ID: &str = "1586692483222601801";

trait Pipe: Read + Write {}
impl<T: Read + Write> Pipe for T {}

fn connect() -> Option<Box<dyn Pipe>> {
    (0..10).find_map(|i| {
        #[cfg(windows)]
        return std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")).ok().map(|f| Box::new(f) as Box<dyn Pipe>);
        #[cfg(unix)]
        {
            let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
            ["", "app/com.discordapp.Discord/"].iter()
                .find_map(|sub| std::os::unix::net::UnixStream::connect(format!("{dir}/{sub}discord-ipc-{i}")).ok())
                .map(|s| Box::new(s) as Box<dyn Pipe>)
        }
    })
}

fn send(p: &mut dyn Pipe, op: u32, body: &Value) -> Result<()> {
    let text = body.to_string();
    let mut out = op.to_le_bytes().to_vec();
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(text.as_bytes());
    p.write_all(&out)?;
    p.flush()
}

/// Reads one reply, answering pings along the way.
fn reply(p: &mut dyn Pipe) -> Result<Value> {
    loop {
        let mut head = [0u8; 8];
        p.read_exact(&mut head)?;
        let word = |i: usize| u32::from_le_bytes(head[i..i + 4].try_into().unwrap());
        if word(4) > 256 * 1024 { return Err(Error::new(ErrorKind::InvalidData, "reply too long")); }
        let mut body = vec![0u8; word(4) as usize];
        p.read_exact(&mut body)?;
        let v: Value = serde_json::from_slice(&body)?;
        match word(0) {
            3 => send(p, 4, &v)?,
            1 if v["evt"] != "ERROR" => return Ok(v),
            _ => return Err(Error::new(ErrorKind::Other, v.to_string())),
        }
    }
}

fn hello(p: &mut dyn Pipe) -> Result<()> {
    send(p, 0, &json!({ "v": 1, "client_id": APP_ID }))?;
    reply(p).map(|_| ())
}

fn show(p: &mut dyn Pipe, start: u64) -> Result<()> {
    send(p, 1, &json!({ "cmd": "SET_ACTIVITY", "nonce": start.to_string(), "args": { "pid": std::process::id(),
        "activity": { "details": "Playing Roblox", "timestamps": { "start": start * 1000 } } } }))?;
    reply(p).map(|_| ())
}

/// Shows the status until `stop` is set. Discord clears it when the connection
/// closes. Keeps trying quietly, so Discord can be opened or restarted mid-game.
pub fn share(start: u64, stop: Arc<AtomicBool>, log: impl Fn(&str) + Send + 'static) {
    std::thread::spawn(move || {
        let (mut pipe, mut next, mut noted) = (None::<Box<dyn Pipe>>, Instant::now(), false);
        while !stop.load(Ordering::SeqCst) {
            if Instant::now() >= next {
                next = Instant::now() + Duration::from_secs(20);
                let fresh = pipe.is_none();
                if fresh { pipe = connect(); }
                if let Some(p) = pipe.as_mut() {
                    let r = if fresh { hello(p.as_mut()) } else { Ok(()) }.and_then(|_| show(p.as_mut(), start));
                    if let Err(e) = r {
                        pipe = None;
                        if !noted { log(&format!("Discord status: {e}")); noted = true; }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    fn frame(s: &mut impl Read) -> Option<(u32, Value)> {
        let mut h = [0u8; 8]; s.read_exact(&mut h).ok()?;
        let mut b = vec![0u8; u32::from_le_bytes(h[4..].try_into().unwrap()) as usize]; s.read_exact(&mut b).ok()?;
        Some((u32::from_le_bytes(h[..4].try_into().unwrap()), serde_json::from_slice(&b).unwrap()))
    }

    #[test]
    fn shares_status_then_clears_it() {
        let dir = std::env::temp_dir().join(format!("starlite-discord-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("XDG_RUNTIME_DIR", &dir);
        let l = UnixListener::bind(dir.join("discord-ipc-3")).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        share(1234, stop.clone(), |_| {});
        let (mut s, _) = l.accept().unwrap();
        let (op, v) = frame(&mut s).unwrap();
        assert_eq!((op, &v["client_id"]), (0, &json!(APP_ID)));
        send(&mut s, 3, &json!({ "ping": 1 })).unwrap();
        assert_eq!(frame(&mut s).unwrap().0, 4);
        send(&mut s, 1, &json!({ "cmd": "DISPATCH", "evt": "READY" })).unwrap();
        let (_, v) = frame(&mut s).unwrap();
        assert_eq!(v["args"]["activity"], json!({ "details": "Playing Roblox", "timestamps": { "start": 1234000 } }));
        send(&mut s, 1, &json!({ "cmd": "SET_ACTIVITY", "evt": null })).unwrap();
        stop.store(true, Ordering::SeqCst);
        assert!(frame(&mut s).is_none(), "the connection should close");
        let _ = std::fs::remove_dir_all(dir);
    }
}
