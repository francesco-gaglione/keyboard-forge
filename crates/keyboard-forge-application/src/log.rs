//! Log events: what happened, with its parameters. The sentences are made
//! in the presentation layer (`log_text`), not here.
use keyboard_forge_domain::{FlashPhase, LogLevel};

/// Where the layout shown was loaded from locally.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalSource {
    FlashedFromForge,
    SavedFromOryx,
}

/// One thing worth a line in the log. Texts coming from outside (adapter
/// errors, QMK build lines, firmware output) stay `String` fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogEvent {
    /// Text from outside the core (flasher messages and errors, demo errors).
    External(String),
    Started { version: String },
    ListUsbFailed { error: String },
    NewDevice { name: String, location: String, bootloader: bool },
    DeviceDisconnected { name: String },
    AutoConnecting,
    ConnectUnknownDevice,
    DeviceOpened { name: String, location: String },
    AskFirmwareVersionFailed { error: String },
    ConnectFailed { name: String, error: String },
    DeviceClosed { name: String },
    SendFailed { command: String, error: String },
    FirmwareRuns { layout_id: String, revision_id: String },
    ProtocolVersion { version: String },
    PairingStarted,
    PairingWaitingForKey,
    PairingSucceeded,
    PairingFailed,
    ConnectionClosed,
    UnknownKeyboardEvent { id: u8 },
    FirmwareVersionTimeout,
    DropFlashedCopyFailed { error: String },
    FlashedFromOutside,
    LayoutLoadedLocal { source: LocalSource },
    KeepLocalCopyFailed { error: String },
    LayoutPrivate,
    LayoutLoadFailed { error: String },
    LayoutLoaded { title: String, layers: usize },
    SaveSignInFailed { error: String },
    SignedIn { name: String },
    AuthFailed { error: String },
    ForgetSignInFailed { error: String },
    EditNeedsLayout,
    RemoveDraftFailed { error: String },
    EditsReverted,
    SaveDraftFailed { error: String },
    SourcesExported { dir: String },
    BuildStarted { keyboard: String },
    FirmwareBuilt { file: String },
    BuildFailed { error: String },
    SmartLayersSaveFailed { error: String },
    SmartLayersToggled { enabled: bool },
    SmartLayersNeedKeyboard,
    HeatmapNeedsLayout,
    HeatmapCleared,
    HeatmapSaveFailed { error: String },
    FlashPhase(FlashPhase),
    FlashStarting { file: String, device: String },
    HistoryAddFailed { error: String },
    HistoryRemoveFailed { error: String },
    HistoryVersionMissing,
    HistoryReopened { title: String },
    RecordFlashedFailed { error: String },
    FlashComplete,
    SettingsSaveFailed { error: String },
    ApiStarted { port: u16 },
    ApiNotRunning { error: String },
    AutostartFailed { error: String },
    ClearDataFailed { error: String },
    DataCleared,
    /// The text typed for a port isn't one (UI input).
    InvalidPort { text: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    /// Seconds since the Unix epoch.
    pub timestamp: u64,
    pub level: LogLevel,
    pub event: LogEvent,
}
