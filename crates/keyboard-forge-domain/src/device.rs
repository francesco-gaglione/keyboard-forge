//! Devices found on the USB bus and the messages exchanged with a keyboard.

use crate::model::KeyboardModel;
use crate::usb::{self, FlashProtocol, UsbId};

/// Stable id of a plugged device (derived from where it is plugged in).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fingerprint(pub u64);

/// A ZSA keyboard (or bootloader) seen on the bus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub fingerprint: Fingerprint,
    pub usb: UsbId,
    pub model: KeyboardModel,
    pub friendly_name: String,
    pub bootloader: bool,
    /// Where the device sits (bus/port path), for logs.
    pub location: String,
}

impl Device {
    /// Build a device from its USB ids using the known USB id tables.
    pub fn from_usb(fingerprint: Fingerprint, usb: UsbId, location: impl Into<String>) -> Self {
        Self {
            fingerprint,
            usb,
            model: usb::model_for_product(usb.product),
            friendly_name: usb::friendly_name(usb.product).to_string(),
            bootloader: usb::is_bootloader(usb.product),
            location: location.into(),
        }
    }

    pub fn flash_protocol(&self) -> Option<FlashProtocol> {
        usb::flash_protocol(self.usb.product)
    }

    pub fn supports_rgb(&self) -> bool {
        usb::supports_rgb(self.usb.product)
    }

    pub fn status_led_max_index(&self) -> u8 {
        usb::status_led_max_index(self.usb.product)
    }
}

/// What the firmware tells us about the layout it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirmwareVersion {
    pub layout_id: String,
    pub revision_id: String,
    /// Mark of the layout Forge built this firmware from (`f` + 8 hex
    /// digits in the third part); `None` for firmware from elsewhere.
    pub forge_mark: Option<String>,
}

impl FirmwareVersion {
    /// Parse the `layoutId/revisionId[/f<mark>]` text the keyboard sends.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.trim_matches(char::from(0)).split('/');
        let layout_id = parts.next()?.trim().to_string();
        let revision_id = parts.next()?.trim().to_string();
        let forge_mark = match parts.next() {
            None => None,
            Some(third) => {
                let mark = third.trim().strip_prefix('f')?;
                if mark.len() != 8 || !mark.chars().all(|c| c.is_ascii_hexdigit()) {
                    return None;
                }
                Some(mark.to_ascii_lowercase())
            }
        };
        if parts.next().is_some() || layout_id.is_empty() || revision_id.is_empty() {
            return None;
        }
        Some(Self { layout_id, revision_id, forge_mark })
    }
}

/// Commands the app sends to a connected keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyboardCommand {
    RequestFirmwareVersion,
    RequestProtocolVersion,
    StartPairing,
    /// Answer to the keyboard's pairing challenge (6 bytes echoed back).
    ValidatePairing([u8; 6]),
    SetLayer { layer: u8, on: bool },
    TakeRgbControl(bool),
    SetRgbLed { led: u8, r: u8, g: u8, b: u8 },
    SetRgbAll { r: u8, g: u8, b: u8 },
    TakeStatusLedControl(bool),
    SetStatusLed { led: u8, on: bool },
    UpdateBrightness { increase: bool },
}

/// Events a connected keyboard reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyboardEvent {
    FirmwareVersion(FirmwareVersion),
    /// The keyboard asks to pair; the payload must be echoed back.
    PairingInput([u8; 6]),
    PairingKeyInput,
    PairingSuccess,
    PairingFailed,
    LayerChanged(u8),
    Key { column: u8, row: u8, pressed: bool },
    ToggleSmartLayers,
    TriggerSmartLayer,
    /// Forge's own event (not Oryx): the overlay key was pressed.
    OverlayToggle,
    ProtocolVersion(u8),
    /// The connection ended (unplugged or closed).
    Closed,
    Unknown(u8),
}

#[cfg(test)]
mod firmware_version_tests {
    use super::*;

    #[test]
    fn parses_two_or_three_parts() {
        let two = FirmwareVersion::parse("abc/rev1").unwrap();
        assert_eq!((two.layout_id.as_str(), two.revision_id.as_str(), two.forge_mark), ("abc", "rev1", None));
        let three = FirmwareVersion::parse("abc/rev1/f0a1B2c3d\0\0").unwrap();
        assert_eq!(three.forge_mark.as_deref(), Some("0a1b2c3d"));
    }

    #[test]
    fn rejects_the_rest() {
        for t in ["abc", "abc/", "/rev", "abc/rev/x0a1b2c3d", "abc/rev/f0a1b2c3", "abc/rev/f0a1b2c3dd", "abc/rev/fzzzzzzzz", "abc/rev/f0a1b2c3d/x"] {
            assert!(FirmwareVersion::parse(t).is_none(), "{t}");
        }
    }
}
