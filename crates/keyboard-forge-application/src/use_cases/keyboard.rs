//! Use cases: find keyboards, connect, disconnect, react to what they send.
//!
//! Connection sequence: open the raw HID interface,
//! ask for the firmware version (`layoutId/revisionId`), then fetch that
//! layout from Oryx. A pairing challenge is answered by echoing its 6 bytes.

use std::sync::Arc;

use keyboard_forge_domain::geometry::matrix_index;
use keyboard_forge_domain::{Fingerprint, KeyboardCommand, KeyboardEvent, LogLevel};

use crate::app::{Inbox, Forge, UiEvent};
use crate::log::LogEvent;
use crate::state::{Connected, LayoutStatus};

impl Forge {
    /// Rescan the bus. Returns true if the list changed.
    pub(crate) fn refresh_devices(&mut self) -> bool {
        let found = match self.ports.scanner.scan() {
            Ok(d) => d,
            Err(e) => {
                self.log(LogLevel::Error, LogEvent::ListUsbFailed { error: e.to_string() });
                return false;
            }
        };
        if found == self.devices {
            return false;
        }
        let new_lines: Vec<LogEvent> = found
            .iter()
            .filter(|d| !self.devices.iter().any(|o| o.fingerprint == d.fingerprint))
            .map(|d| LogEvent::NewDevice {
                name: d.friendly_name.to_string(),
                location: d.location.to_string(),
                bootloader: d.bootloader,
            })
            .collect();
        for msg in new_lines {
            self.log(LogLevel::Info, msg);
        }
        let gone: Vec<_> = self
            .devices
            .iter()
            .filter(|d| !found.iter().any(|n| n.fingerprint == d.fingerprint))
            .cloned()
            .collect();
        for d in &gone {
            self.log(LogLevel::Info, LogEvent::DeviceDisconnected { name: d.friendly_name.to_string() });
        }
        self.devices = found;

        if let Some(c) = &self.connected {
            let fp = c.device.fingerprint;
            if gone.iter().any(|d| d.fingerprint == fp) {
                self.drop_connection();
                self.ui_events.push(UiEvent::Disconnected);
            }
        }
        self.after_devices_changed();
        true
    }

    fn after_devices_changed(&mut self) {
        self.update_flash_bootloader();
        if self.autoconnect_seen.is_none()
            && self.devices.iter().any(|d| !d.bootloader && d.model.has_layout())
        {
            self.autoconnect_seen = Some(std::time::Instant::now());
        }
    }

    /// "Automatically connect to the first ZSA keyboard detected": 1 s after
    /// it shows up, once per run.
    pub(crate) fn autoconnect_if_due(&mut self, now: std::time::Instant) -> bool {
        if !self.settings.startup_autoconnect || self.autoconnect_tried || self.connected.is_some() || self.flash.is_some() {
            return false;
        }
        let Some(seen) = self.autoconnect_seen else { return false };
        if now.duration_since(seen) < crate::app::AUTOCONNECT_DELAY {
            return false;
        }
        let Some(fp) = self.devices.iter().find(|d| !d.bootloader && d.model.has_layout()).map(|d| d.fingerprint) else {
            return false;
        };
        self.autoconnect_tried = true;
        self.log(LogLevel::Info, LogEvent::AutoConnecting);
        self.connect(fp)
    }

    /// Open the live connection to a keyboard.
    pub fn connect(&mut self, fingerprint: Fingerprint) -> bool {
        let Some(device) = self.devices.iter().find(|d| d.fingerprint == fingerprint).cloned() else {
            self.log(LogLevel::Fatal, LogEvent::ConnectUnknownDevice);
            return false;
        };
        if self.connected.is_some() {
            self.disconnect();
        }
        let tx = self.inbox_tx.clone();
        let sink = Arc::new(move |ev: KeyboardEvent| {
            let _ = tx.send(Inbox::Keyboard(fingerprint, ev));
        });
        match self.ports.link.open(&device, sink) {
            Ok(mut conn) => {
                let pressed = vec![false; device.model.key_count().unwrap_or(0)];
                self.log(
                    LogLevel::Info,
                    LogEvent::DeviceOpened { name: device.friendly_name.to_string(), location: device.location.to_string() },
                );
                if let Err(e) = conn.send(&KeyboardCommand::RequestFirmwareVersion) {
                    self.log(LogLevel::Error, LogEvent::AskFirmwareVersionFailed { error: e.to_string() });
                }
                self.connection = Some(conn);
                self.connect_error = None;
                self.connected = Some(Connected {
                    device,
                    firmware: None,
                    protocol_version: None,
                    current_layer: 0,
                    pressed,
                    layout_status: LayoutStatus::WaitingForFirmware,
                    opened_at: std::time::Instant::now(),
                });
                self.ui_events.push(UiEvent::Connected);
                true
            }
            Err(e) => {
                let msg = LogEvent::ConnectFailed { name: device.friendly_name.to_string(), error: e.to_string() };
                self.log(LogLevel::Error, msg.clone());
                self.connect_error = Some(msg.clone());
                self.ui_events.push(UiEvent::ConnectFailed(msg));
                false
            }
        }
    }

    /// Close the connection and forget the layout.
    pub fn disconnect(&mut self) {
        if let Some(c) = &self.connected {
            let msg = LogEvent::DeviceClosed { name: c.device.friendly_name.to_string() };
            self.log(LogLevel::Info, msg);
        }
        self.drop_connection();
        self.ui_events.push(UiEvent::Disconnected);
    }

    pub(crate) fn drop_connection(&mut self) {
        self.flush_heatmap();
        if let Some(mut conn) = self.connection.take() {
            conn.close();
        }
        self.connected = None;
        self.layout = None;
        self.draft = None;
        self.heatmap = None;
        self.smart.bindings.clear();
        self.smart.active = None;
        self.smart_tracker.reset();
    }

    /// Send a command to the connected keyboard (logs failures).
    pub(crate) fn send(&mut self, command: KeyboardCommand) {
        let result = match self.connection.as_mut() {
            Some(conn) => conn.send(&command),
            None => return,
        };
        if let Err(e) = result {
            self.log(LogLevel::Error, LogEvent::SendFailed { command: format!("{command:?}"), error: e.to_string() });
        }
    }

    pub(crate) fn handle_keyboard_event(&mut self, fingerprint: Fingerprint, event: KeyboardEvent) {
        let ours = self.connected.as_ref().map(|c| c.device.fingerprint) == Some(fingerprint);
        if !ours {
            return;
        }
        match event {
            KeyboardEvent::FirmwareVersion(fw) => {
                let msg = LogEvent::FirmwareRuns { layout_id: fw.layout_id.to_string(), revision_id: fw.revision_id.to_string() };
                self.log(LogLevel::Info, msg);
                if let Some(c) = self.connected.as_mut() {
                    c.firmware = Some(fw);
                }
                // Order: load the
                // smart layers, ask to pair, ask the protocol version, show the layout.
                self.load_smart_layer_bindings();
                self.send(KeyboardCommand::StartPairing);
                self.send(KeyboardCommand::RequestProtocolVersion);
                self.request_layout();
            }
            KeyboardEvent::ProtocolVersion(v) => {
                if let Some(c) = self.connected.as_mut() {
                    c.protocol_version = Some(v);
                }
                self.log(LogLevel::Info, LogEvent::ProtocolVersion { version: v.to_string() });
            }
            KeyboardEvent::PairingInput(bytes) => {
                self.log(LogLevel::Info, LogEvent::PairingStarted);
                self.send(KeyboardCommand::ValidatePairing(bytes));
            }
            KeyboardEvent::PairingKeyInput => self.log(LogLevel::Info, LogEvent::PairingWaitingForKey),
            KeyboardEvent::PairingSuccess => self.log(LogLevel::Info, LogEvent::PairingSucceeded),
            KeyboardEvent::PairingFailed => self.log(LogLevel::Warning, LogEvent::PairingFailed),
            KeyboardEvent::LayerChanged(layer) => {
                if let Some(c) = self.connected.as_mut() {
                    c.current_layer = layer as usize;
                }
            }
            KeyboardEvent::Key { column, row, pressed } => self.on_key(column, row, pressed),
            KeyboardEvent::ToggleSmartLayers => self.toggle_smart_layers(),
            // Forget the previous window so the next poll
            // re-applies the smart layer for the app in front.
            KeyboardEvent::OverlayToggle => self.toggle_overlay(),
            KeyboardEvent::TriggerSmartLayer => self.smart_tracker.reset(),
            KeyboardEvent::Closed => {
                if self.connected.is_some() {
                    self.log(LogLevel::Warning, LogEvent::ConnectionClosed);
                    self.drop_connection();
                    self.ui_events.push(UiEvent::Disconnected);
                }
            }
            KeyboardEvent::Unknown(id) => {
                self.log(LogLevel::Warning, LogEvent::UnknownKeyboardEvent { id });
            }
        }
    }

    fn on_key(&mut self, column: u8, row: u8, pressed: bool) {
        let Some(c) = self.connected.as_mut() else { return };
        let Some(index) = matrix_index(c.device.model, column, row) else { return };
        if let Some(slot) = c.pressed.get_mut(index) {
            *slot = pressed;
        }
        let layer = c.current_layer;
        if pressed {
            self.record_stroke(layer, index);
        }
    }

    /// Close a keyboard that never said which firmware it runs (5 s).
    pub(crate) fn check_firmware_timeout(&mut self, now: std::time::Instant) -> bool {
        let expired = self.connected.as_ref().is_some_and(|c| {
            c.firmware.is_none() && now.duration_since(c.opened_at) >= crate::app::FIRMWARE_VERSION_TIMEOUT
        });
        if expired {
            self.log(LogLevel::Fatal, LogEvent::FirmwareVersionTimeout);
            self.drop_connection();
            self.ui_events.push(UiEvent::Disconnected);
        }
        expired
    }

    /// Fingerprint of the connected keyboard, if any.
    pub fn connected_fingerprint(&self) -> Option<Fingerprint> {
        self.connected.as_ref().map(|c| c.device.fingerprint)
    }
}
