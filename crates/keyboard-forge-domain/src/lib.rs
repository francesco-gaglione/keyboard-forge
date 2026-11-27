//! Forge domain: the entities and rules of the app, free of any framework,
//! device library or file format. Everything here is plain Rust and unit
//! tested; outer layers depend on it, never the other way round.

pub mod device;
pub mod editing;
pub mod fingers;
pub mod flash;
pub mod geometry;
pub mod heatmap;
pub mod advice;
pub mod keycodes;
pub mod layers;
pub mod layout;
pub mod log;
pub mod model;
pub mod qmk_source;
pub mod source_problem;
pub mod settings;
pub mod smart_layer;
pub mod usb;

pub use device::{Device, Fingerprint, FirmwareVersion, KeyboardCommand, KeyboardEvent};
pub use flash::{FlashPhase, FlashProgress, FlashStep};
pub use fingers::{voyager_finger, Finger, Hand, KeyFinger, VOYAGER_KEYS};
pub use heatmap::{Heatmap, StrokeKey};
pub use advice::{Advice};
pub use layout::{
    Combo, FirmwareConfig, Key, KeyAction, KeyKind, KeyLabels, Layer, Layout, Macro, MacroStep, Modifier, Revision,
};
pub use log::LogLevel;
pub use model::KeyboardModel;
pub use qmk_source::{forge_mark, generate, serial_number, QmkSources};
pub use source_problem::{ProblemKind, ProblemPlace, SourceProblem};
pub use settings::{LanguagePreference, OverlayAppearance, OverlayPosition, Settings, ThemePreference};
pub use smart_layer::{LayerSwitch, SmartLayerBinding, SmartLayerTracker};
pub use usb::{FirmwareFormat, FlashProtocol, UsbId};
