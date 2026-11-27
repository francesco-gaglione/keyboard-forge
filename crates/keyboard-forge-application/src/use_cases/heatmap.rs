//! Use cases: the heatmap (count key presses per layer, per layout revision).

use std::time::Instant;

use keyboard_forge_domain::{Heatmap, LogLevel};

use crate::log::LogEvent;
use crate::app::{Forge, HEATMAP_SAVE_DELAY};

impl Forge {
    pub(crate) fn load_heatmap(&mut self, revision_id: &str, layers: usize, keys: usize) {
        let mut heatmap = self
            .ports
            .heatmaps
            .load(revision_id)
            .unwrap_or_else(|| Heatmap::new(revision_id, layers, keys));
        heatmap.resize(layers, keys);
        self.heatmap = Some(heatmap);
    }

    pub(crate) fn record_stroke(&mut self, layer: usize, index: usize) {
        let at_ms = self.ports.clock.now_millis();
        if let Some(h) = self.heatmap.as_mut() {
            if h.add_stroke(layer, index, at_ms) && self.heatmap_dirty_since.is_none() {
                self.heatmap_dirty_since = Some(Instant::now());
            }
        }
    }

    pub fn heatmap_enabled(&self) -> bool {
        self.heatmap.as_ref().map(|h| h.enabled).unwrap_or(false)
    }

    /// Turn recording on or off (saved right away).
    pub fn set_heatmap_enabled(&mut self, enabled: bool) {
        let Some(h) = self.heatmap.as_mut() else {
            self.log(LogLevel::Warning, LogEvent::HeatmapNeedsLayout);
            return;
        };
        h.enabled = enabled;
        self.heatmap_dirty_since = Some(Instant::now() - HEATMAP_SAVE_DELAY);
        self.flush_heatmap();
    }

    pub fn clear_heatmap(&mut self) {
        if let Some(h) = self.heatmap.as_mut() {
            h.clear();
            self.heatmap_dirty_since = Some(Instant::now() - HEATMAP_SAVE_DELAY);
            self.flush_heatmap();
            self.log(LogLevel::Info, LogEvent::HeatmapCleared);
        }
    }

    pub(crate) fn save_heatmap_if_due(&mut self, now: Instant) {
        if let Some(since) = self.heatmap_dirty_since {
            if now.duration_since(since) >= HEATMAP_SAVE_DELAY {
                self.flush_heatmap();
            }
        }
    }

    pub(crate) fn flush_heatmap(&mut self) {
        if self.heatmap_dirty_since.take().is_none() {
            return;
        }
        if let Some(h) = &self.heatmap {
            if let Err(e) = self.ports.heatmaps.save(h) {
                self.log(LogLevel::Error, LogEvent::HeatmapSaveFailed { error: e.to_string() });
            }
        }
    }
}
