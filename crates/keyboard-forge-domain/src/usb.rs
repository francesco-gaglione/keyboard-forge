//! USB identification rules: which vendor/product ids are ZSA keyboards,
//! what they are called and how they are flashed.
//!
//! The tables here describe the USB ids ZSA keyboards use (see PROTOCOL.md).

use crate::model::KeyboardModel;

/// ZSA Technology Labs.
pub const VENDOR_ZSA: u16 = 0x3297;
/// Legacy QMK vendor id used by early ErgoDox EZ boards.
pub const VENDOR_LEGACY: u16 = 0xFEED;
/// STMicroelectronics (STM32 DFU bootloader).
pub const VENDOR_STM: u16 = 0x0483;
/// PJRC / Teensy (HalfKay bootloader).
pub const VENDOR_TEENSY: u16 = 0x16C0;

/// Vendor-defined HID usage page of the raw HID interface keyboards talk on.
pub const RAW_HID_USAGE_PAGE: u16 = 0xFF60;

/// A USB vendor + product id pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UsbId {
    pub vendor: u16,
    pub product: u16,
}

impl UsbId {
    pub const fn new(vendor: u16, product: u16) -> Self {
        Self { vendor, product }
    }
}

/// How firmware is written to a keyboard in its bootloader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashProtocol {
    /// Teensy HalfKay over HID, Intel HEX firmware (ErgoDox EZ, AVR).
    HalfKay,
    /// USB DFU (STM32 / GD32), raw binary firmware.
    Dfu,
}

impl FlashProtocol {
    pub fn firmware_format(self) -> FirmwareFormat {
        match self {
            FlashProtocol::HalfKay => FirmwareFormat::Hex,
            FlashProtocol::Dfu => FirmwareFormat::Bin,
        }
    }
}

/// File format of a firmware image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirmwareFormat {
    Hex,
    Bin,
}

impl FirmwareFormat {
    /// Open-file dialog filter: `Firmware file (*.bin)` / `Firmware file (*.hex)`.
    pub fn dialog_label(self) -> String {
        format!("Firmware file (*.{})", self.extension())
    }

    pub fn extension(self) -> &'static str {
        match self {
            FirmwareFormat::Hex => "hex",
            FirmwareFormat::Bin => "bin",
        }
    }
}

/// Is this a device Forge cares about? (known vendor and known product)
pub fn is_interesting(id: UsbId) -> bool {
    matches!(
        id.vendor,
        VENDOR_ZSA | VENDOR_LEGACY | VENDOR_STM | VENDOR_TEENSY
    ) && friendly_name(id.product) != "unknown"
}

/// Model family for a product id (`get_model`).
pub fn model_for_product(product: u16) -> KeyboardModel {
    match product {
        0xDF11 => KeyboardModel::Stm32Bootloader,
        0xC6CE | 0xC6CF | 0x6060 => KeyboardModel::PlanckEz,
        0x4974..=0x4976 | 0x1307 | 0x0478 => KeyboardModel::ErgodoxEz,
        // Product ids by model:
        0x2010 | 0x2020 | 0x2030 => KeyboardModel::ErgodoxEzSt,
        0x2000..=0x2002 => KeyboardModel::IgnitionErgodoxStm32,
        0x2003 => KeyboardModel::IgnitionMoonlander,
        0x1977 | 0x1978 => KeyboardModel::Voyager,
        0x1969 | 0x1972 => KeyboardModel::Moonlander,
        0x1791 => KeyboardModel::IgnitionVoyagerGd32,
        0x0791 => KeyboardModel::IgnitionVoyagerStm32,
        _ => KeyboardModel::Unknown,
    }
}

/// Human name for a product id (`get_friendly_name`).
pub fn friendly_name(product: u16) -> &'static str {
    match product {
        0xDF11 => "Keyboard in Reset Mode",
        0xC6CF => "Planck EZ Glow",
        0xC6CE => "Planck EZ Standard",
        0x6060 => "Planck EZ",
        0x4976 | 0x2010 => "Ergodox EZ Glow",
        0x4975 | 0x2020 => "Ergodox EZ Shine",
        0x4974 | 0x2030 => "Ergodox EZ Original",
        0x2003 => "Moonlander in Reset Mode",
        0x2000..=0x2002 | 0x0478 => "Ergodox in Reset Mode",
        0x1977 | 0x1978 => "Voyager",
        0x1969 | 0x1972 => "Moonlander MK1",
        0x1791 | 0x0791 => "Voyager in Reset Mode",
        0x1307 => "Ergodox EZ",
        _ => "unknown",
    }
}

/// Is this product id a bootloader (keyboard in reset mode)?
pub fn is_bootloader(product: u16) -> bool {
    matches!(product, 0xDF11 | 0x2000..=0x2003 | 0x1791 | 0x0478 | 0x0791)
}

/// Flashing protocol for a product id, `None` when it can't be flashed.
pub fn flash_protocol(product: u16) -> Option<FlashProtocol> {
    match product {
        0x0478 | 0x1307 | 0x4974..=0x4976 => Some(FlashProtocol::HalfKay),
        0xDF11 | 0xC6CE | 0xC6CF | 0x6060 => Some(FlashProtocol::Dfu),
        0x2000..=0x2003 | 0x2010 | 0x2020 | 0x2030 => Some(FlashProtocol::Dfu),
        0x1969 | 0x1972 | 0x1977 | 0x1978 => Some(FlashProtocol::Dfu),
        0x1791 | 0x0791 => Some(FlashProtocol::Dfu),
        _ => None,
    }
}

/// Does the board have per-key RGB the app may drive?
pub fn supports_rgb(product: u16) -> bool {
    matches!(product, 0x1969 | 0x1977 | 0x1978 | 0x2010 | 0x4976 | 0xC6CF)
}

/// Highest status LED index the board accepts (0 = none).
pub fn status_led_max_index(product: u16) -> u8 {
    match product {
        0x1969 => 5,
        0x1307 | 0x1977 | 0x1978 | 0x2010 | 0x2020 | 0x2030 => 2,
        0x4974..=0x4976 => 2,
        0xC6CE | 0xC6CF => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voyager_is_recognised() {
        let id = UsbId::new(VENDOR_ZSA, 0x1977);
        assert!(is_interesting(id));
        assert_eq!(model_for_product(0x1977), KeyboardModel::Voyager);
        assert_eq!(flash_protocol(0x1977), Some(FlashProtocol::Dfu));
        assert!(!is_bootloader(0x1977));
    }

    #[test]
    fn ergodox_uses_halfkay_and_hex() {
        assert_eq!(flash_protocol(0x0478), Some(FlashProtocol::HalfKay));
        assert_eq!(FlashProtocol::HalfKay.firmware_format(), FirmwareFormat::Hex);
        assert!(is_bootloader(0x0478));
    }

    #[test]
    fn unknown_products_are_ignored() {
        assert!(!is_interesting(UsbId::new(VENDOR_ZSA, 0x1234)));
        assert!(!is_interesting(UsbId::new(0x046D, 0x1977)));
    }
}
