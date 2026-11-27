//! The raw-HID wire format between Forge and ZSA firmware.
//!
//! Every report written is 33
//! bytes, `[0x00 (report id), command, params..., 0...]`. Reports read start
//! with an event id; its data runs until a `0xFE` stop byte. A report that
//! starts with `0xFE` carries the protocol version in its second byte.

use keyboard_forge_domain::{FirmwareVersion, KeyboardCommand, KeyboardEvent};

pub const REPORT_LEN: usize = 33;
pub const STOP_BYTE: u8 = 0xFE;

pub mod cmd {
    pub const FIRMWARE_VERSION: u8 = 0x00;
    pub const PAIRING_INIT: u8 = 0x01;
    pub const PAIRING_VALIDATE: u8 = 0x02;
    pub const SET_LAYER: u8 = 0x04;
    pub const RGB_CONTROL: u8 = 0x05;
    pub const SET_RGB_LED: u8 = 0x06;
    pub const SET_STATUS_LED: u8 = 0x07;
    pub const UPDATE_BRIGHTNESS: u8 = 0x08;
    pub const SET_RGB_LED_ALL: u8 = 0x09;
    pub const STATUS_LED_CONTROL: u8 = 0x0A;
    pub const PROTOCOL_VERSION: u8 = 0xFE;
}

pub mod evt {
    pub const FIRMWARE_VERSION: u8 = 0x00;
    pub const PAIRING_INPUT: u8 = 0x01;
    pub const PAIRING_KEY_INPUT: u8 = 0x02;
    pub const PAIRING_FAILED: u8 = 0x03;
    pub const PAIRING_SUCCESS: u8 = 0x04;
    pub const LAYER: u8 = 0x05;
    pub const KEYDOWN: u8 = 0x06;
    pub const KEYUP: u8 = 0x07;
    pub const TOGGLE_SMART_LAYER: u8 = 0x09;
    pub const TRIGGER_SMART_LAYER: u8 = 0x0A;
    /// Forge's own event (generated keymap), not part of Oryx.
    pub const OVERLAY_TOGGLE: u8 = 0xF0;
    pub const PROTOCOL_VERSION: u8 = 0xFD;
}

/// Build the 33-byte report for a command.
pub fn encode(command: &KeyboardCommand) -> [u8; REPORT_LEN] {
    let (id, params): (u8, Vec<u8>) = match command {
        KeyboardCommand::RequestFirmwareVersion => (cmd::FIRMWARE_VERSION, vec![]),
        KeyboardCommand::RequestProtocolVersion => (cmd::PROTOCOL_VERSION, vec![]),
        KeyboardCommand::StartPairing => (cmd::PAIRING_INIT, vec![0; 6]),
        KeyboardCommand::ValidatePairing(bytes) => (cmd::PAIRING_VALIDATE, bytes.to_vec()),
        // The on/off flag comes first, then the layer.
        KeyboardCommand::SetLayer { layer, on } => (cmd::SET_LAYER, vec![*on as u8, *layer]),
        KeyboardCommand::TakeRgbControl(on) => (cmd::RGB_CONTROL, vec![*on as u8]),
        KeyboardCommand::SetRgbLed { led, r, g, b } => (cmd::SET_RGB_LED, vec![*led, *r, *g, *b]),
        KeyboardCommand::SetRgbAll { r, g, b } => (cmd::SET_RGB_LED_ALL, vec![*r, *g, *b]),
        KeyboardCommand::TakeStatusLedControl(on) => (cmd::STATUS_LED_CONTROL, vec![*on as u8]),
        KeyboardCommand::SetStatusLed { led, on } => (cmd::SET_STATUS_LED, vec![*led, *on as u8]),
        KeyboardCommand::UpdateBrightness { increase } => (cmd::UPDATE_BRIGHTNESS, vec![*increase as u8]),
    };
    let mut report = [0u8; REPORT_LEN];
    report[1] = id;
    for (i, p) in params.iter().take(REPORT_LEN - 2).enumerate() {
        report[2 + i] = *p;
    }
    report
}

/// Decode one report read from the keyboard (without report id).
pub fn decode(data: &[u8]) -> Option<KeyboardEvent> {
    let (&id, rest) = data.split_first()?;
    if id == STOP_BYTE {
        return Some(KeyboardEvent::ProtocolVersion(*rest.first()?));
    }
    let end = rest.iter().position(|&b| b == STOP_BYTE).unwrap_or(rest.len());
    let payload = &rest[..end];
    Some(match id {
        evt::FIRMWARE_VERSION => {
            let text = String::from_utf8_lossy(payload);
            KeyboardEvent::FirmwareVersion(FirmwareVersion::parse(&text)?)
        }
        evt::PAIRING_INPUT => {
            let mut bytes = [0u8; 6];
            for (i, b) in payload.iter().take(6).enumerate() {
                bytes[i] = *b;
            }
            KeyboardEvent::PairingInput(bytes)
        }
        evt::PAIRING_KEY_INPUT => KeyboardEvent::PairingKeyInput,
        evt::PAIRING_FAILED => KeyboardEvent::PairingFailed,
        evt::PAIRING_SUCCESS => KeyboardEvent::PairingSuccess,
        evt::LAYER => KeyboardEvent::LayerChanged(*payload.first()?),
        evt::KEYDOWN | evt::KEYUP => {
            if payload.len() < 2 {
                return None;
            }
            KeyboardEvent::Key { column: payload[0], row: payload[1], pressed: id == evt::KEYDOWN }
        }
        evt::TOGGLE_SMART_LAYER => KeyboardEvent::ToggleSmartLayers,
        evt::TRIGGER_SMART_LAYER => KeyboardEvent::TriggerSmartLayer,
        evt::OVERLAY_TOGGLE => KeyboardEvent::OverlayToggle,
        evt::PROTOCOL_VERSION => KeyboardEvent::ProtocolVersion(*payload.first()?),
        other => KeyboardEvent::Unknown(other),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_set_layer() {
        let r = encode(&KeyboardCommand::SetLayer { layer: 3, on: true });
        assert_eq!(&r[..4], &[0, 0x04, 1, 3]);
        assert_eq!(r.len(), 33);
    }

    #[test]
    fn decodes_events() {
        let mut fw = b"\x00abcd/xyz9".to_vec();
        fw.push(0xFE);
        assert_eq!(
            decode(&fw),
            Some(KeyboardEvent::FirmwareVersion(FirmwareVersion { layout_id: "abcd".into(), revision_id: "xyz9".into(), forge_mark: None }))
        );
        assert_eq!(decode(&[0x06, 2, 5, 0xFE]), Some(KeyboardEvent::Key { column: 2, row: 5, pressed: true }));
        assert_eq!(decode(&[0x07, 2, 5, 0xFE]), Some(KeyboardEvent::Key { column: 2, row: 5, pressed: false }));
        assert_eq!(decode(&[0x05, 2, 0xFE]), Some(KeyboardEvent::LayerChanged(2)));
        assert_eq!(decode(&[0xF0, 0xFE]), Some(KeyboardEvent::OverlayToggle));
        assert_eq!(decode(&[0xFE, 4]), Some(KeyboardEvent::ProtocolVersion(4)));
        assert_eq!(decode(&[0x01, 1, 2, 3, 4, 5, 6, 0xFE]), Some(KeyboardEvent::PairingInput([1, 2, 3, 4, 5, 6])));
    }
}
