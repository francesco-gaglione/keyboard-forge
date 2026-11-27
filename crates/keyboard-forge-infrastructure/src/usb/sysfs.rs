//! Lists USB devices by reading Linux sysfs (`/sys/bus/usb/devices`).
//! Pure Rust, no libusb: each device folder has `idVendor` / `idProduct`.

use std::fs;
use std::path::{Path, PathBuf};

use keyboard_forge_application::ports::{DeviceScanner, PortError, PortResult};
use keyboard_forge_domain::usb::{is_interesting, UsbId};
use keyboard_forge_domain::{Device, Fingerprint};

pub struct SysfsDeviceScanner {
    root: PathBuf,
}

impl Default for SysfsDeviceScanner {
    fn default() -> Self {
        Self { root: PathBuf::from("/sys/bus/usb/devices") }
    }
}

/// FNV-1a: a stable number for where a device is plugged in.
pub fn fingerprint_of(port_path: &str) -> Fingerprint {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in port_path.bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    Fingerprint(hash & 0x7fff_ffff_ffff)
}

pub(crate) fn read_hex(path: &Path) -> Option<u16> {
    let text = fs::read_to_string(path).ok()?;
    u16::from_str_radix(text.trim(), 16).ok()
}

impl DeviceScanner for SysfsDeviceScanner {
    fn scan(&self) -> PortResult<Vec<Device>> {
        let entries = fs::read_dir(&self.root)
            .map_err(|e| PortError::new(format!("{}: {e}", self.root.display())))?;
        let mut devices = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.contains(':') || name.starts_with("usb") {
                continue; // interfaces and root hubs
            }
            let dir = entry.path();
            let (Some(vendor), Some(product)) = (read_hex(&dir.join("idVendor")), read_hex(&dir.join("idProduct"))) else {
                continue;
            };
            let id = UsbId::new(vendor, product);
            if !is_interesting(id) {
                continue;
            }
            devices.push(Device::from_usb(fingerprint_of(&name), id, format!("usb {name}")));
        }
        devices.sort_by_key(|d| d.fingerprint);
        Ok(devices)
    }
}

/// The sysfs folder name (e.g. `1-2.3`) of a device we found.
pub(crate) fn port_name(device: &Device) -> &str {
    device.location.strip_prefix("usb ").unwrap_or(&device.location)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_is_stable() {
        assert_eq!(fingerprint_of("1-2"), fingerprint_of("1-2"));
        assert_ne!(fingerprint_of("1-2"), fingerprint_of("1-3"));
    }

    #[test]
    fn scans_a_fake_sysfs_tree() {
        let root = std::env::temp_dir().join(format!("km-sysfs-{}", std::process::id()));
        let dev = root.join("3-1");
        fs::create_dir_all(&dev).unwrap();
        fs::write(dev.join("idVendor"), "3297\n").unwrap();
        fs::write(dev.join("idProduct"), "1977\n").unwrap();
        fs::create_dir_all(root.join("3-1:1.0")).unwrap();
        let other = root.join("3-2");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("idVendor"), "046d\n").unwrap();
        fs::write(other.join("idProduct"), "c52b\n").unwrap();
        let found = SysfsDeviceScanner { root: root.clone() }.scan().unwrap();
        fs::remove_dir_all(&root).ok();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].friendly_name, "Voyager");
        assert_eq!(port_name(&found[0]), "3-1");
    }

    #[test]
    fn garbage_sysfs_files_are_ignored() {
        let root = std::env::temp_dir().join(format!("km-sysfs-bad-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        for (name, content) in [("a", ""), ("b", "zzzz"), ("c", "123456789"), ("d", "\u{e9}\u{e9}\n"), ("e", "-1")] {
            fs::write(root.join(name), content).unwrap();
            assert_eq!(read_hex(&root.join(name)), None, "{name}");
        }
        assert_eq!(read_hex(&root.join("missing")), None);
        let dev = root.join("9-9");
        fs::create_dir_all(&dev).unwrap();
        fs::write(dev.join("idVendor"), "xx").unwrap();
        let found = SysfsDeviceScanner { root: root.clone() }.scan().unwrap();
        fs::remove_dir_all(&root).ok();
        assert!(found.is_empty());
    }
}
