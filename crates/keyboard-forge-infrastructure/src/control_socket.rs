//! Control socket of the running instance (`<runtime dir>/keyboard-forge/control.sock`).
//!
//! Line based: a client sends one command line (`show`, later `overlay toggle`...)
//! and gets one reply line (`ok`). The server hands each command line to the
//! owner through a channel; it never touches the core itself. This is also how a
//! second launch finds out that an instance is already running.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// Default socket path: `<runtime dir>/keyboard-forge/control.sock`.
pub fn default_socket_path() -> Option<PathBuf> {
    crate::socket_dir().map(|d| d.join("control.sock"))
}

/// Receiving end of the command lines, shareable between the main loop and the window.
pub type Commands = Arc<Mutex<Receiver<String>>>;

pub struct ControlServer {
    path: PathBuf,
    commands: Commands,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
}

impl ControlServer {
    /// Binds the socket. A stale file (nobody answers) is replaced; a live one
    /// belongs to another instance and is left alone (`Err`).
    pub fn bind(path: &Path) -> Result<Self, String> {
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
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let accept = {
            let stop = stop.clone();
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((client, _)) => {
                            let _ = client.set_nonblocking(false);
                            let _ = client.set_read_timeout(Some(Duration::from_secs(2)));
                            let mut line = String::new();
                            if BufReader::new(&client).read_line(&mut line).is_ok() && !line.trim().is_empty() {
                                let _ = tx.send(line.trim().to_owned());
                                let _ = (&client).write_all(b"ok\n");
                            }
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(50)),
                    }
                }
            })
        };
        Ok(Self { path: path.to_owned(), commands: Arc::new(Mutex::new(rx)), stop, accept: Some(accept) })
    }

    pub fn commands(&self) -> Commands {
        self.commands.clone()
    }
}

impl Drop for ControlServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.accept.take() {
            let _ = handle.join();
        }
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Sends one command to a running instance. `Ok(reply)` if somebody answered,
/// `Err` if no instance is listening at `path`.
pub fn send(path: &Path, command: &str) -> Result<String, String> {
    let mut stream = UnixStream::connect(path).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(Duration::from_secs(3))).map_err(|e| e.to_string())?;
    writeln!(stream, "{command}").map_err(|e| e.to_string())?;
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply).map_err(|e| e.to_string())?;
    Ok(reply.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("kf-control-{}-{name}", std::process::id())).join("control.sock")
    }

    fn next(server: &ControlServer) -> Option<String> {
        server.commands().lock().unwrap().recv_timeout(Duration::from_secs(3)).ok()
    }

    #[test]
    fn show_is_delivered_and_acknowledged() {
        let path = tmp("show");
        let server = ControlServer::bind(&path).unwrap();
        assert_eq!(send(&path, "show").unwrap(), "ok");
        assert_eq!(next(&server).as_deref(), Some("show"));
        drop(server);
        assert!(!path.exists());
        assert!(send(&path, "show").is_err());
    }

    #[test]
    fn second_instance_is_detected() {
        let path = tmp("second");
        let _first = ControlServer::bind(&path).unwrap();
        assert!(ControlServer::bind(&path).is_err());
    }

    #[test]
    fn stale_socket_is_replaced() {
        let path = tmp("stale");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        drop(UnixListener::bind(&path).unwrap());
        assert!(path.exists());
        let server = ControlServer::bind(&path).unwrap();
        assert_eq!(send(&path, "show").unwrap(), "ok");
        assert_eq!(next(&server).as_deref(), Some("show"));
    }
}
