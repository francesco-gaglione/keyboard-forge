//! `LayerPublisher` over a Unix socket: every connected client (Waybar, Polybar,
//! `keyboard-forge layer --follow`) receives one text line per layer change.
//!
//! The line format is not known here: `main.rs` injects a formatter. Writes are
//! non-blocking and a client that cannot take a short line is dropped, so the
//! UI thread never waits.

use std::io::Write;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use keyboard_forge_application::ports::{ActiveLayer, LayerPublisher};

/// Turns the active layer (None = keyboard disconnected) into one line, without newline.
pub type LineFormatter = Box<dyn Fn(Option<&ActiveLayer>) -> String + Send>;

/// Default socket path: `<runtime dir>/keyboard-forge/layer.sock`.
pub fn default_socket_path() -> Option<PathBuf> {
    crate::socket_dir().map(|d| d.join("layer.sock"))
}

struct Shared {
    /// Latest line (with newline), sent to every new client.
    latest: String,
    clients: Vec<UnixStream>,
}

pub struct LayerSocket {
    path: PathBuf,
    format: LineFormatter,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
}

impl LayerSocket {
    /// Binds the socket at `path`. A stale file (nobody answers) is replaced;
    /// a live one belongs to another instance and is left alone (`Err`).
    pub fn bind(path: &Path, format: LineFormatter) -> Result<Self, String> {
        if let Some(dir) = path.parent() {
            std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir).map_err(|e| format!("cartella {}: {e}", dir.display()))?;
        }
        if path.exists() {
            if UnixStream::connect(path).is_ok() {
                return Err(format!("{} è già usato da un'altra istanza", path.display()));
            }
            let _ = std::fs::remove_file(path);
        }
        let listener = UnixListener::bind(path).map_err(|e| format!("socket {}: {e}", path.display()))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let shared = Arc::new(Mutex::new(Shared { latest: format!("{}\n", format(None)), clients: Vec::new() }));
        let stop = Arc::new(AtomicBool::new(false));
        let accept = {
            let (shared, stop) = (shared.clone(), stop.clone());
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut client, _)) => {
                            if client.set_nonblocking(true).is_err() {
                                continue;
                            }
                            let Ok(mut s) = shared.lock() else { return };
                            if client.write_all(s.latest.as_bytes()).is_ok() {
                                s.clients.push(client);
                            }
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(100)),
                    }
                }
            })
        };
        Ok(Self { path: path.to_owned(), format, shared, stop, accept: Some(accept) })
    }
}

impl LayerPublisher for LayerSocket {
    fn publish(&mut self, layer: Option<&ActiveLayer>) {
        let line = format!("{}\n", (self.format)(layer));
        let Ok(mut s) = self.shared.lock() else { return };
        s.clients.retain_mut(|c| c.write_all(line.as_bytes()).is_ok());
        s.latest = line;
    }
}

impl Drop for LayerSocket {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.accept.take() {
            let _ = h.join();
        }
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};

    fn fmt() -> LineFormatter {
        Box::new(|l| l.map_or("off".to_owned(), |l| format!("L{}", l.index)))
    }

    fn layer(i: u8) -> ActiveLayer {
        ActiveLayer { index: i, name: String::new(), color: None }
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kf-layer-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("layer.sock")
    }

    fn read_line(r: &mut BufReader<UnixStream>) -> String {
        let mut s = String::new();
        r.read_line(&mut s).unwrap();
        s.trim().to_owned()
    }

    fn client(path: &Path) -> BufReader<UnixStream> {
        let c = UnixStream::connect(path).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        BufReader::new(c)
    }

    #[test]
    fn client_gets_current_line_then_updates() {
        let path = tmp("cur");
        let mut sock = LayerSocket::bind(&path, fmt()).unwrap();
        sock.publish(Some(&layer(2)));
        let mut c = client(&path);
        assert_eq!(read_line(&mut c), "L2");
        sock.publish(Some(&layer(3)));
        assert_eq!(read_line(&mut c), "L3");
        sock.publish(None);
        assert_eq!(read_line(&mut c), "off");
        drop(sock);
        assert!(!path.exists());
    }

    #[test]
    fn stale_socket_is_replaced_and_live_one_is_kept() {
        let path = tmp("stale");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        drop(UnixListener::bind(&path).unwrap()); // leaves the file behind
        assert!(path.exists());
        let sock = LayerSocket::bind(&path, fmt()).unwrap();
        assert!(LayerSocket::bind(&path, fmt()).is_err());
        let mut c = client(&path);
        assert_eq!(read_line(&mut c), "off");
        drop(sock);
    }
}
