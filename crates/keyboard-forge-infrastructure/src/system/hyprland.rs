//! Foreground app and open apps on Hyprland, through its two sockets
//! (`.socket.sock` for requests, `.socket2.sock` for events).

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use keyboard_forge_application::ports::{ActiveWindowProvider, WindowSource};

const IO_TIMEOUT: Duration = Duration::from_millis(500);
const RECONNECT_PAUSE: Duration = Duration::from_secs(2);
const STEP: Duration = Duration::from_millis(50);

type Cache = Arc<Mutex<Option<String>>>;

/// Foreground app (kept up to date from Hyprland events) and open apps.
pub struct HyprlandActiveWindows {
    dir: PathBuf,
    cache: Cache,
    stop: Arc<AtomicBool>,
}

impl HyprlandActiveWindows {
    /// `dir` is the folder holding `.socket.sock` and `.socket2.sock`.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        let cache: Cache = Arc::new(Mutex::new(query_active(&dir).flatten()));
        let stop = Arc::new(AtomicBool::new(false));
        {
            let (dir, cache, stop) = (dir.clone(), cache.clone(), stop.clone());
            thread::spawn(move || event_loop(&dir, &cache, &stop));
        }
        Self { dir, cache, stop }
    }

    /// Uses `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE`; `None` if unset.
    pub fn from_env() -> Option<Self> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty())?;
        let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").filter(|v| !v.is_empty())?;
        Some(Self::new(PathBuf::from(runtime).join("hypr").join(signature)))
    }
}

impl Drop for HyprlandActiveWindows {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl ActiveWindowProvider for HyprlandActiveWindows {
    fn source(&self) -> WindowSource {
        WindowSource::Hyprland
    }
    fn foreground_app(&self) -> Option<String> {
        self.cache.lock().ok()?.clone()
    }

    fn running_apps(&self) -> Vec<String> {
        let Some(text) = request(&self.dir, "j/clients") else { return Vec::new() };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else { return Vec::new() };
        let mut apps: Vec<String> = Vec::new();
        for client in json.as_array().into_iter().flatten() {
            if let Some(class) = client.get("class").and_then(|c| c.as_str()).filter(|c| !c.is_empty()) {
                if !apps.iter().any(|a| a == class) {
                    apps.push(class.to_string());
                }
            }
        }
        apps
    }
}

fn request(dir: &Path, command: &str) -> Option<String> {
    let mut stream = UnixStream::connect(dir.join(".socket.sock")).ok()?;
    stream.set_read_timeout(Some(IO_TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(IO_TIMEOUT)).ok()?;
    stream.write_all(command.as_bytes()).ok()?;
    let mut out = String::new();
    stream.read_to_string(&mut out).ok()?;
    Some(out)
}

/// `None` when the request failed; `Some(None)` when no window is active.
fn query_active(dir: &Path) -> Option<Option<String>> {
    let text = request(dir, "j/activewindow")?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let class = json.get("class").and_then(|c| c.as_str()).filter(|c| !c.is_empty());
    Some(class.map(str::to_string))
}

fn set(cache: &Cache, value: Option<String>) {
    if let Ok(mut guard) = cache.lock() {
        *guard = value;
    }
}

/// Sleeps `total` in small steps; false if asked to stop meanwhile.
fn pause(total: Duration, stop: &AtomicBool) -> bool {
    let mut waited = Duration::ZERO;
    while waited < total {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        thread::sleep(STEP);
        waited += STEP;
    }
    !stop.load(Ordering::Relaxed)
}

fn event_loop(dir: &Path, cache: &Cache, stop: &AtomicBool) {
    while !stop.load(Ordering::Relaxed) {
        if let Ok(mut stream) = UnixStream::connect(dir.join(".socket2.sock")) {
            if stream.set_read_timeout(Some(STEP)).is_ok() {
                if let Some(active) = query_active(dir) {
                    set(cache, active);
                }
                read_events(&mut stream, cache, stop);
            }
        }
        if !pause(RECONNECT_PAUSE, stop) {
            return;
        }
    }
}

/// Reads events until the socket closes or `stop` is set.
fn read_events(stream: &mut UnixStream, cache: &Cache, stop: &AtomicBool) {
    let mut pending: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 4096];
    while !stop.load(Ordering::Relaxed) {
        match stream.read(&mut chunk) {
            Ok(0) => return,
            Ok(n) => {
                pending.extend_from_slice(&chunk[..n]);
                while let Some(pos) = pending.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = pending.drain(..=pos).collect();
                    handle_line(&String::from_utf8_lossy(&line), cache);
                }
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return,
        }
    }
}

fn handle_line(line: &str, cache: &Cache) {
    if let Some(rest) = line.trim_end().strip_prefix("activewindow>>") {
        let class = rest.split(',').next().unwrap_or("");
        set(cache, (!class.is_empty()).then(|| class.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::os::unix::net::UnixListener;
    use std::time::Instant;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kf-hypr-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Answers every request on `.socket.sock` with `f(command)`.
    fn fake_requests(dir: &Path, f: impl Fn(&str) -> String + Send + 'static) {
        let listener = UnixListener::bind(dir.join(".socket.sock")).unwrap();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { return };
                let mut buf = [0u8; 256];
                let n = s.read(&mut buf).unwrap_or(0);
                let reply = f(&String::from_utf8_lossy(&buf[..n]));
                let _ = s.write_all(reply.as_bytes());
            }
        });
    }

    fn wait_for(provider: &HyprlandActiveWindows, expected: Option<&str>) -> bool {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(4) {
            if provider.foreground_app().as_deref() == expected {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn active_window_class() {
        let dir = temp_dir("active");
        fake_requests(&dir, |_| r#"{"class":"firefox","title":"x, y"}"#.into());
        assert_eq!(HyprlandActiveWindows::new(&dir).foreground_app().as_deref(), Some("firefox"));
    }

    #[test]
    fn empty_window_is_no_app() {
        let dir = temp_dir("empty");
        fake_requests(&dir, |_| "{}".into());
        assert_eq!(HyprlandActiveWindows::new(&dir).foreground_app(), None);
        let dir = temp_dir("emptyclass");
        fake_requests(&dir, |_| r#"{"class":""}"#.into());
        assert_eq!(HyprlandActiveWindows::new(&dir).foreground_app(), None);
    }

    #[test]
    fn clients_are_deduplicated_without_empty() {
        let dir = temp_dir("clients");
        fake_requests(&dir, |cmd| {
            if cmd == "j/clients" {
                r#"[{"class":"kitty"},{"class":""},{"class":"firefox"},{"class":"kitty"}]"#.into()
            } else {
                "{}".into()
            }
        });
        let apps = HyprlandActiveWindows::new(&dir).running_apps();
        assert_eq!(apps, vec!["kitty".to_string(), "firefox".to_string()]);
    }

    #[test]
    fn event_updates_cache() {
        let dir = temp_dir("events");
        fake_requests(&dir, |_| r#"{"class":"kitty"}"#.into());
        let listener = UnixListener::bind(dir.join(".socket2.sock")).unwrap();
        let provider = HyprlandActiveWindows::new(&dir);
        assert_eq!(provider.foreground_app().as_deref(), Some("kitty"));
        let (mut s, _) = listener.accept().unwrap();
        s.write_all(b"workspace>>2\nactivewindow>>Zed,main.rs, edit\n").unwrap();
        assert!(wait_for(&provider, Some("Zed")));
        s.write_all(b"activewindow>>,\n").unwrap();
        assert!(wait_for(&provider, None));
    }

    #[test]
    fn missing_sockets_give_nothing() {
        let dir = temp_dir("missing");
        let provider = HyprlandActiveWindows::new(&dir);
        assert_eq!(provider.foreground_app(), None);
        assert!(provider.running_apps().is_empty());
    }
}
