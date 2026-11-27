//! Use cases: settings, start-at-login, local API hook, reset everything.

use keyboard_forge_domain::{LogLevel, Settings};

use crate::log::LogEvent;
use crate::app::Forge;

impl Forge {
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Apply a change to the settings and save them.
    pub fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        let before = self.settings.clone();
        change(&mut self.settings);
        if self.settings.api_enabled != before.api_enabled || self.settings.api_port != before.api_port {
            self.ports.api.stop();
            if self.settings.api_enabled {
                self.start_api();
            }
        }
        self.smart.enabled = self.settings.smart_layers_enabled;
        self.persist_settings();
    }

    /// Switch the overlay on or off and save it; the publisher hears it on the next pump.
    pub fn set_overlay(&mut self, enabled: bool) {
        if self.settings.overlay_enabled != enabled {
            self.update_settings(|s| s.overlay_enabled = enabled);
        }
    }

    /// Change where the overlay sits, its width and opacity (clamped) and save them;
    /// the publisher hears it on the next pump.
    pub fn set_overlay_appearance(&mut self, look: keyboard_forge_domain::OverlayAppearance) {
        let look = look.clamped();
        if self.settings.overlay_look != look {
            self.update_settings(|s| s.overlay_look = look);
        }
    }

    pub fn toggle_overlay(&mut self) {
        self.set_overlay(!self.settings.overlay_enabled);
    }

    /// Control-socket line `overlay toggle|show|hide`; `false` if the line is not an overlay command.
    pub fn overlay_command(&mut self, line: &str) -> bool {
        let rest = line.strip_prefix("overlay ").map(str::trim);
        if let Some(key) = rest.and_then(|r| r.strip_prefix("position ")) {
            let Some(position) = keyboard_forge_domain::OverlayPosition::from_key(key.trim()) else { return false };
            self.set_overlay_appearance(keyboard_forge_domain::OverlayAppearance { position, ..self.settings.overlay_look });
            return true;
        }
        match rest {
            Some("toggle") => self.toggle_overlay(),
            Some("show") => self.set_overlay(true),
            Some("hide") => self.set_overlay(false),
            _ => return false,
        }
        true
    }

    pub(crate) fn persist_settings(&mut self) {
        if let Err(e) = self.ports.settings.save(&self.settings) {
            self.log(LogLevel::Error, LogEvent::SettingsSaveFailed { error: e.to_string() });
        }
    }

    pub(crate) fn start_api(&mut self) {
        let port = self.settings.api_port;
        match self.ports.api.start(port) {
            Ok(()) => self.log(LogLevel::Info, LogEvent::ApiStarted { port }),
            Err(e) => self.log(LogLevel::Warning, LogEvent::ApiNotRunning { error: e.to_string() }),
        }
    }

    pub fn api_running(&self) -> bool {
        self.ports.api.is_running()
    }

    pub fn autostart_enabled(&self) -> bool {
        self.ports.autostart.is_enabled()
    }

    pub fn set_autostart(&mut self, enabled: bool) {
        if let Err(e) = self.ports.autostart.set_enabled(enabled) {
            self.log(LogLevel::Error, LogEvent::AutostartFailed { error: e.to_string() });
        }
    }

    /// Hook for the update checker (no self-updater yet).
    pub fn check_for_updates(&mut self) -> Result<Option<String>, String> {
        self.ports.updates.latest_version().map_err(|e| e.to_string())
    }

    /// "Clear application data": smart layers, heatmaps, settings and sign-in.
    pub fn reset_data(&mut self) {
        let mut errors = Vec::new();
        if let Err(e) = self.ports.heatmaps.clear() {
            errors.push(e.to_string());
        }
        if let Err(e) = self.ports.smart_layers.clear() {
            errors.push(e.to_string());
        }
        if let Err(e) = self.ports.accounts.clear() {
            errors.push(e.to_string());
        }
        self.settings = Settings::default();
        self.persist_settings();
        self.account = None;
        self.smart.bindings.clear();
        self.smart.enabled = self.settings.smart_layers_enabled;
        if let Some(h) = self.heatmap.as_mut() {
            h.clear();
            h.enabled = false;
        }
        for e in errors {
            self.log(LogLevel::Error, LogEvent::ClearDataFailed { error: e.to_string() });
        }
        self.log(LogLevel::Info, LogEvent::DataCleared);
    }
}
