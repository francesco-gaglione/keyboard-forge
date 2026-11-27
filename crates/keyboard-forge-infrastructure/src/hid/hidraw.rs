//! Live connection to a keyboard through Linux `hidraw` (pure Rust, no hidapi).
//!
//! Finds the HID interface whose report descriptor declares usage page
//! 0xFF60, then reads it on a
//! background thread. It polls without blocking and
//! sleeps 20 ms when nothing arrived.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use keyboard_forge_application::ports::{
    KeyboardConnection, KeyboardEventSink, KeyboardLink, PortError, PortResult,
};
use keyboard_forge_domain::usb::RAW_HID_USAGE_PAGE;
use keyboard_forge_domain::{Device, KeyboardCommand, KeyboardEvent};

use super::protocol;
use crate::usb::sysfs::port_name;

const O_NONBLOCK: i32 = 0o4000;
/// Pause when there is nothing to read (20 ms).
const IDLE_SLEEP: Duration = Duration::from_millis(20);

/// A hidraw node and what we know about it.
#[derive(Debug, Clone)]
pub struct HidrawNode {
    pub dev_path: PathBuf,
    pub sys_path: PathBuf,
    pub vendor: u16,
    pub product: u16,
}

/// Every hidraw node with its USB ids (from `uevent`'s `HID_ID`).
pub fn list_nodes() -> Vec<HidrawNode> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/hidraw") else { return out };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let sys = e.path().join("device");
        let Ok(sys_path) = fs::canonicalize(&sys) else { continue };
        let Ok(uevent) = fs::read_to_string(sys.join("uevent")) else { continue };
        let Some((vendor, product)) = parse_hid_id(&uevent) else { continue };
        out.push(HidrawNode { dev_path: PathBuf::from("/dev").join(&name), sys_path, vendor, product });
    }
    out
}

/// `HID_ID=0003:00003297:00001977` → (0x3297, 0x1977).
pub fn parse_hid_id(uevent: &str) -> Option<(u16, u16)> {
    let line = uevent.lines().find(|l| l.starts_with("HID_ID="))?;
    let mut parts = line.trim_start_matches("HID_ID=").split(':');
    let _bus = parts.next()?;
    let vendor = u32::from_str_radix(parts.next()?, 16).ok()? as u16;
    let product = u32::from_str_radix(parts.next()?, 16).ok()? as u16;
    Some((vendor, product))
}

/// Does this report descriptor declare the vendor usage page 0xFF60?
pub fn has_raw_usage_page(descriptor: &[u8]) -> bool {
    let [lo, hi] = RAW_HID_USAGE_PAGE.to_le_bytes();
    descriptor.windows(3).any(|w| w == [0x06, lo, hi])
}

fn find_raw_node(device: &Device) -> Option<HidrawNode> {
    let marker = format!("/{}:", port_name(device));
    list_nodes().into_iter().find(|n| {
        n.vendor == device.usb.vendor
            && n.product == device.usb.product
            && n.sys_path.to_string_lossy().contains(&marker)
            && fs::read(n.sys_path.join("report_descriptor"))
                .map(|d| has_raw_usage_page(&d))
                .unwrap_or(false)
    })
}

/// The app folder (where `run-keyboard-forge.sh` lives): the binary sits in
/// `<app>/target/<profile>/keyboard-forge`.
fn app_dir() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            let profile_dir = exe.parent()?;
            let target = profile_dir.parent()?;
            (target.file_name()? == "target").then(|| target.parent().map(Path::to_path_buf)).flatten()
        })
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

/// Turn an open failure into advice the person can act on.
pub(crate) fn open_error(path: &Path, e: &std::io::Error) -> PortError {
    let dev = path.display();
    match e.kind() {
        ErrorKind::NotFound => PortError::new(format!(
            "{dev} is gone: the keyboard was unplugged. Plug it back in and press Connect."
        )),
        ErrorKind::PermissionDenied => PortError::new(format!(
            "No permission to open {dev}: the ZSA keyboard rule isn't installed. Run the command \
             below once in a terminal, then unplug and replug the keyboard.{}sudo sh {}",
            keyboard_forge_application::ports::FIX_COMMAND_MARKER,
            shell_quote(&app_dir().join("install-udev-rules.sh"))
        )),
        _ => PortError::new(format!("{dev}: {e}")),
    }
}

pub(crate) fn open_rw(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().read(true).write(true).custom_flags(O_NONBLOCK).open(path)
}

#[derive(Default)]
pub struct HidrawKeyboardLink;

impl KeyboardLink for HidrawKeyboardLink {
    fn open(&self, device: &Device, events: KeyboardEventSink) -> PortResult<Box<dyn KeyboardConnection>> {
        let node = find_raw_node(device).ok_or_else(|| {
            // Advice shown to the user.
            PortError::new(
                "Error connecting to the keyboard: make sure the layout flashed on your keyboard \
                 was recently compiled with Oryx and that the [Live training] option is toggled \
                 on in the advanced settings.",
            )
        })?;
        let file = open_rw(&node.dev_path).map_err(|e| open_error(&node.dev_path, &e))?;
        let reader = file.try_clone().map_err(|e| PortError::new(e.to_string()))?;
        let running = Arc::new(AtomicBool::new(true));
        let flag = running.clone();
        thread::Builder::new()
            .name("keyboard-forge-hid".into())
            .spawn(move || read_loop(reader, flag, events))
            .map_err(|e| PortError::new(e.to_string()))?;
        Ok(Box::new(HidrawConnection { file, running }))
    }
}

fn read_loop(mut file: File, running: Arc<AtomicBool>, events: KeyboardEventSink) {
    let mut buf = [0u8; 64];
    while running.load(Ordering::Relaxed) {
        match file.read(&mut buf) {
            Ok(0) => thread::sleep(IDLE_SLEEP),
            Ok(n) => {
                if let Some(ev) = protocol::decode(&buf[..n]) {
                    events(ev);
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::Interrupted => {
                thread::sleep(IDLE_SLEEP)
            }
            Err(_) => {
                if running.swap(false, Ordering::Relaxed) {
                    events(KeyboardEvent::Closed);
                }
                return;
            }
        }
    }
}

struct HidrawConnection {
    file: File,
    running: Arc<AtomicBool>,
}

impl KeyboardConnection for HidrawConnection {
    fn send(&mut self, command: &KeyboardCommand) -> PortResult<()> {
        let report = protocol::encode(command);
        self.file.write_all(&report).map_err(|e| PortError::new(e.to_string()))
    }

    fn close(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

impl Drop for HidrawConnection {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hid_id() {
        assert_eq!(parse_hid_id("DRIVER=hid-generic\nHID_ID=0003:00003297:00001977\n"), Some((0x3297, 0x1977)));
    }

    #[test]
    fn explains_open_errors() {
        let p = Path::new("/dev/hidraw3");
        let missing = open_error(p, &std::io::Error::from(ErrorKind::NotFound)).0;
        assert!(missing.contains("unplugged"));
        let (_, cmd) = keyboard_forge_application::ports::split_fix_command(&missing);
        assert!(cmd.is_none());
        let denied = open_error(p, &std::io::Error::from(ErrorKind::PermissionDenied)).0;
        let (_, cmd) = keyboard_forge_application::ports::split_fix_command(&denied);
        assert!(cmd.unwrap().starts_with("sudo sh"));
    }

    #[test]
    fn finds_usage_page() {
        assert!(has_raw_usage_page(&[0x06, 0x60, 0xFF, 0x09, 0x61]));
        assert!(!has_raw_usage_page(&[0x05, 0x01, 0x09, 0x06]));
    }
}
