//! Use-case tests with fake adapters: no USB, network or files involved.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use keyboard_forge_domain::usb::VENDOR_ZSA;
use keyboard_forge_domain::*;

use crate::ports::*;
use crate::state::LayoutStatus;
use crate::Forge;

#[derive(Default)]
struct Fake {
    devices: Mutex<Vec<Device>>,
    sent: Mutex<Vec<KeyboardCommand>>,
    sink: Mutex<Option<KeyboardEventSink>>,
    foreground: Mutex<String>,
    heatmaps: Mutex<Vec<Heatmap>>,
    bindings: Mutex<Vec<SmartLayerBinding>>,
    exported: Mutex<String>,
    flashed: Mutex<Option<Layout>>,
    flashed_mark: Mutex<Option<String>>,
    saved_draft: Mutex<Option<Layout>>,
    local_draft: Mutex<Option<Layout>>,
    base: Mutex<Option<Layout>>,
    fetches: Mutex<usize>,
    history: Mutex<Vec<(String, u64, Layout)>>,
    now: Mutex<u64>,
    settings: Mutex<Settings>,
    overlay_log: Mutex<Vec<bool>>,
    look_log: Mutex<Vec<keyboard_forge_domain::OverlayAppearance>>,
}

struct FakeConn(Arc<Fake>);
impl KeyboardConnection for FakeConn {
    fn send(&mut self, c: &KeyboardCommand) -> PortResult<()> {
        self.0.sent.lock().unwrap().push(c.clone());
        Ok(())
    }
    fn close(&mut self) {}
}

struct P(Arc<Fake>);
impl DeviceScanner for P {
    fn scan(&self) -> PortResult<Vec<Device>> {
        Ok(self.0.devices.lock().unwrap().clone())
    }
}
impl KeyboardLink for P {
    fn open(&self, _: &Device, events: KeyboardEventSink) -> PortResult<Box<dyn KeyboardConnection>> {
        *self.0.sink.lock().unwrap() = Some(events);
        Ok(Box::new(FakeConn(self.0.clone())))
    }
}
impl LayoutSource for P {
    fn fetch(&self, r: &LayoutRequest) -> Result<Layout, LayoutError> {
        *self.0.fetches.lock().unwrap() += 1;
        let keys = vec![Key { tap: Some(KeyAction { code: "KC_A".into(), ..Default::default() }), ..Default::default() }; 52];
        let layer = |i| Layer { title: format!("L{i}"), position: i, color: None, keys: keys.clone() };
        Ok(Layout {
            hash_id: r.layout_id.clone(),
            title: "Test".into(),
            geometry: KeyboardModel::Voyager,
            private: false,
            revision: Revision {
                hash_id: r.revision_id.clone(),
                title: String::new(),
                model: "voyager".into(),
                created_at: String::new(),
                layers: vec![layer(0), layer(1), layer(2)],
                qmk_version: String::new(),
                config: Default::default(),
                combos: Vec::new(),
                swatch: Vec::new(),
            },
        })
    }
}
impl OryxAuth for P {
    fn sign_in(&self, _: &str) -> PortResult<Account> {
        Err(PortError::new("offline"))
    }
}
impl SettingsStore for P {
    fn load(&self) -> Settings {
        self.0.settings.lock().unwrap().clone()
    }
    fn save(&self, s: &Settings) -> PortResult<()> {
        *self.0.settings.lock().unwrap() = s.clone();
        Ok(())
    }
}
impl HeatmapStore for P {
    fn load(&self, _: &str) -> Option<Heatmap> {
        None
    }
    fn save(&self, h: &Heatmap) -> PortResult<()> {
        self.0.heatmaps.lock().unwrap().push(h.clone());
        Ok(())
    }
    fn clear(&self) -> PortResult<()> {
        Ok(())
    }
}
impl SmartLayerStore for P {
    fn load(&self, _: &str) -> Vec<SmartLayerBinding> {
        self.0.bindings.lock().unwrap().clone()
    }
    fn save(&self, _: &str, b: &[SmartLayerBinding]) -> PortResult<()> {
        *self.0.bindings.lock().unwrap() = b.to_vec();
        Ok(())
    }
    fn clear(&self) -> PortResult<()> {
        Ok(())
    }
}
impl AccountStore for P {
    fn load(&self) -> Option<Account> {
        None
    }
    fn save(&self, _: &Account) -> PortResult<()> {
        Ok(())
    }
    fn clear(&self) -> PortResult<()> {
        Ok(())
    }
}
impl LayoutDraftStore for P {
    fn load(&self, _: &str) -> Option<Layout> {
        self.0.local_draft.lock().unwrap().clone()
    }
    fn save(&self, layout: &Layout) -> PortResult<()> {
        *self.0.saved_draft.lock().unwrap() = Some(layout.clone());
        Ok(())
    }
    fn clear(&self, _: &str) -> PortResult<()> {
        Ok(())
    }
    fn load_flashed(&self, _: &str) -> Option<Layout> {
        self.0.flashed.lock().unwrap().clone()
    }
    fn save_flashed(&self, layout: &Layout, mark: &str) -> PortResult<()> {
        *self.0.flashed.lock().unwrap() = Some(layout.clone());
        *self.0.flashed_mark.lock().unwrap() = Some(mark.to_string());
        Ok(())
    }
    fn load_flashed_mark(&self, _: &str) -> Option<String> {
        self.0.flashed_mark.lock().unwrap().clone()
    }
    fn clear_flashed(&self, _: &str) -> PortResult<()> {
        *self.0.flashed.lock().unwrap() = None;
        *self.0.flashed_mark.lock().unwrap() = None;
        Ok(())
    }
    fn load_base(&self, _: &str) -> Option<Layout> {
        self.0.base.lock().unwrap().clone()
    }
    fn save_base(&self, layout: &Layout) -> PortResult<()> {
        *self.0.base.lock().unwrap() = Some(layout.clone());
        Ok(())
    }
}
impl FlashHistoryStore for P {
    fn add(&self, layout: &Layout, flashed_at: u64) -> PortResult<String> {
        let mut h = self.0.history.lock().unwrap();
        let id = format!("v{}", h.len() + 1000);
        h.push((id.clone(), flashed_at, layout.clone()));
        Ok(id)
    }
    fn list(&self, _: &str) -> Vec<FlashedVersion> {
        let mut v: Vec<FlashedVersion> = self
            .0
            .history
            .lock()
            .unwrap()
            .iter()
            .map(|(id, at, l)| FlashedVersion {
                id: id.clone(),
                flashed_at: *at,
                title: l.title.clone(),
                layer_count: l.revision.layers.len(),
            })
            .collect();
        v.sort_by(|a, b| (b.flashed_at, &b.id).cmp(&(a.flashed_at, &a.id)));
        v
    }
    fn load(&self, _: &str, id: &str) -> Option<Layout> {
        self.0.history.lock().unwrap().iter().find(|(i, _, _)| i == id).map(|(_, _, l)| l.clone())
    }
    fn remove(&self, _: &str, id: &str) -> PortResult<()> {
        self.0.history.lock().unwrap().retain(|(i, _, _)| i != id);
        Ok(())
    }
}
impl Clock for P {
    fn now_unix(&self) -> u64 {
        let mut n = self.0.now.lock().unwrap();
        *n += 10;
        *n
    }
}
impl FirmwareBuilder for P {
    fn check(&self) -> Result<String, String> {
        Ok("fake".into())
    }
    fn build(&self, kb: &str, sources: &keyboard_forge_domain::QmkSources, log: &mut dyn FnMut(String)) -> PortResult<std::path::PathBuf> {
        log(format!("building {kb}"));
        assert!(sources.keymap_c.contains("keymaps"));
        Ok("built.bin".into())
    }
}
impl FileWriter for P {
    fn write_text(&self, _: &Path, text: &str) -> PortResult<()> {
        self.0.exported.lock().unwrap().push_str(text);
        Ok(())
    }
}
impl ActiveWindowProvider for P {
    fn source(&self) -> WindowSource {
        WindowSource::X11
    }
    fn foreground_app(&self) -> Option<String> {
        Some(self.0.foreground.lock().unwrap().clone())
    }
    fn running_apps(&self) -> Vec<String> {
        vec!["firefox".into(), "code".into()]
    }
}
impl FirmwareFlasher for P {
    fn flash(&self, _: &Device, _: &Path, progress: &mut dyn FnMut(FlashProgress)) -> PortResult<()> {
        progress(FlashProgress { done: 1, total: 2, phase: FlashPhase::Rebooting });
        Ok(())
    }
}
impl Autostart for P {
    fn is_enabled(&self) -> bool {
        false
    }
    fn set_enabled(&self, _: bool) -> PortResult<()> {
        Ok(())
    }
}
impl ApiServer for P {
    fn start(&self, _: u16) -> PortResult<()> {
        Err(PortError::new("not built"))
    }
    fn stop(&self) {}
    fn is_running(&self) -> bool {
        false
    }
}
impl UpdateChecker for P {
    fn latest_version(&self) -> PortResult<Option<String>> {
        Ok(None)
    }
}

type LayerLog = Arc<Mutex<Vec<Option<ActiveLayer>>>>;

type ViewLog = Arc<Mutex<Vec<Option<LiveView>>>>;

struct Recorder(LayerLog, ViewLog, Arc<Fake>);
impl LayerPublisher for Recorder {
    fn publish(&mut self, layer: Option<&ActiveLayer>) {
        self.0.lock().unwrap().push(layer.cloned());
    }
    fn publish_view(&mut self, view: Option<&LiveView>) {
        self.1.lock().unwrap().push(view.cloned());
    }
    fn publish_overlay_enabled(&mut self, enabled: bool) {
        self.2.overlay_log.lock().unwrap().push(enabled);
    }
    fn publish_overlay_appearance(&mut self, look: keyboard_forge_domain::OverlayAppearance) {
        self.2.look_log.lock().unwrap().push(look);
    }
}

fn setup() -> (Arc<Fake>, Forge) {
    let (fake, app, _) = setup_recorded();
    (fake, app)
}

fn setup_recorded() -> (Arc<Fake>, Forge, LayerLog) {
    let (fake, app, log, _) = setup_views();
    (fake, app, log)
}

fn setup_views() -> (Arc<Fake>, Forge, LayerLog, ViewLog) {
    setup_with(Fake::default())
}

fn setup_with(fake: Fake) -> (Arc<Fake>, Forge, LayerLog, ViewLog) {
    let views: ViewLog = Arc::new(Mutex::new(Vec::new()));
    let fake = Arc::new(fake);
    let p = Arc::new(P(fake.clone()));
    let log = Arc::new(Mutex::new(Vec::new()));
    let ports = Ports {
        scanner: p.clone(),
        link: p.clone(),
        layouts: p.clone(),
        auth: p.clone(),
        settings: p.clone(),
        heatmaps: p.clone(),
        smart_layers: p.clone(),
        accounts: p.clone(),
        drafts: p.clone(),
        history: p.clone(),
        clock: p.clone(),
        files: p.clone(),
        builder: p.clone(),
        windows: p.clone(),
        flasher: p.clone(),
        autostart: p.clone(),
        api: p.clone(),
        updates: p,
        layer_publisher: Arc::new(Mutex::new(Recorder(log.clone(), views.clone(), fake.clone()))),
    };
    (fake, Forge::new(ports, "test"), log, views)
}

fn voyager() -> Device {
    Device::from_usb(Fingerprint(7), UsbId::new(VENDOR_ZSA, 0x1977), "usb 1-2")
}

fn emit(fake: &Fake, ev: KeyboardEvent) {
    let sink = fake.sink.lock().unwrap().clone().unwrap();
    sink(ev);
}

fn pump_until(app: &mut Forge, cond: impl Fn(&Forge) -> bool) {
    let start = Instant::now();
    while !cond(app) && start.elapsed() < Duration::from_secs(2) {
        app.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn connect_loads_layout_and_counts_keys() {
    let (fake, mut app) = setup();
    fake.devices.lock().unwrap().push(voyager());
    app.pump();
    assert_eq!(app.snapshot().devices.len(), 1);
    assert!(app.connect(Fingerprint(7)));
    assert_eq!(fake.sent.lock().unwrap()[0], KeyboardCommand::RequestFirmwareVersion);

    emit(&fake, KeyboardEvent::FirmwareVersion(FirmwareVersion::parse("abc/rev1").unwrap()));
    pump_until(&mut app, |a| a.snapshot().layout.is_some());
    {
        let sent = fake.sent.lock().unwrap();
        assert_eq!(sent[1], KeyboardCommand::StartPairing);
        assert_eq!(sent[2], KeyboardCommand::RequestProtocolVersion);
    }
    let snap = app.snapshot();
    assert_eq!(snap.connected.unwrap().layout_status, LayoutStatus::Loaded);
    assert_eq!(snap.layout.unwrap().layer_count(), 3);

    app.set_heatmap_enabled(true);
    emit(&fake, KeyboardEvent::LayerChanged(1));
    emit(&fake, KeyboardEvent::Key { column: 1, row: 0, pressed: true });
    app.pump();
    let snap = app.snapshot();
    assert!(snap.connected.unwrap().pressed[0]);
    assert_eq!(snap.heatmap.unwrap().count(1, 0), 1);
}

#[test]
fn pairing_is_echoed() {
    let (fake, mut app) = setup();
    fake.devices.lock().unwrap().push(voyager());
    app.pump();
    app.connect(Fingerprint(7));
    emit(&fake, KeyboardEvent::PairingInput([1, 2, 3, 4, 5, 6]));
    app.pump();
    assert!(fake.sent.lock().unwrap().contains(&KeyboardCommand::ValidatePairing([1, 2, 3, 4, 5, 6])));
}

#[test]
fn unplugging_disconnects() {
    let (fake, mut app) = setup();
    fake.devices.lock().unwrap().push(voyager());
    app.pump();
    app.connect(Fingerprint(7));
    fake.devices.lock().unwrap().clear();
    std::thread::sleep(crate::SCAN_INTERVAL);
    app.pump();
    assert!(app.snapshot().connected.is_none());
}

#[test]
fn flash_waits_for_bootloader_then_flashes() {
    let (fake, mut app) = setup();
    app.start_flash(Some(voyager()));
    assert_eq!(app.snapshot().flash.unwrap().step, FlashStep::WaitingForBootloader);
    fake.devices.lock().unwrap().push(Device::from_usb(Fingerprint(9), UsbId::new(0x0483, 0xDF11), "usb 1-2"));
    app.pump();
    assert_eq!(app.snapshot().flash.unwrap().step, FlashStep::SelectFirmware);
    app.flash_firmware("layout.hex".into());
    assert!(matches!(app.snapshot().flash.unwrap().step, FlashStep::Failed(_)));
    app.start_flash(None);
    app.pump();
    app.flash_firmware("layout.bin".into());
    pump_until(&mut app, |a| a.snapshot().flash.map(|f| f.step == FlashStep::Complete).unwrap_or(false));
    assert_eq!(app.snapshot().flash.unwrap().step, FlashStep::Complete);
}

#[test]
fn edits_layout_and_exports_qmk() {
    use keyboard_forge_domain::editing::{KeyChoice, KeyEdit};
    let (fake, mut app) = setup();
    fake.devices.lock().unwrap().push(voyager());
    app.pump();
    app.connect(Fingerprint(7));
    emit(&fake, KeyboardEvent::FirmwareVersion(FirmwareVersion::parse("abc/rev1").unwrap()));
    pump_until(&mut app, |a| a.snapshot().layout.is_some());
    assert!(app.start_editing());
    app.edit_key(0, 0, KeyEdit::SetTap(KeyChoice::Code("KC_ESCAPE".into())));
    assert_eq!(app.edited_keys(), vec![(0, 0)]);
    assert!(app.can_export_qmk());
    app.export_qmk_sources("out".into()).unwrap();
    let text = fake.exported.lock().unwrap().clone();
    assert!(text.contains("keymaps") && text.contains("zsa/oryx"));
    app.revert_key(0, 0);
    assert!(app.edited_keys().is_empty());
}

#[test]
fn combos_are_edited_and_counted() {
    use keyboard_forge_domain::{Combo, KeyAction};
    let (fake, mut app) = setup();
    fake.devices.lock().unwrap().push(voyager());
    app.pump();
    app.connect(Fingerprint(7));
    emit(&fake, KeyboardEvent::FirmwareVersion(FirmwareVersion::parse("abc/rev1").unwrap()));
    pump_until(&mut app, |a| a.snapshot().layout.is_some());
    assert_eq!(app.edited_count(), 0);
    let combo = |keys: &[usize], code: &str| Combo {
        key_indices: keys.to_vec(),
        trigger: Some(KeyAction { code: code.into(), ..Default::default() }),
        ..Default::default()
    };
    app.add_combo(combo(&[1, 2], "KC_A"));
    app.add_combo(combo(&[3, 4], "KC_B"));
    assert_eq!(app.edited_count(), 2);
    app.replace_combo(0, combo(&[1, 2], "KC_C"));
    app.replace_combo(9, combo(&[1, 2], "KC_C"));
    assert_eq!(app.edited_count(), 2);
    app.remove_combo(0);
    app.remove_combo(5);
    assert_eq!(app.edited_count(), 1);
    app.remove_combo(0);
    assert_eq!(app.edited_count(), 0);
}

#[test]
fn layer_colors_and_settings_are_edited_and_counted() {
    let (fake, mut app) = setup();
    fake.devices.lock().unwrap().push(voyager());
    app.pump();
    app.connect(Fingerprint(7));
    emit(&fake, KeyboardEvent::FirmwareVersion(FirmwareVersion::parse("abc/rev1").unwrap()));
    pump_until(&mut app, |a| a.snapshot().layout.is_some());
    assert_eq!(app.edited_count(), 0);
    app.set_layer_color(0, Some(" #ABC ".into()));
    assert_eq!(app.edited_count(), 1);
    let saved = fake.saved_draft.lock().unwrap().clone().unwrap();
    assert_eq!(saved.revision.layers[0].color.as_deref(), Some("#aabbcc"));
    app.set_layer_color(0, Some("red".into()));
    app.set_layer_color(99, Some("#fff".into()));
    assert_eq!(app.edited_count(), 1);
    let mut config = app.snapshot().layout.unwrap().revision.config.clone();
    config.rgb_timeout = 999;
    config.rgb_bri_step = 0;
    config.autoshift_timeout = 9999;
    app.set_firmware_config(config);
    assert_eq!(app.edited_count(), 2);
    let saved = fake.saved_draft.lock().unwrap().clone().unwrap().revision.config;
    assert_eq!((saved.rgb_timeout, saved.rgb_bri_step, saved.autoshift_timeout), (60, 1, 500));
    app.revert_all_edits();
    assert_eq!(app.edited_count(), 0);
}

#[test]
fn builds_then_flashes_when_reset() {
    let (fake, mut app) = setup();
    fake.devices.lock().unwrap().push(voyager());
    app.pump();
    app.connect(Fingerprint(7));
    emit(&fake, KeyboardEvent::FirmwareVersion(FirmwareVersion::parse("abc/rev1").unwrap()));
    pump_until(&mut app, |a| a.snapshot().layout.is_some());
    app.start_editing();
    app.edit_key(0, 0, keyboard_forge_domain::editing::KeyEdit::SetTap(keyboard_forge_domain::editing::KeyChoice::Code("KC_ESCAPE".into())));
    app.build_and_flash();
    pump_until(&mut app, |a| a.snapshot().flash.is_some());
    assert_eq!(app.snapshot().flash.unwrap().step, FlashStep::WaitingForBootloader);
    // The person presses reset: the bootloader appears, flashing starts by itself.
    fake.devices.lock().unwrap().clear();
    fake.devices.lock().unwrap().push(Device::from_usb(Fingerprint(9), UsbId::new(VENDOR_ZSA, 0x0791), "usb 1-2"));
    std::thread::sleep(crate::SCAN_INTERVAL);
    pump_until(&mut app, |a| a.snapshot().flash.map(|f| f.step == FlashStep::Complete).unwrap_or(false));
    assert_eq!(app.snapshot().flash.unwrap().step, FlashStep::Complete);
    // The keyboard comes back: what it runs now is the flashed draft.
    fake.devices.lock().unwrap().clear();
    fake.devices.lock().unwrap().push(voyager());
    app.cancel_flash();
    std::thread::sleep(crate::SCAN_INTERVAL);
    app.pump();
    app.connect(Fingerprint(7));
    let mark = fake.flashed_mark.lock().unwrap().clone().expect("mark saved with the flashed copy");
    emit(&fake, KeyboardEvent::FirmwareVersion(FirmwareVersion::parse(&format!("abc/rev1/f{mark}")).unwrap()));
    pump_until(&mut app, |a| a.snapshot().layout.is_some());
    let tap = app.snapshot().layout.unwrap().revision.layers[0].keys[0].tap.clone().unwrap();
    assert_eq!(tap.code, "KC_ESCAPE");
    app.start_editing();
    assert!(app.edited_keys().is_empty());
}


#[test]
fn layers_are_added_renamed_moved_removed_and_counted() {
    use keyboard_forge_domain::layers::{LayerError, LayerUse};
    let (fake, mut app) = setup();
    fake.devices.lock().unwrap().push(voyager());
    app.pump();
    app.connect(Fingerprint(7));
    emit(&fake, KeyboardEvent::FirmwareVersion(FirmwareVersion::parse("abc/rev1").unwrap()));
    pump_until(&mut app, |a| a.snapshot().layout.is_some());
    assert_eq!(app.edited_count(), 0);

    app.add_layer("  Nuovo ").unwrap();
    // One setting for the added layer; its keys don't count.
    assert_eq!(app.edited_count(), 1);
    let saved = fake.saved_draft.lock().unwrap().clone().unwrap();
    assert_eq!(saved.revision.layers.len(), 4);
    assert_eq!(saved.revision.layers[3].title, "Nuovo");

    app.rename_layer(1, "Num").unwrap();
    assert_eq!(app.edited_count(), 2);
    let counts = app.change_counts();
    assert_eq!((counts.keys, counts.combos, counts.layers, counts.settings), (0, 0, 2, 0));
    assert_eq!(counts.total(), app.edited_count());
    assert_eq!(app.rename_layer(9, "x"), Err(LayerError::Missing));

    // A reorder shows as changed keys (the layers differ by index).
    app.move_layer(3, 1).unwrap();
    assert!(app.edited_count() > 2);

    // Refused while a key points at it; the draft stays as it was.
    app.edit_key(0, 0, keyboard_forge_domain::editing::KeyEdit::SetTap(
        keyboard_forge_domain::editing::KeyChoice::Layer { code: "MO".into(), layer: 1 },
    ));
    assert_eq!(app.remove_layer(1), Err(LayerError::InUse(vec![LayerUse::Key { layer: 0, index: 0 }])));
    assert_eq!(fake.saved_draft.lock().unwrap().clone().unwrap().revision.layers.len(), 4);

    app.revert_all_edits();
    assert_eq!(app.edited_count(), 0);
    app.remove_layer(2).unwrap();
    assert_eq!(app.edited_count(), 1);
    assert_eq!(fake.saved_draft.lock().unwrap().clone().unwrap().revision.layers.len(), 2);
}

fn local_layout(title: &str) -> Layout {
    let (fake, mut app) = setup();
    fake.devices.lock().unwrap().push(voyager());
    app.pump();
    app.connect(Fingerprint(7));
    emit(&fake, KeyboardEvent::FirmwareVersion(FirmwareVersion::parse("abc/rev1").unwrap()));
    pump_until(&mut app, |a| a.snapshot().layout.is_some());
    let mut l = (*app.snapshot().layout.unwrap()).clone();
    l.title = title.into();
    l
}

fn connect_with(fake: &Arc<Fake>, app: &mut Forge) {
    connect_with_serial(fake, app, "abc/rev1");
}

fn connect_with_serial(fake: &Arc<Fake>, app: &mut Forge, serial: &str) {
    fake.devices.lock().unwrap().push(voyager());
    app.pump();
    app.connect(Fingerprint(7));
    emit(fake, KeyboardEvent::FirmwareVersion(FirmwareVersion::parse(serial).unwrap()));
    pump_until(app, |a| a.snapshot().layout.is_some());
}

#[test]
fn flashed_copy_is_used_without_asking_oryx() {
    let local = local_layout("Flashed");
    let (fake, mut app) = setup();
    *fake.flashed.lock().unwrap() = Some(local);
    connect_with(&fake, &mut app);
    assert_eq!(*fake.fetches.lock().unwrap(), 0);
    let snap = app.snapshot();
    assert_eq!(snap.layout.unwrap().title, "Flashed");
    assert_eq!(snap.connected.unwrap().layout_status, LayoutStatus::Loaded);
}

#[test]
fn flashed_copy_with_the_keyboards_mark_is_shown() {
    let (fake, mut app) = setup();
    *fake.flashed.lock().unwrap() = Some(local_layout("Flashed"));
    *fake.flashed_mark.lock().unwrap() = Some("0a1b2c3d".into());
    connect_with_serial(&fake, &mut app, "abc/rev1/f0a1b2c3d");
    assert_eq!(*fake.fetches.lock().unwrap(), 0);
    assert_eq!(app.snapshot().layout.unwrap().title, "Flashed");
    assert!(fake.flashed.lock().unwrap().is_some());
}

#[test]
fn flashed_copy_is_dropped_when_the_keyboard_has_no_or_another_mark() {
    for serial in ["abc/rev1", "abc/rev1/f11111111"] {
        let (fake, mut app) = setup();
        *fake.flashed.lock().unwrap() = Some(local_layout("Flashed"));
        *fake.flashed_mark.lock().unwrap() = Some("0a1b2c3d".into());
        *fake.base.lock().unwrap() = Some(local_layout("Base"));
        connect_with_serial(&fake, &mut app, serial);
        assert_eq!(app.snapshot().layout.unwrap().title, "Base", "{serial}");
        assert!(fake.flashed.lock().unwrap().is_none(), "{serial}");
        assert!(app.logs().any(|e| matches!(e.event, crate::LogEvent::FlashedFromOutside)), "{serial}");
    }
}

#[test]
fn flashed_copy_without_mark_keeps_todays_behavior() {
    let (fake, mut app) = setup();
    *fake.flashed.lock().unwrap() = Some(local_layout("Flashed"));
    connect_with_serial(&fake, &mut app, "abc/rev1");
    assert_eq!(app.snapshot().layout.unwrap().title, "Flashed");
    assert!(fake.flashed.lock().unwrap().is_some());
}

#[test]
fn oryx_copy_with_draft_is_used_without_asking_oryx_and_keeps_edits_counted() {
    let base = local_layout("Base");
    let mut draft = base.clone();
    draft.revision.layers[0].keys[0].tap = Some(KeyAction { code: "KC_B".into(), ..Default::default() });
    let (fake, mut app) = setup();
    *fake.base.lock().unwrap() = Some(base);
    *fake.local_draft.lock().unwrap() = Some(draft);
    connect_with(&fake, &mut app);
    assert_eq!(*fake.fetches.lock().unwrap(), 0);
    assert_eq!(app.snapshot().layout.unwrap().title, "Base");
    assert!(app.start_editing());
    assert_eq!(app.edited_keys(), vec![(0, 0)]);
}

#[test]
fn nothing_local_asks_oryx_and_saves_a_copy() {
    let (fake, mut app) = setup();
    connect_with(&fake, &mut app);
    assert_eq!(*fake.fetches.lock().unwrap(), 1);
    assert_eq!(app.snapshot().layout.unwrap().title, "Test");
    assert_eq!(fake.base.lock().unwrap().as_ref().unwrap().title, "Test");
}

/// Connects, edits one key and flashes the draft; returns when it's done.
fn flash_draft(fake: &Arc<Fake>, app: &mut Forge, code: &str) {
    if app.snapshot().layout.is_none() && app.snapshot().connected.is_none() {
        fake.devices.lock().unwrap().push(voyager());
        app.pump();
        app.connect(Fingerprint(7));
        emit(fake, KeyboardEvent::FirmwareVersion(FirmwareVersion::parse("abc/rev1").unwrap()));
        pump_until(app, |a| a.snapshot().layout.is_some());
    }
    app.edit_key(0, 0, keyboard_forge_domain::editing::KeyEdit::SetTap(keyboard_forge_domain::editing::KeyChoice::Code(code.into())));
    app.build_and_flash();
    pump_until(app, |a| a.snapshot().flash.is_some());
    fake.devices.lock().unwrap().clear();
    fake.devices.lock().unwrap().push(Device::from_usb(Fingerprint(9), UsbId::new(VENDOR_ZSA, 0x0791), "usb 1-2"));
    std::thread::sleep(crate::SCAN_INTERVAL);
    pump_until(app, |a| a.snapshot().flash.map(|f| f.step == FlashStep::Complete).unwrap_or(false));
    fake.devices.lock().unwrap().clear();
    fake.devices.lock().unwrap().push(voyager());
    app.cancel_flash();
    // The keyboard comes back.
    std::thread::sleep(crate::SCAN_INTERVAL);
    app.pump();
    app.connect(Fingerprint(7));
    emit(fake, KeyboardEvent::FirmwareVersion(FirmwareVersion::parse("abc/rev1").unwrap()));
    pump_until(app, |a| a.snapshot().layout.is_some());
}

#[test]
fn flash_from_draft_adds_history_but_a_file_does_not() {
    let (fake, mut app) = setup();
    flash_draft(&fake, &mut app, "KC_ESCAPE");
    assert_eq!(fake.history.lock().unwrap().len(), 1);
    assert_eq!(app.flash_history().len(), 1);
    // A file picked by hand adds nothing.
    app.start_flash(None);
    app.flash_firmware("other.bin".into());
    pump_until(&mut app, |a| a.snapshot().flash.map(|f| f.step == FlashStep::Complete).unwrap_or(false));
    assert_eq!(fake.history.lock().unwrap().len(), 1);
}

#[test]
fn history_is_most_recent_first_and_reopening_edits_the_draft() {
    let (fake, mut app) = setup();
    flash_draft(&fake, &mut app, "KC_ESCAPE");
    flash_draft(&fake, &mut app, "KC_B");
    let list = app.flash_history();
    assert_eq!(list.len(), 2);
    assert!(list[0].flashed_at > list[1].flashed_at);
    assert_eq!(list[0].layer_count, app.snapshot().layout.unwrap().revision.layers.len());
    // Back to the older version: key (0,0) is KC_ESCAPE, the keyboard has KC_B.
    app.reopen_version(&list[1].id);
    let draft_tap = app.snapshot().draft.unwrap().revision.layers[0].keys[0].tap.clone().unwrap().code;
    assert_eq!(draft_tap, "KC_ESCAPE");
    assert_eq!(app.edited_keys(), vec![(0, 0)]);
    let saved = fake.saved_draft.lock().unwrap().clone().unwrap();
    assert_eq!(saved.revision.layers[0].keys[0].tap.clone().unwrap().code, "KC_ESCAPE");
}

#[test]
fn history_keeps_at_most_fifty_versions() {
    let (fake, mut app) = setup();
    flash_draft(&fake, &mut app, "KC_A");
    for i in 0..55u64 {
        let l = fake.history.lock().unwrap()[0].2.clone();
        fake.history.lock().unwrap().push((format!("old{i}"), 1, l));
    }
    flash_draft(&fake, &mut app, "KC_B");
    let list = app.flash_history();
    assert_eq!(list.len(), crate::use_cases::flashing::MAX_HISTORY);
    // The newest survives.
    assert!(list[0].flashed_at > 1);
}

#[test]
fn layer_is_published_once_per_change_with_layout_name() {
    let (fake, mut app, log) = setup_recorded();
    fake.devices.lock().unwrap().push(voyager());
    app.pump();
    assert!(app.connect(Fingerprint(7)));
    app.pump();
    // Connected, layout not loaded yet: layer 0 without a name.
    assert_eq!(log.lock().unwrap().last().unwrap(), &Some(ActiveLayer { index: 0, name: String::new(), color: None }));

    emit(&fake, KeyboardEvent::FirmwareVersion(FirmwareVersion::parse("abc/rev1").unwrap()));
    pump_until(&mut app, |a| a.snapshot().layout.is_some());
    app.pump();
    // The layout loaded: the name is filled in.
    assert_eq!(log.lock().unwrap().last().unwrap().as_ref().unwrap().name, "L0");

    emit(&fake, KeyboardEvent::LayerChanged(1));
    app.pump();
    let n = log.lock().unwrap().len();
    assert_eq!(log.lock().unwrap().last().unwrap(), &Some(ActiveLayer { index: 1, name: "L1".into(), color: None }));

    // Same layer again and idle pumps: nothing new.
    emit(&fake, KeyboardEvent::LayerChanged(1));
    app.pump();
    app.pump();
    assert_eq!(log.lock().unwrap().len(), n);

    emit(&fake, KeyboardEvent::Closed);
    app.pump();
    assert_eq!(log.lock().unwrap().last().unwrap(), &None);
}

#[test]
fn live_view_is_published_on_change_without_duplicates() {
    let (fake, mut app, _, views) = setup_views();
    fake.devices.lock().unwrap().push(voyager());
    app.pump();
    assert!(app.connect(Fingerprint(7)));
    app.pump();
    let first = views.lock().unwrap().last().unwrap().clone().unwrap();
    assert!(first.pressed.is_empty() && first.layout.is_none());

    emit(&fake, KeyboardEvent::FirmwareVersion(FirmwareVersion::parse("abc/rev1").unwrap()));
    pump_until(&mut app, |a| a.snapshot().layout.is_some());
    app.pump();
    let loaded = views.lock().unwrap().last().unwrap().clone().unwrap();
    let layout = loaded.layout.clone().expect("layout shared");
    assert_eq!(layout.layer_count(), 3);

    emit(&fake, KeyboardEvent::Key { column: 1, row: 0, pressed: true });
    app.pump();
    let n = views.lock().unwrap().len();
    let held = views.lock().unwrap().last().unwrap().clone().unwrap();
    assert_eq!(held.pressed, vec![0]);
    // The same Arc: the layout is not cloned on every key.
    assert!(Arc::ptr_eq(held.layout.as_ref().unwrap(), &layout));

    // Idle pumps and a repeated state publish nothing.
    app.pump();
    app.pump();
    assert_eq!(views.lock().unwrap().len(), n);

    emit(&fake, KeyboardEvent::Key { column: 1, row: 0, pressed: false });
    emit(&fake, KeyboardEvent::LayerChanged(2));
    app.pump();
    let last = views.lock().unwrap().last().unwrap().clone().unwrap();
    assert!(last.pressed.is_empty());
    assert_eq!(last.layer, 2);

    emit(&fake, KeyboardEvent::Closed);
    app.pump();
    assert_eq!(views.lock().unwrap().last().unwrap(), &None);
}

#[test]
fn overlay_is_off_by_default_and_the_publisher_hears_it_once() {
    let (fake, mut app) = setup();
    app.pump();
    app.pump();
    assert_eq!(*fake.overlay_log.lock().unwrap(), vec![false]);
}

#[test]
fn overlay_look_is_published_at_start_and_on_change_only() {
    use keyboard_forge_domain::{OverlayAppearance, OverlayPosition};
    let (fake, mut app) = setup();
    app.pump();
    app.pump();
    let start = OverlayAppearance::default();
    assert_eq!(*fake.look_log.lock().unwrap(), vec![start]);
    let moved = OverlayAppearance { position: OverlayPosition::TopRight, width_percent: 40, opacity_percent: 70 };
    app.set_overlay_appearance(moved);
    app.set_overlay_appearance(moved);
    app.pump();
    assert_eq!(*fake.look_log.lock().unwrap(), vec![start, moved]);
    assert_eq!(fake.settings.lock().unwrap().overlay_look, moved);
}

#[test]
fn overlay_look_is_clamped_before_saving() {
    use keyboard_forge_domain::{OverlayAppearance, OverlayPosition};
    let (fake, mut app) = setup();
    app.set_overlay_appearance(OverlayAppearance { position: OverlayPosition::Center, width_percent: 250, opacity_percent: 1 });
    app.pump();
    let saved = fake.settings.lock().unwrap().overlay_look;
    assert_eq!((saved.width_percent, saved.opacity_percent), (60, 40));
    assert_eq!(fake.look_log.lock().unwrap().last().copied(), Some(saved));
}

#[test]
fn saved_overlay_setting_is_published_at_start() {
    let (fake, mut app, _, _) = setup_with(Fake { settings: Mutex::new(Settings { overlay_enabled: true, ..Settings::default() }), ..Fake::default() });
    app.pump();
    assert_eq!(*fake.overlay_log.lock().unwrap(), vec![true]);
}

#[test]
fn toggling_the_overlay_saves_and_publishes() {
    let (fake, mut app) = setup();
    app.pump();
    app.toggle_overlay();
    app.pump();
    assert!(fake.settings.lock().unwrap().overlay_enabled);
    app.toggle_overlay();
    app.pump();
    assert!(!fake.settings.lock().unwrap().overlay_enabled);
    app.set_overlay(false);
    app.pump();
    assert_eq!(*fake.overlay_log.lock().unwrap(), vec![false, true, false]);
}

#[test]
fn overlay_event_from_the_keyboard_toggles_the_overlay() {
    let (fake, mut app) = setup();
    fake.devices.lock().unwrap().push(voyager());
    app.pump();
    assert!(app.connect(Fingerprint(7)));
    emit(&fake, KeyboardEvent::OverlayToggle);
    pump_until(&mut app, |_| fake.settings.lock().unwrap().overlay_enabled);
    assert!(fake.settings.lock().unwrap().overlay_enabled);
    emit(&fake, KeyboardEvent::OverlayToggle);
    pump_until(&mut app, |_| !fake.settings.lock().unwrap().overlay_enabled);
    assert!(!fake.settings.lock().unwrap().overlay_enabled);
}

#[test]
fn overlay_control_lines_map_to_use_cases() {
    let (fake, mut app) = setup();
    assert!(app.overlay_command("overlay show"));
    assert!(fake.settings.lock().unwrap().overlay_enabled);
    assert!(app.overlay_command("overlay toggle"));
    assert!(!fake.settings.lock().unwrap().overlay_enabled);
    assert!(app.overlay_command("overlay hide"));
    assert!(!app.overlay_command("overlay sideways"));
    assert!(app.overlay_command("overlay position top-left"));
    assert_eq!(fake.settings.lock().unwrap().overlay_look.position, keyboard_forge_domain::OverlayPosition::TopLeft);
    assert!(!app.overlay_command("overlay position moon"));
    assert!(!app.overlay_command("show"));
}
