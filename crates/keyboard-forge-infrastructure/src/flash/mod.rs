//! Firmware flasher: picks DFU or HalfKay from the bootloader's ids.

mod dfu;
mod halfkay;
pub mod intel_hex;

use std::path::Path;

use keyboard_forge_application::ports::{FirmwareFlasher, PortError, PortResult};
use keyboard_forge_domain::{Device, FlashProgress, FlashProtocol};

/// Error for a device that is neither DFU nor HalfKay.
pub const UNKNOWN_PROTOCOL: &str = "unknown flash protocol";

#[derive(Default)]
pub struct UsbFirmwareFlasher;

impl FirmwareFlasher for UsbFirmwareFlasher {
    fn flash(&self, device: &Device, firmware: &Path, progress: &mut dyn FnMut(FlashProgress)) -> PortResult<()> {
        let protocol = device
            .flash_protocol()
            // Neither DFU nor HalfKay.
            .ok_or_else(|| PortError::new(UNKNOWN_PROTOCOL))?;
        match protocol {
            FlashProtocol::Dfu => {
                let data = std::fs::read(firmware)
                    .map_err(|e| PortError::new(format!("Error while opening firmware: {e}")))?;
                dfu::flash(device, &data, progress)
            }
            FlashProtocol::HalfKay => {
                let text = std::fs::read_to_string(firmware)
                    .map_err(|e| PortError::new(format!("Error while opening firmware: {e}")))?;
                let image = intel_hex::parse(&text)
                    .map_err(|e| PortError::new(format!("Error while parsing firmware: {e}")))?;
                halfkay::flash(&image, progress)
            }
        }
    }
}
