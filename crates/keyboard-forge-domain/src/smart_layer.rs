//! Smart layers: switch the keyboard to a layer while a given app is in front.
//!
//! Rule: every 800 ms,
//! read the foreground window; when it differs from the previous one, turn
//! off the layer bound to the previous app (if any), then turn on the layer
//! bound to the new app (if any). Nothing happens while no binding exists.

use std::time::Duration;

pub const POLL_INTERVAL: Duration = Duration::from_millis(800);

/// "When `app` is in front, turn on `layer`."
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartLayerBinding {
    pub id: u64,
    /// Window class of the app (e.g. `firefox`).
    pub app: String,
    pub layer: u8,
}

/// A layer switch the tracker asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerSwitch {
    pub layer: u8,
    pub on: bool,
}

/// Remembers the previous foreground app and decides layer switches.
#[derive(Debug, Default, Clone)]
pub struct SmartLayerTracker {
    previous_window: String,
}

impl SmartLayerTracker {
    pub fn reset(&mut self) {
        self.previous_window.clear();
    }

    pub fn previous_window(&self) -> &str {
        &self.previous_window
    }

    /// Feed the current foreground app; get the switches to send.
    pub fn observe(&mut self, current: &str, bindings: &[SmartLayerBinding]) -> Vec<LayerSwitch> {
        if bindings.is_empty() || current == self.previous_window {
            return Vec::new();
        }
        let mut out = Vec::new();
        if let Some(b) = bindings.iter().find(|b| b.app == self.previous_window) {
            out.push(LayerSwitch { layer: b.layer, on: false });
        }
        if let Some(b) = bindings.iter().find(|b| b.app == current) {
            out.push(LayerSwitch { layer: b.layer, on: true });
        }
        self.previous_window = current.to_string();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_on_and_off() {
        let bindings = vec![
            SmartLayerBinding { id: 1, app: "firefox".into(), layer: 2 },
            SmartLayerBinding { id: 2, app: "code".into(), layer: 3 },
        ];
        let mut t = SmartLayerTracker::default();
        assert_eq!(t.observe("firefox", &bindings), vec![LayerSwitch { layer: 2, on: true }]);
        assert!(t.observe("firefox", &bindings).is_empty());
        assert_eq!(
            t.observe("code", &bindings),
            vec![LayerSwitch { layer: 2, on: false }, LayerSwitch { layer: 3, on: true }]
        );
        assert_eq!(t.observe("terminal", &bindings), vec![LayerSwitch { layer: 3, on: false }]);
    }

    #[test]
    fn idle_without_bindings() {
        let mut t = SmartLayerTracker::default();
        assert!(t.observe("firefox", &[]).is_empty());
        assert_eq!(t.previous_window(), "");
    }
}
