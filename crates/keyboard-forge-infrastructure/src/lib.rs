//! Forge infrastructure: adapters implementing the application's ports.
//!
//! | Port                    | Adapter                                   |
//! |-------------------------|-------------------------------------------|
//! | `DeviceScanner`         | [`usb::SysfsDeviceScanner`] (Linux sysfs)  |
//! | `KeyboardLink`          | [`hid::HidrawKeyboardLink`] (Linux hidraw) |
//! | `FirmwareFlasher`       | [`flash::UsbFirmwareFlasher`] (DFU, HalfKay) |
//! | `LayoutSource`, `OryxAuth` | [`oryx::OryxClient`] (GraphQL via curl) |
//! | stores                  | [`storage::JsonStore`] (JSON files)       |
//! | `ActiveWindowProvider`  | [`system::HyprlandActiveWindows`], [`system::X11ActiveWindows`], [`system::NoActiveWindows`] (chosen by [`system::active_windows`]) |
//! | `Autostart`             | [`system::LoginAutostart`]                |
//! | `LayerPublisher`        | [`layer_socket::LayerSocket`] (Unix socket) |
//! | `ApiServer`, `UpdateChecker` | hooks, not built yet                  |
//!
//! [`demo`] holds stand-ins used by `--demo`.

pub mod demo;
pub mod flash;
pub mod hid;
pub mod control_socket;
pub mod layer_socket;
pub mod oryx;
pub mod qmk;
pub mod storage;
pub mod system;
pub mod usb;

use std::path::PathBuf;

/// Folder of the runtime sockets: `$KEYBOARD_FORGE_RUNTIME_DIR` (tests, demo)
/// or `$XDG_RUNTIME_DIR`, plus `keyboard-forge`. `None` if neither is set.
pub fn socket_dir() -> Option<PathBuf> {
    let var = |n: &str| std::env::var_os(n).filter(|d| !d.is_empty());
    let base = var("KEYBOARD_FORGE_RUNTIME_DIR").or_else(|| var("XDG_RUNTIME_DIR"))?;
    Some(PathBuf::from(base).join("keyboard-forge"))
}

/// True if `$KEYBOARD_FORGE_RUNTIME_DIR` is set (demo may then use sockets).
pub fn runtime_dir_overridden() -> bool {
    std::env::var_os("KEYBOARD_FORGE_RUNTIME_DIR").is_some_and(|d| !d.is_empty())
}

/// Folder for settings, heatmaps, smart layers and the layout cache.
pub fn data_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("keyboard-forge")
}
