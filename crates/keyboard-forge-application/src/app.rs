//! `Forge`: the application core. It owns the state, runs the use cases
//! (one module per feature in `use_cases/`) and turns what adapters report
//! from their threads into state changes, all on the caller's thread.
//!
//! The UI calls the use-case methods, and calls [`Forge::pump`] often
//! (about every 50 ms); `pump` handles incoming messages and the periodic
//! work (device scan, smart layers, saving the heatmap).

use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use keyboard_forge_domain::log::MAX_LOG_LINES;
use keyboard_forge_domain::{
    Device, Fingerprint, FlashProgress, Heatmap, KeyboardEvent, Layout, LogLevel,
    Settings, SmartLayerTracker,
};

use crate::log::{LogEntry, LogEvent};
use crate::ports::{Account, KeyboardConnection, LayoutError, Ports};
use crate::state::{Connected, FlashSession, SmartLayersView, Snapshot};

/// How often the USB bus is scanned for keyboards: the device list
/// is polled every 500 ms.
pub const SCAN_INTERVAL: Duration = Duration::from_millis(500);
/// Quiet time before heatmap counts are written to disk: saves are
/// debounced by 400 ms.
pub const HEATMAP_SAVE_DELAY: Duration = Duration::from_millis(400);
/// Auto-connect waits this long after a keyboard appears, and happens once
/// per run.
pub const AUTOCONNECT_DELAY: Duration = Duration::from_secs(1);
/// The keyboard must report its firmware version within 5 s of opening,
/// or the connection is closed.
pub const FIRMWARE_VERSION_TIMEOUT: Duration = Duration::from_secs(5);

/// Messages adapters send back from their own threads.
// A fetched layout is large, but few messages travel and they are consumed
// at once: boxing it would add noise without saving anything that matters.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Inbox {
    Keyboard(Fingerprint, KeyboardEvent),
    LayoutFetched { revision_id: String, result: Result<Layout, LayoutError> },
    FlashProgress(FlashProgress),
    FlashFinished(Result<(), String>),
    SignedIn(Result<Account, String>),
    BuildLog(String),
    FirmwareBuilt(Result<std::path::PathBuf, String>),
}

/// Things the screens may want to react to (navigation, messages).
#[derive(Debug, Clone, PartialEq)]
pub enum UiEvent {
    Connected,
    Disconnected,
    NeedsSignIn,
    SignedIn(String),
    SignInFailed(String),
    FlashFinished,
    /// Opening a keyboard failed; the text says why and how to fix it.
    ConnectFailed(LogEvent),
    /// Firmware was built from the draft; the flash screen is waiting.
    FlashStarted,
    Fatal(LogEvent),
}

pub struct Forge {
    pub(crate) ports: Ports,
    pub(crate) inbox_tx: Sender<Inbox>,
    inbox_rx: Receiver<Inbox>,
    pub(crate) devices: Vec<Device>,
    pub(crate) connected: Option<Connected>,
    pub(crate) connection: Option<Box<dyn KeyboardConnection>>,
    pub(crate) layout: Option<Layout>,
    /// Edited copy of the layout (layout editor), if editing started.
    pub(crate) draft: Option<Layout>,
    /// The draft as it was when the running build started.
    pub(crate) built_draft: Option<Layout>,
    pub(crate) build: crate::state::BuildStatus,
    pub(crate) heatmap: Option<Heatmap>,
    pub(crate) heatmap_dirty_since: Option<Instant>,
    pub(crate) smart: SmartLayersView,
    pub(crate) smart_tracker: SmartLayerTracker,
    pub(crate) last_smart_poll: Option<Instant>,
    pub(crate) settings: Settings,
    pub(crate) account: Option<Account>,
    pub(crate) connect_error: Option<LogEvent>,
    pub(crate) flash: Option<FlashSession>,
    pub(crate) logs: VecDeque<LogEntry>,
    pub(crate) ui_events: Vec<UiEvent>,
    last_scan: Option<Instant>,
    pub(crate) autoconnect_tried: bool,
    /// When an auto-connect target was first seen.
    pub(crate) autoconnect_seen: Option<Instant>,
    pub(crate) version: String,
    /// Last value handed to the layer publisher (outer None: nothing yet).
    last_layer: Option<Option<crate::ports::ActiveLayer>>,
    /// Same for the live view; `shared_layout` is the `Arc` inside it.
    last_view: Option<Option<crate::ports::LiveView>>,
    shared_layout: Option<std::sync::Arc<Layout>>,
    /// Last overlay on/off value handed to the publisher.
    last_overlay: Option<bool>,
    last_overlay_look: Option<keyboard_forge_domain::OverlayAppearance>,
}

impl Forge {
    pub fn new(ports: Ports, version: impl Into<String>) -> Self {
        let (inbox_tx, inbox_rx) = channel();
        let settings = ports.settings.load();
        let account = ports.accounts.load();
        let mut app = Self {
            smart: SmartLayersView { enabled: settings.smart_layers_enabled, window_source: ports.windows.source(), ..Default::default() },
            ports,
            inbox_tx,
            inbox_rx,
            devices: Vec::new(),
            connected: None,
            connection: None,
            layout: None,
            draft: None,
            built_draft: None,
            build: crate::state::BuildStatus::Idle,
            heatmap: None,
            heatmap_dirty_since: None,
            smart_tracker: SmartLayerTracker::default(),
            last_smart_poll: None,
            settings,
            account,
            connect_error: None,
            flash: None,
            logs: VecDeque::new(),
            ui_events: Vec::new(),
            last_scan: None,
            autoconnect_tried: false,
            autoconnect_seen: None,
            version: version.into(),
            last_layer: None,
            last_view: None,
            shared_layout: None,
            last_overlay: None,
            last_overlay_look: None,
        };
        let version = app.version.to_string();
        app.log(LogLevel::Info, LogEvent::Started { version });
        if app.settings.api_enabled {
            app.start_api();
        }
        app
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    /// Handle everything that happened since the last call.
    /// Returns true when the screens should redraw.
    pub fn pump(&mut self) -> bool {
        let now = Instant::now();
        let mut changed = false;

        while let Ok(msg) = self.inbox_rx.try_recv() {
            changed = true;
            match msg {
                Inbox::Keyboard(fp, event) => self.handle_keyboard_event(fp, event),
                Inbox::LayoutFetched { revision_id, result } => self.apply_layout(revision_id, result),
                Inbox::FlashProgress(p) => self.on_flash_progress(p),
                Inbox::FlashFinished(r) => self.on_flash_finished(r),
                Inbox::SignedIn(r) => self.on_signed_in(r),
                Inbox::BuildLog(line) => self.on_build_log(line),
                Inbox::FirmwareBuilt(r) => self.on_firmware_built(r),
            }
        }

        if self.last_scan.map(|t| now.duration_since(t) >= SCAN_INTERVAL).unwrap_or(true) {
            self.last_scan = Some(now);
            changed |= self.refresh_devices();
        }

        changed |= self.autoconnect_if_due(now);
        changed |= self.check_firmware_timeout(now);
        changed |= self.poll_smart_layers(now);
        self.save_heatmap_if_due(now);
        self.publish_overlay_look_if_changed();
        self.publish_overlay_if_changed();
        self.publish_layer_if_changed();
        self.publish_view_if_changed();
        changed
    }

    /// The layer to publish now: `None` when no keyboard is connected.
    fn active_layer(&self) -> Option<crate::ports::ActiveLayer> {
        let c = self.connected.as_ref()?;
        let layer = self.layout.as_ref().and_then(|l| l.layer(c.current_layer));
        Some(crate::ports::ActiveLayer {
            index: c.current_layer.min(u8::MAX as usize) as u8,
            name: layer.map(|l| l.title.trim().to_string()).unwrap_or_default(),
            color: layer.and_then(|l| l.color.as_deref()).and_then(parse_rgb),
        })
    }

    fn publish_overlay_look_if_changed(&mut self) {
        let now = self.settings.overlay_look;
        if self.last_overlay_look == Some(now) {
            return;
        }
        if let Ok(mut p) = self.ports.layer_publisher.lock() {
            p.publish_overlay_appearance(now);
        }
        self.last_overlay_look = Some(now);
    }

    fn publish_overlay_if_changed(&mut self) {
        let now = self.settings.overlay_enabled;
        if self.last_overlay == Some(now) {
            return;
        }
        if let Ok(mut p) = self.ports.layer_publisher.lock() {
            p.publish_overlay_enabled(now);
        }
        self.last_overlay = Some(now);
    }

    fn publish_layer_if_changed(&mut self) {
        let now = self.active_layer();
        if self.last_layer.as_ref() == Some(&now) {
            return;
        }
        if let Ok(mut p) = self.ports.layer_publisher.lock() {
            p.publish(now.as_ref());
        }
        self.last_layer = Some(now);
    }

    /// The view to publish now, with the layout Live shows (loaded, else draft).
    fn live_view(&mut self) -> Option<crate::ports::LiveView> {
        let c = self.connected.as_ref()?;
        let (model, layer) = (c.device.model, c.current_layer);
        let pressed: Vec<usize> = c.pressed.iter().enumerate().filter(|(_, p)| **p).map(|(i, _)| i).collect();
        let source = self.layout.as_ref().or(self.draft.as_ref());
        match source {
            None => self.shared_layout = None,
            Some(l) if self.shared_layout.as_deref() != Some(l) => self.shared_layout = Some(std::sync::Arc::new(l.clone())),
            Some(_) => {}
        }
        Some(crate::ports::LiveView { model, layer, pressed, layout: self.shared_layout.clone() })
    }

    fn publish_view_if_changed(&mut self) {
        let now = self.live_view();
        if self.last_view.as_ref() == Some(&now) {
            return;
        }
        if let Ok(mut p) = self.ports.layer_publisher.lock() {
            p.publish_view(now.as_ref());
        }
        self.last_view = Some(now);
    }

    /// Borrow the whole state for drawing.
    pub fn snapshot(&self) -> Snapshot<'_> {
        Snapshot {
            devices: &self.devices,
            connected: self.connected.as_ref(),
            layout: self.layout.as_ref(),
            draft: self.draft.as_ref(),
            build: &self.build,
            heatmap: self.heatmap.as_ref(),
            smart_layers: &self.smart,
            flash: self.flash.as_ref(),
            signed_in_as: self.account.as_ref().map(|a| a.username.as_str()),
            connect_error: self.connect_error.as_ref(),
        }
    }

    pub fn take_ui_events(&mut self) -> Vec<UiEvent> {
        std::mem::take(&mut self.ui_events)
    }

    pub fn logs(&self) -> impl DoubleEndedIterator<Item = &LogEntry> + ExactSizeIterator {
        self.logs.iter()
    }

    pub fn log(&mut self, level: LogLevel, event: LogEvent) {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if level == LogLevel::Fatal {
            self.ui_events.push(UiEvent::Fatal(event.clone()));
        }
        self.logs.push_back(LogEntry { timestamp, level, event });
        while self.logs.len() > MAX_LOG_LINES {
            self.logs.pop_front();
        }
    }
}

/// `#rrggbb` (or `rrggbb`) to RGB.
fn parse_rgb(hex: &str) -> Option<[u8; 3]> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}
