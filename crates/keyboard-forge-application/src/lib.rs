//! Forge application layer: the use cases and the ports they need.
//!
//! * [`ports`]: traits the outside world implements (USB, Oryx, storage...).
//! * [`Forge`]: the application core; each feature adds its methods in a
//!   module under `use_cases/` (keyboard, layout, heatmap, smart layers,
//!   settings, flashing).
//! * [`state`]: read-only views handed to the presentation layer.

mod app;
pub mod log;
pub mod ports;
pub mod state;
mod use_cases;

pub use log::{LocalSource, LogEntry, LogEvent};
pub use app::{Forge, UiEvent, HEATMAP_SAVE_DELAY, SCAN_INTERVAL};

#[cfg(test)]
mod tests;
