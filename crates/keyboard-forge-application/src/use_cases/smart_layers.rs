//! Use cases: smart layers (turn a layer on while a chosen app is in front).

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use keyboard_forge_domain::smart_layer::POLL_INTERVAL;
use keyboard_forge_domain::{KeyboardCommand, LogLevel, SmartLayerBinding};

use crate::log::LogEvent;
use crate::app::Forge;

impl Forge {
    fn layout_id(&self) -> Option<String> {
        self.connected.as_ref()?.firmware.as_ref().map(|f| f.layout_id.clone())
    }

    pub(crate) fn load_smart_layer_bindings(&mut self) {
        if let Some(id) = self.layout_id() {
            self.smart.bindings = self.ports.smart_layers.load(&id);
            self.smart_tracker.reset();
        }
    }

    fn save_bindings(&mut self) {
        if let Some(id) = self.layout_id() {
            let bindings = self.smart.bindings.clone();
            if let Err(e) = self.ports.smart_layers.save(&id, &bindings) {
                self.log(LogLevel::Error, LogEvent::SmartLayersSaveFailed { error: e.to_string() });
            }
        }
    }

    pub fn smart_layers_enabled(&self) -> bool {
        self.smart.enabled
    }

    pub fn toggle_smart_layers(&mut self) {
        let enabled = !self.smart.enabled;
        self.set_smart_layers_enabled(enabled);
    }

    pub fn set_smart_layers_enabled(&mut self, enabled: bool) {
        self.smart.enabled = enabled;
        self.settings.smart_layers_enabled = enabled;
        self.persist_settings();
        if !enabled {
            if let Some(layer) = self.smart.active.take() {
                self.send(KeyboardCommand::SetLayer { layer, on: false });
            }
            self.smart_tracker.reset();
        }
        self.log(LogLevel::Info, LogEvent::SmartLayersToggled { enabled });
    }

    /// Open apps the person can pick from.
    pub fn running_apps(&self) -> Vec<String> {
        let mut apps = self.ports.windows.running_apps();
        apps.sort();
        apps.dedup();
        apps
    }

    pub fn add_smart_layer_binding(&mut self, app: String, layer: u8) {
        if self.layout_id().is_none() {
            self.log(LogLevel::Warning, LogEvent::SmartLayersNeedKeyboard);
            return;
        }
        let app = app.trim().to_string();
        if app.is_empty() {
            return;
        }
        if let Some(existing) = self.smart.bindings.iter_mut().find(|b| b.app == app) {
            existing.layer = layer;
        } else {
            let id = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0);
            self.smart.bindings.push(SmartLayerBinding { id, app, layer });
        }
        self.smart_tracker.reset();
        self.save_bindings();
    }

    pub fn remove_smart_layer_binding(&mut self, id: u64) {
        self.smart.bindings.retain(|b| b.id != id);
        self.smart_tracker.reset();
        self.save_bindings();
    }

    /// Every 800 ms: switch layers when the app in front changes.
    pub(crate) fn poll_smart_layers(&mut self, now: Instant) -> bool {
        if !self.smart.enabled || self.connection.is_none() || self.smart.bindings.is_empty() {
            return false;
        }
        if self.last_smart_poll.map(|t| now.duration_since(t) < POLL_INTERVAL).unwrap_or(false) {
            return false;
        }
        self.last_smart_poll = Some(now);
        let current = self.ports.windows.foreground_app().unwrap_or_default();
        let changed = current != self.smart.foreground_app;
        self.smart.foreground_app = current.clone();
        let switches = self.smart_tracker.observe(&current, &self.smart.bindings);
        for s in &switches {
            self.send(KeyboardCommand::SetLayer { layer: s.layer, on: s.on });
            self.smart.active = if s.on { Some(s.layer) } else { None };
        }
        changed || !switches.is_empty()
    }
}
