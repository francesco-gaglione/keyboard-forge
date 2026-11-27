//! Operating-system adapters: active window (X11, Hyprland), start at login, and the
//! not-yet-built hooks (local API, update checker).

mod hyprland;
pub use hyprland::HyprlandActiveWindows;

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use keyboard_forge_application::ports::{
    ActiveWindowProvider, ApiServer, WindowSource, Autostart, PortError, PortResult, UpdateChecker,
};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, Window};
use x11rb::rust_connection::RustConnection;

/// Used when the desktop gives no way to know the foreground app.
pub struct NoActiveWindows;

impl ActiveWindowProvider for NoActiveWindows {
    fn source(&self) -> WindowSource {
        WindowSource::Unsupported
    }
    fn foreground_app(&self) -> Option<String> {
        None
    }
    fn running_apps(&self) -> Vec<String> {
        Vec::new()
    }
}

/// Picks the source from the environment: Hyprland first, then X11, else unsupported.
pub fn detect_source(env: impl Fn(&str) -> Option<String>) -> WindowSource {
    let set = |name: &str| env(name).is_some_and(|v| !v.is_empty());
    if set("HYPRLAND_INSTANCE_SIGNATURE") && set("XDG_RUNTIME_DIR") {
        WindowSource::Hyprland
    } else if set("DISPLAY") {
        WindowSource::X11
    } else {
        WindowSource::Unsupported
    }
}

/// The active-window adapter that fits the running desktop session.
pub fn active_windows() -> std::sync::Arc<dyn ActiveWindowProvider> {
    match detect_source(|name| std::env::var(name).ok()) {
        WindowSource::Hyprland => match HyprlandActiveWindows::from_env() {
            Some(h) => std::sync::Arc::new(h),
            None => std::sync::Arc::new(NoActiveWindows),
        },
        WindowSource::X11 => std::sync::Arc::new(X11ActiveWindows::default()),
        WindowSource::Unsupported => std::sync::Arc::new(NoActiveWindows),
    }
}

#[cfg(test)]
mod detect_tests {
    use super::*;

    fn src(vars: &[(&str, &str)]) -> WindowSource {
        detect_source(|k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string()))
    }

    #[test]
    fn hyprland_wins_over_x11() {
        let both = [("HYPRLAND_INSTANCE_SIGNATURE", "abc"), ("XDG_RUNTIME_DIR", "/run/user/1"), ("DISPLAY", ":0")];
        assert_eq!(src(&both), WindowSource::Hyprland);
    }

    #[test]
    fn hyprland_needs_runtime_dir_and_signature() {
        assert_eq!(src(&[("HYPRLAND_INSTANCE_SIGNATURE", "abc"), ("DISPLAY", ":0")]), WindowSource::X11);
        assert_eq!(src(&[("HYPRLAND_INSTANCE_SIGNATURE", ""), ("XDG_RUNTIME_DIR", "/r"), ("DISPLAY", ":0")]), WindowSource::X11);
    }

    #[test]
    fn x11_and_unsupported() {
        assert_eq!(src(&[("DISPLAY", ":0")]), WindowSource::X11);
        assert_eq!(src(&[("DISPLAY", "")]), WindowSource::Unsupported);
        assert_eq!(src(&[]), WindowSource::Unsupported);
    }
}

/// Foreground app and open apps through X11 (`_NET_ACTIVE_WINDOW`,
/// `_NET_CLIENT_LIST`, `WM_CLASS`).
/// On a pure Wayland session without XWayland it reports nothing.
#[derive(Default)]
pub struct X11ActiveWindows {
    conn: Mutex<Option<(RustConnection, Window)>>,
}

impl X11ActiveWindows {
    fn with<T>(&self, f: impl FnOnce(&RustConnection, Window) -> Option<T>) -> Option<T> {
        let mut guard = self.conn.lock().ok()?;
        if guard.is_none() {
            let (conn, screen) = x11rb::connect(None).ok()?;
            let root = conn.setup().roots.get(screen)?.root;
            *guard = Some((conn, root));
        }
        let (conn, root) = guard.as_ref()?;
        let out = f(conn, *root);
        if out.is_none() {
            // The X server may have gone away; reconnect next time.
            if conn.flush().is_err() {
                *guard = None;
            }
        }
        out
    }
}

fn atom(conn: &RustConnection, name: &[u8]) -> Option<u32> {
    Some(conn.intern_atom(false, name).ok()?.reply().ok()?.atom)
}

fn window_class(conn: &RustConnection, window: Window) -> Option<String> {
    let reply = conn
        .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 1024)
        .ok()?
        .reply()
        .ok()?;
    // WM_CLASS is "instance\0Class\0"; the first part is used.
    let first = reply.value.split(|b| *b == 0).next()?;
    (!first.is_empty()).then(|| String::from_utf8_lossy(first).to_string())
}

impl ActiveWindowProvider for X11ActiveWindows {
    fn source(&self) -> WindowSource {
        WindowSource::X11
    }
    fn foreground_app(&self) -> Option<String> {
        self.with(|conn, root| {
            let active = atom(conn, b"_NET_ACTIVE_WINDOW")?;
            let reply = conn.get_property(false, root, active, AtomEnum::WINDOW, 0, 1).ok()?.reply().ok()?;
            let window = reply.value32()?.next()?;
            if window == 0 {
                return None;
            }
            window_class(conn, window)
        })
    }

    fn running_apps(&self) -> Vec<String> {
        self.with(|conn, root| {
            let list = atom(conn, b"_NET_CLIENT_LIST")?;
            let reply = conn.get_property(false, root, list, AtomEnum::WINDOW, 0, 4096).ok()?.reply().ok()?;
            let windows: Vec<u32> = reply.value32()?.collect();
            Some(windows.into_iter().filter_map(|w| window_class(conn, w)).collect())
        })
        .unwrap_or_default()
    }
}

/// Name of the systemd user unit `install.sh` writes.
pub const SERVICE_NAME: &str = "keyboard-forge.service";

/// Start at login. Two ways, the same ones `install.sh` uses:
/// - a systemd user service (`~/.config/systemd/user/keyboard-forge.service`):
///   when its unit file exists it is the only way used, switched with
///   `systemctl --user enable|disable`;
/// - otherwise an XDG autostart entry (`~/.config/autostart`).
///
/// Disabling never stops the service: the program asking is the one it runs.
pub struct LoginAutostart {
    xdg_file: Option<PathBuf>,
    unit_file: Option<PathBuf>,
    /// Runs `systemctl --user <args>`; true when it exits with 0.
    systemctl: fn(&[&str]) -> bool,
}

fn run_systemctl(args: &[&str]) -> bool {
    std::process::Command::new("systemctl")
        .arg("--user")
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

impl Default for LoginAutostart {
    fn default() -> Self {
        let config = dirs::config_dir();
        Self {
            xdg_file: config.as_ref().map(|d| d.join("autostart").join("keyboard-forge.desktop")),
            unit_file: config.map(|d| d.join("systemd").join("user").join(SERVICE_NAME)),
            systemctl: run_systemctl,
        }
    }
}

impl LoginAutostart {
    fn has_service(&self) -> bool {
        self.unit_file.as_ref().is_some_and(|f| f.exists())
    }

    fn remove_xdg(&self) -> PortResult<()> {
        match self.xdg_file.as_ref().map(fs::remove_file) {
            Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => Err(PortError::new(e.to_string())),
            _ => Ok(()),
        }
    }
}

impl Autostart for LoginAutostart {
    fn is_enabled(&self) -> bool {
        if self.has_service() {
            return (self.systemctl)(&["is-enabled", "--quiet", SERVICE_NAME]);
        }
        self.xdg_file.as_ref().is_some_and(|f| f.exists())
    }

    fn set_enabled(&self, enabled: bool) -> PortResult<()> {
        if self.has_service() {
            // One way only: an XDG entry next to the service would start a second copy.
            self.remove_xdg()?;
            let action = if enabled { "enable" } else { "disable" };
            return if (self.systemctl)(&[action, SERVICE_NAME]) {
                Ok(())
            } else {
                Err(PortError::new(format!("systemctl --user {action} {SERVICE_NAME} failed")))
            };
        }
        if !enabled {
            return self.remove_xdg();
        }
        let file = self.xdg_file.as_ref().ok_or_else(|| PortError::new("no config folder"))?;
        // Name/DisplayName "Keyboard Forge" with its own executable.
        let exe = std::env::current_exe().map_err(|e| PortError::new(e.to_string()))?;
        let exec = format!("\"{}\" --background", exe.display());
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(|e| PortError::new(e.to_string()))?;
        }
        let entry = format!("[Desktop Entry]\nType=Application\nName=Keyboard Forge\nExec={exec}\nX-GNOME-Autostart-enabled=true\n");
        fs::write(file, entry).map_err(|e| PortError::new(e.to_string()))
    }
}

#[cfg(test)]
mod autostart_tests {
    use super::*;
    use std::sync::Mutex;

    static CALLS: Mutex<Vec<String>> = Mutex::new(Vec::new());
    static LOCK: Mutex<()> = Mutex::new(());

    fn fake_ok(args: &[&str]) -> bool {
        CALLS.lock().unwrap().push(args.join(" "));
        true
    }

    fn setup(name: &str, with_service: bool) -> (LoginAutostart, PathBuf) {
        let dir = std::env::temp_dir().join(format!("kf-autostart-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let unit = dir.join(SERVICE_NAME);
        if with_service {
            fs::write(&unit, "[Unit]\n").unwrap();
        }
        CALLS.lock().unwrap().clear();
        (LoginAutostart { xdg_file: Some(dir.join("autostart").join("keyboard-forge.desktop")), unit_file: Some(unit), systemctl: fake_ok }, dir)
    }

    #[test]
    fn without_service_uses_the_xdg_entry() {
        let _g = LOCK.lock().unwrap();
        let (a, dir) = setup("xdg", false);
        assert!(!a.is_enabled());
        a.set_enabled(true).unwrap();
        assert!(a.is_enabled() && dir.join("autostart/keyboard-forge.desktop").exists());
        a.set_enabled(false).unwrap();
        assert!(!a.is_enabled());
        assert!(CALLS.lock().unwrap().is_empty(), "no systemctl without a unit file");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn with_service_switches_systemd_and_never_writes_xdg() {
        let _g = LOCK.lock().unwrap();
        let (a, dir) = setup("unit", true);
        fs::create_dir_all(dir.join("autostart")).unwrap();
        fs::write(dir.join("autostart/keyboard-forge.desktop"), "old").unwrap();
        assert!(a.is_enabled(), "follows systemctl is-enabled");
        a.set_enabled(true).unwrap();
        a.set_enabled(false).unwrap();
        assert!(!dir.join("autostart/keyboard-forge.desktop").exists(), "a leftover XDG entry is removed");
        let calls = CALLS.lock().unwrap().clone();
        assert_eq!(calls, [
            format!("is-enabled --quiet {SERVICE_NAME}"),
            format!("enable {SERVICE_NAME}"),
            format!("disable {SERVICE_NAME}"),
        ]);
        assert!(!calls.iter().any(|c| c.contains("--now") || c.starts_with("stop")), "never stops the running copy");
        let _ = fs::remove_dir_all(dir);
    }
}

/// Hook for the local keyboard API (gRPC on port 50051, compatible with ZSA's Keymapp API).
/// Implement `ApiServer` with a real server and wire it in `main.rs`.
#[derive(Default)]
pub struct ApiServerNotBuilt;

impl ApiServer for ApiServerNotBuilt {
    fn start(&self, _port: u16) -> PortResult<()> {
        Err(PortError::new("the local API isn't part of this version yet"))
    }
    fn stop(&self) {}
    fn is_running(&self) -> bool {
        false
    }
}

/// Hook for checking for updates; this version never reports one.
#[derive(Default)]
pub struct NoUpdates;

impl UpdateChecker for NoUpdates {
    fn latest_version(&self) -> PortResult<Option<String>> {
        Ok(None)
    }
}
