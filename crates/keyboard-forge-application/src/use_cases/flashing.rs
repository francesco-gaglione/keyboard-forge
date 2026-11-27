//! Use cases: flash a firmware file.
//!
//! Steps: wait for a keyboard in reset
//! mode → pick a `.bin`/`.hex` file matching the board → write it with
//! progress → "All done!".

use std::path::PathBuf;
use std::thread;

use keyboard_forge_domain::flash::FLASH_START_DELAY;
use keyboard_forge_domain::{Device, FirmwareFormat, FlashPhase, FlashProgress, FlashStep, Layout, LogLevel};

use crate::log::LogEvent;
use crate::app::{Inbox, Forge, UiEvent};
use crate::ports::FlashedVersion;
use crate::state::FlashSession;

/// Versions kept in the history per revision.
pub const MAX_HISTORY: usize = 50;

impl Forge {
    /// Start the flashing flow, from a keyboard or a bootloader.
    pub fn start_flash(&mut self, from: Option<Device>) {
        let revision = self.layout.as_ref().map(|l| l.revision.hash_id.clone());
        if self.connected.is_some() {
            self.disconnect();
        }
        let bootloader = from.clone().filter(|d| d.bootloader);
        let step = if bootloader.is_some() {
            FlashStep::SelectFirmware
        } else {
            FlashStep::WaitingForBootloader
        };
        self.flash = Some(FlashSession { step, target: from, bootloader, firmware: None, revision, built_from: None });
        self.update_flash_bootloader();
    }

    /// Start flashing a firmware file already chosen (built in the editor):
    /// it is written as soon as the keyboard is in reset mode.
    pub fn start_flash_with(&mut self, from: Option<Device>, firmware: PathBuf) {
        self.start_flash(from);
        if let Some(f) = self.flash.as_mut() {
            f.firmware = Some(firmware);
        }
        self.flash_preset_if_ready();
    }

    fn flash_preset_if_ready(&mut self) {
        let ready = self
            .flash
            .as_ref()
            .filter(|f| f.step == FlashStep::SelectFirmware)
            .and_then(|f| f.firmware.clone());
        if let Some(file) = ready {
            self.flash_firmware(file);
        }
    }

    pub fn cancel_flash(&mut self) {
        if let Some(f) = &self.flash {
            if matches!(f.step, FlashStep::Flashing { .. }) {
                return; // never interrupt a write
            }
        }
        self.flash = None;
    }

    /// File format the bootloader expects (`bin` for DFU, `hex` for HalfKay).
    pub fn flash_format(&self) -> Option<FirmwareFormat> {
        let f = self.flash.as_ref()?;
        let device = f.bootloader.as_ref().or(f.target.as_ref())?;
        device.flash_protocol().map(|p| p.firmware_format())
    }

    /// When a bootloader shows up while waiting, move on to picking a file.
    pub(crate) fn update_flash_bootloader(&mut self) {
        let Some(f) = self.flash.as_mut() else { return };
        if !matches!(f.step, FlashStep::WaitingForBootloader | FlashStep::SelectFirmware) {
            return;
        }
        let present = self.devices.iter().find(|d| d.bootloader).cloned();
        match (&f.step, present) {
            (FlashStep::WaitingForBootloader, Some(b)) => {
                f.bootloader = Some(b);
                f.step = FlashStep::SelectFirmware;
            }
            (FlashStep::SelectFirmware, None) => {
                f.bootloader = None;
                f.step = FlashStep::WaitingForBootloader;
            }
            (FlashStep::SelectFirmware, Some(b)) => f.bootloader = Some(b),
            _ => {}
        }
        self.flash_preset_if_ready();
    }

    /// Flash this file to the bootloader found earlier.
    pub fn flash_firmware(&mut self, file: PathBuf) {
        let Some(f) = self.flash.as_mut() else { return };
        let Some(device) = f.bootloader.clone() else {
            f.step = FlashStep::Failed("No keyboard in reset mode found".into());
            return;
        };
        if let Some(format) = device.flash_protocol().map(|p| p.firmware_format()) {
            let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if ext != format.extension() {
                f.step = FlashStep::Failed(format!(
                    "Please select a .{} file for this keyboard",
                    format.extension()
                ));
                return;
            }
        }
        f.step = FlashStep::Flashing { done: 0, total: 1, phase: FlashPhase::Preparing };
        let msg = LogEvent::FlashStarting { file: file.display().to_string(), device: device.friendly_name.to_string() };
        self.log(LogLevel::Info, msg);
        let flasher = self.ports.flasher.clone();
        let tx = self.inbox_tx.clone();
        thread::spawn(move || {
            // Wait a second before writing.
            thread::sleep(FLASH_START_DELAY);
            let progress_tx = tx.clone();
            let mut report = move |p: FlashProgress| {
                let _ = progress_tx.send(Inbox::FlashProgress(p));
            };
            let result = flasher.flash(&device, &file, &mut report).map_err(|e| e.to_string());
            let _ = tx.send(Inbox::FlashFinished(result));
        });
    }

    /// Adds a flashed layout to the history and drops the oldest entries
    /// beyond `MAX_HISTORY`.
    fn add_history_entry(&mut self, layout: &Layout) {
        let now = self.ports.clock.now_unix();
        if let Err(e) = self.ports.history.add(layout, now) {
            self.log(LogLevel::Error, LogEvent::HistoryAddFailed { error: e.to_string() });
            return;
        }
        let revision = &layout.revision.hash_id;
        for old in self.ports.history.list(revision).into_iter().skip(MAX_HISTORY) {
            if let Err(e) = self.ports.history.remove(revision, &old.id) {
                self.log(LogLevel::Error, LogEvent::HistoryRemoveFailed { error: e.to_string() });
            }
        }
    }

    /// The versions flashed from Forge for the connected layout's revision,
    /// most recent first.
    pub fn flash_history(&self) -> Vec<FlashedVersion> {
        match &self.layout {
            Some(l) => self.ports.history.list(&l.revision.hash_id),
            None => Vec::new(),
        }
    }

    /// Opens a past version as the draft. The reference (what the keyboard
    /// runs) is untouched, so differing keys count as edited.
    pub fn reopen_version(&mut self, id: &str) {
        let Some(revision) = self.layout.as_ref().map(|l| l.revision.hash_id.clone()) else { return };
        let Some(version) = self.ports.history.load(&revision, id) else {
            self.log(LogLevel::Error, LogEvent::HistoryVersionMissing);
            return;
        };
        let title = version.title.clone();
        self.draft = Some(version);
        self.save_draft();
        self.log(LogLevel::Info, LogEvent::HistoryReopened { title });
    }

    pub(crate) fn on_flash_progress(&mut self, p: FlashProgress) {
        let Some(f) = self.flash.as_mut() else { return };
        // Flasher messages go to the log at info level.
        let new_phase = !matches!(&f.step, FlashStep::Flashing { phase, .. } if *phase == p.phase);
        let phase = p.phase.clone();
        f.step = FlashStep::Flashing { done: p.done, total: p.total.max(1), phase: p.phase };
        if new_phase {
            self.log(LogLevel::Info, LogEvent::FlashPhase(phase));
        }
    }

    pub(crate) fn on_flash_finished(&mut self, result: Result<(), String>) {
        let Some(f) = self.flash.as_mut() else { return };
        match result {
            Ok(()) => {
                f.step = FlashStep::Complete;
                // From now on the keyboard runs the draft, not the Oryx layout
                // (or an unknown file: then the Oryx layout is the best guess).
                let saved = match (f.built_from.take(), f.revision.as_deref()) {
                    (Some(draft), _) => {
                        self.add_history_entry(&draft);
                        self.ports.drafts.save_flashed(&draft, &keyboard_forge_domain::forge_mark(&draft))
                    }
                    (None, Some(revision)) => self.ports.drafts.clear_flashed(revision),
                    (None, None) => Ok(()),
                };
                if let Err(e) = saved {
                    self.log(LogLevel::Error, LogEvent::RecordFlashedFailed { error: e.to_string() });
                }
                self.log(LogLevel::Info, LogEvent::FlashComplete);
                self.ui_events.push(UiEvent::FlashFinished);
            }
            Err(e) => {
                f.step = FlashStep::Failed(e.clone());
                // The flasher's error is logged at "fatal" level.
                self.log(LogLevel::Fatal, LogEvent::External(e));
            }
        }
    }
}
