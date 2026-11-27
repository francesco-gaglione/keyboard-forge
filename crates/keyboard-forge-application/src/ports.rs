//! Ports: what the use cases need from the outside world.
//!
//! Each trait is small and focused (one job). Infrastructure provides the
//! real implementations; tests and the demo mode provide fakes. To add a
//! feature that talks to something new, add a port here, implement it in
//! `keyboard-forge-infrastructure`, and wire it in `src/main.rs`.

use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex};

use keyboard_forge_domain::{
    Device, FlashProgress, Heatmap, KeyboardCommand, KeyboardEvent, KeyboardModel, Layout,
    OverlayAppearance, Settings, SmartLayerBinding,
};

/// Error returned by any adapter, as text for the logs and the screens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortError(pub String);

impl PortError {
    pub fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }
}

impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PortError {}

pub type PortResult<T> = Result<T, PortError>;

/// An error text may end with a command that fixes the problem, after this
/// marker; screens show it apart with a "Copy" button.
pub const FIX_COMMAND_MARKER: &str = "\n$ ";

/// Split an error text into (explanation, command to run).
pub fn split_fix_command(text: &str) -> (&str, Option<&str>) {
    match text.split_once(FIX_COMMAND_MARKER) {
        Some((why, cmd)) => (why, Some(cmd.trim())),
        None => (text, None),
    }
}

/// Lists ZSA keyboards and bootloaders currently plugged in.
pub trait DeviceScanner: Send + Sync {
    fn scan(&self) -> PortResult<Vec<Device>>;
}

/// Receives what a keyboard sends, from the adapter's own thread.
pub type KeyboardEventSink = Arc<dyn Fn(KeyboardEvent) + Send + Sync>;

/// Opens the live connection to a keyboard.
pub trait KeyboardLink: Send + Sync {
    fn open(&self, device: &Device, events: KeyboardEventSink) -> PortResult<Box<dyn KeyboardConnection>>;
}

/// An open connection to one keyboard.
pub trait KeyboardConnection: Send {
    fn send(&mut self, command: &KeyboardCommand) -> PortResult<()>;
    fn close(&mut self);
}

/// What to fetch from Oryx.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutRequest {
    pub layout_id: String,
    pub revision_id: String,
    pub geometry: String,
    pub auth_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutError {
    /// The layout is private and needs signing in with Oryx.
    Private,
    NotFound,
    Other(String),
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutError::Private => f.write_str("Your layout is private. Please sign in with Oryx to continue."),
            LayoutError::NotFound => f.write_str("This layout could not be found on Oryx."),
            LayoutError::Other(e) => f.write_str(e),
        }
    }
}

/// Fetches a layout (Oryx, possibly through a cache).
pub trait LayoutSource: Send + Sync {
    fn fetch(&self, request: &LayoutRequest) -> Result<Layout, LayoutError>;
}

/// The person signed in with Oryx.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub token: String,
    pub username: String,
}

/// Exchanges the code phrase shown on Oryx for an access token.
pub trait OryxAuth: Send + Sync {
    fn sign_in(&self, phrase: &str) -> PortResult<Account>;
}

pub trait SettingsStore: Send + Sync {
    fn load(&self) -> Settings;
    fn save(&self, settings: &Settings) -> PortResult<()>;
}

pub trait HeatmapStore: Send + Sync {
    fn load(&self, revision_id: &str) -> Option<Heatmap>;
    fn save(&self, heatmap: &Heatmap) -> PortResult<()>;
    fn clear(&self) -> PortResult<()>;
}

pub trait SmartLayerStore: Send + Sync {
    fn load(&self, layout_id: &str) -> Vec<SmartLayerBinding>;
    fn save(&self, layout_id: &str, bindings: &[SmartLayerBinding]) -> PortResult<()>;
    fn clear(&self) -> PortResult<()>;
}

pub trait AccountStore: Send + Sync {
    fn load(&self) -> Option<Account>;
    fn save(&self, account: &Account) -> PortResult<()>;
    fn clear(&self) -> PortResult<()>;
}

/// Layout drafts edited in Forge, one per layout revision.
pub trait LayoutDraftStore: Send + Sync {
    fn load(&self, revision_id: &str) -> Option<Layout>;
    fn save(&self, draft: &Layout) -> PortResult<()>;
    fn clear(&self, revision_id: &str) -> PortResult<()>;
    /// The draft last flashed from Forge for this revision: what the
    /// keyboard runs now, instead of the layout Oryx has.
    fn load_flashed(&self, revision_id: &str) -> Option<Layout>;
    /// Saves the flashed copy with the mark Forge put in the firmware's
    /// serial number (see `forge_mark`).
    fn save_flashed(&self, layout: &Layout, mark: &str) -> PortResult<()>;
    /// The mark saved with the flashed copy; `None` for copies saved
    /// before marks existed.
    fn load_flashed_mark(&self, revision_id: &str) -> Option<String>;
    fn clear_flashed(&self, revision_id: &str) -> PortResult<()>;
    /// The last layout Oryx sent for this revision: the reference that
    /// edited keys are counted against when Oryx isn't asked again.
    fn load_base(&self, revision_id: &str) -> Option<Layout>;
    fn save_base(&self, layout: &Layout) -> PortResult<()>;
}

/// One entry of the local history of layouts flashed from Forge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlashedVersion {
    pub id: String,
    /// Seconds since 1970-01-01 UTC.
    pub flashed_at: u64,
    pub title: String,
    pub layer_count: usize,
}

/// The layouts flashed from Forge, per revision (layout only, no firmware).
pub trait FlashHistoryStore: Send + Sync {
    /// Adds an entry and returns its id.
    fn add(&self, layout: &Layout, flashed_at: u64) -> PortResult<String>;
    /// Entries of a revision, most recent first.
    fn list(&self, revision_id: &str) -> Vec<FlashedVersion>;
    fn load(&self, revision_id: &str, id: &str) -> Option<Layout>;
    fn remove(&self, revision_id: &str, id: &str) -> PortResult<()>;
}

/// The current time.
pub trait Clock: Send + Sync {
    /// Seconds since 1970-01-01 UTC.
    fn now_unix(&self) -> u64;
    /// Milliseconds since 1970-01-01 UTC (used to pair key presses).
    fn now_millis(&self) -> u64 {
        self.now_unix().saturating_mul(1000)
    }
}

/// Builds firmware from a QMK keymap (the `qmk` command line).
pub trait FirmwareBuilder: Send + Sync {
    /// The builder's version, or why it can't be used here.
    fn check(&self) -> Result<String, String>;
    /// Build `sources` for `keyboard` (e.g. `zsa/voyager`) and return the
    /// firmware file. `log` receives progress lines.
    fn build(
        &self,
        keyboard: &str,
        sources: &keyboard_forge_domain::QmkSources,
        log: &mut dyn FnMut(String),
    ) -> PortResult<std::path::PathBuf>;
}

/// Writes text files the person asked for (exports).
pub trait FileWriter: Send + Sync {
    fn write_text(&self, path: &Path, text: &str) -> PortResult<()>;
}

/// Where the active-window information comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowSource {
    Hyprland,
    X11,
    #[default]
    Unsupported,
}

/// Which app is in front, and which apps are open (for smart layers).
pub trait ActiveWindowProvider: Send + Sync {
    fn source(&self) -> WindowSource;
    fn foreground_app(&self) -> Option<String>;
    fn running_apps(&self) -> Vec<String>;
}

/// Writes a firmware file to a keyboard in reset mode.
pub trait FirmwareFlasher: Send + Sync {
    fn flash(
        &self,
        device: &Device,
        firmware: &Path,
        progress: &mut dyn FnMut(FlashProgress),
    ) -> PortResult<()>;
}

/// Start the app when the person logs in.
pub trait Autostart: Send + Sync {
    fn is_enabled(&self) -> bool;
    fn set_enabled(&self, enabled: bool) -> PortResult<()>;
}

/// Hook: the local API other programs use to drive the keyboard
/// (gRPC on port 50051, compatible with ZSA's Keymapp API). Not built yet.
pub trait ApiServer: Send + Sync {
    fn start(&self, port: u16) -> PortResult<()>;
    fn stop(&self);
    fn is_running(&self) -> bool;
}

/// Hook: checking for a newer version of the app. Not built yet.
pub trait UpdateChecker: Send + Sync {
    fn latest_version(&self) -> PortResult<Option<String>>;
}

/// The layer the keyboard is on, as handed to whoever shows it
/// (status bar, overlay). Plain data, no behaviour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveLayer {
    pub index: u8,
    /// Title from the loaded layout; empty when the layout is not known (yet).
    pub name: String,
    /// Layer colour as RGB, when the layout gives one.
    pub color: Option<[u8; 3]>,
}

/// Tells the outside world which layer is active.
///
/// The core calls `publish` only when the value changed: on every layer
/// change, when the layout loads (so the name fills in) and with `None`
/// when the keyboard disconnects. Adapters swallow and log their own errors.
pub trait LayerPublisher: Send {
    fn publish(&mut self, layer: Option<&ActiveLayer>);

    /// Everything needed to draw the whole keyboard (layer, held keys, layout).
    /// Called only when something in it changed; `None` when the keyboard
    /// disconnects. Adapters that only care about the layer ignore it.
    fn publish_view(&mut self, _view: Option<&LiveView>) {}

    /// Whether the overlay is switched on (saved setting). Called with the saved value
    /// on the first pump and then on every change.
    fn publish_overlay_enabled(&mut self, _enabled: bool) {}

    /// Position, width and opacity of the overlay (saved settings). Called on the first pump
    /// and then on every change.
    fn publish_overlay_appearance(&mut self, _look: OverlayAppearance) {}
}

/// Snapshot for drawing the keyboard like the Live mode: cheap to clone
/// (the layout is shared, and replaced only when it changes).
#[derive(Debug, Clone)]
pub struct LiveView {
    pub model: KeyboardModel,
    /// Layer the keyboard is on (index into the layout).
    pub layer: usize,
    /// Oryx indices of the keys held down, ascending.
    pub pressed: Vec<usize>,
    /// The layout Live shows (loaded one, else the draft); `None` while unknown.
    pub layout: Option<Arc<Layout>>,
}

impl PartialEq for LiveView {
    fn eq(&self, other: &Self) -> bool {
        self.model == other.model
            && self.layer == other.layer
            && self.pressed == other.pressed
            && match (&self.layout, &other.layout) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}

/// Publisher that does nothing.
pub struct NoLayerPublisher;

impl LayerPublisher for NoLayerPublisher {
    fn publish(&mut self, _: Option<&ActiveLayer>) {}
}

/// Every adapter the application needs, handed over by the composition root.
#[derive(Clone)]
pub struct Ports {
    pub scanner: Arc<dyn DeviceScanner>,
    pub link: Arc<dyn KeyboardLink>,
    pub layouts: Arc<dyn LayoutSource>,
    pub auth: Arc<dyn OryxAuth>,
    pub settings: Arc<dyn SettingsStore>,
    pub heatmaps: Arc<dyn HeatmapStore>,
    pub smart_layers: Arc<dyn SmartLayerStore>,
    pub accounts: Arc<dyn AccountStore>,
    pub drafts: Arc<dyn LayoutDraftStore>,
    pub history: Arc<dyn FlashHistoryStore>,
    pub clock: Arc<dyn Clock>,
    pub files: Arc<dyn FileWriter>,
    pub builder: Arc<dyn FirmwareBuilder>,
    pub windows: Arc<dyn ActiveWindowProvider>,
    pub flasher: Arc<dyn FirmwareFlasher>,
    pub autostart: Arc<dyn Autostart>,
    pub api: Arc<dyn ApiServer>,
    pub updates: Arc<dyn UpdateChecker>,
    pub layer_publisher: Arc<Mutex<dyn LayerPublisher>>,
}
