//! Read-only view of the application state, for the presentation layer.

use keyboard_forge_domain::{Device, FirmwareVersion, FlashStep, Heatmap, Layout, SmartLayerBinding};

/// Where the layout of the connected keyboard is.
#[derive(Debug, Clone, PartialEq)]
pub enum LayoutStatus {
    /// Waiting for the keyboard to say which layout it runs.
    WaitingForFirmware,
    Loading,
    Loaded,
    /// Private layout: sign in with Oryx first.
    NeedsSignIn,
    Failed(String),
}

/// Why a build failed: the generator's structured problem, or plain text
/// (QMK's own errors, no keyboard).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildFailure {
    Generator(keyboard_forge_domain::SourceProblem),
    Text(String),
}

impl std::fmt::Display for BuildFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuildFailure::Generator(p) => write!(f, "{p}"),
            BuildFailure::Text(t) => write!(f, "{t}"),
        }
    }
}

/// The keyboard Forge is connected to.
#[derive(Debug, Clone)]
pub struct Connected {
    pub device: Device,
    pub firmware: Option<FirmwareVersion>,
    pub protocol_version: Option<u8>,
    pub current_layer: usize,
    /// One flag per key (Oryx index): is it held down right now?
    pub pressed: Vec<bool>,
    pub layout_status: LayoutStatus,
    /// When the connection was opened (for the firmware-version timeout).
    pub opened_at: std::time::Instant,
}

/// Smart layers as the screens see them.
#[derive(Debug, Clone, Default)]
pub struct SmartLayersView {
    pub enabled: bool,
    pub bindings: Vec<SmartLayerBinding>,
    /// Layer currently switched on by a smart layer, if any.
    pub active: Option<u8>,
    pub foreground_app: String,
    /// Where the foreground app is read from.
    pub window_source: crate::ports::WindowSource,
}

/// An ongoing firmware flash.
#[derive(Debug, Clone)]
pub struct FlashSession {
    pub step: FlashStep,
    /// The keyboard the person started from (to tell them which file to pick).
    pub target: Option<Device>,
    /// The bootloader we flash once it shows up.
    pub bootloader: Option<Device>,
    /// Firmware chosen in advance (built in the layout editor): flashed as
    /// soon as the bootloader shows up, without asking for a file.
    pub firmware: Option<std::path::PathBuf>,
    /// Revision the keyboard ran when the flash started, if a layout was loaded.
    pub revision: Option<String>,
    /// The draft this firmware was built from (none when flashing a file).
    pub built_from: Option<keyboard_forge_domain::Layout>,
}

/// Building firmware from the layout editor's draft.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum BuildStatus {
    #[default]
    Idle,
    Building(String),
    Failed(BuildFailure),
}

/// Everything the UI needs to draw, borrowed from the application.
pub struct Snapshot<'a> {
    pub devices: &'a [Device],
    pub connected: Option<&'a Connected>,
    pub layout: Option<&'a Layout>,
    /// The layout as edited in Forge (layout editor).
    pub draft: Option<&'a Layout>,
    pub build: &'a BuildStatus,
    pub heatmap: Option<&'a Heatmap>,
    pub smart_layers: &'a SmartLayersView,
    pub flash: Option<&'a FlashSession>,
    pub signed_in_as: Option<&'a str>,
    /// Why the last connection attempt failed, if it did.
    pub connect_error: Option<&'a crate::log::LogEvent>,
}
