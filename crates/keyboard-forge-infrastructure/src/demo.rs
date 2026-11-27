//! Demo adapters (`--demo`): a pretend Voyager with a sample layout, so the
//! app can be tried without a ZSA keyboard. Same ports, different adapters:
//! nothing in the application or UI knows it is a demo.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use keyboard_forge_application::ports::{
    DeviceScanner, FirmwareFlasher, KeyboardConnection, KeyboardEventSink, KeyboardLink,
    LayoutError, LayoutRequest, LayoutSource, PortResult,
};
use keyboard_forge_domain::usb::VENDOR_ZSA;
use keyboard_forge_domain::{
    Device, Fingerprint, FirmwareVersion, FlashPhase, FlashProgress, Key, KeyAction, KeyboardCommand,
    KeyboardEvent, KeyboardModel, Layer, Layout, Revision, UsbId,
};

pub const DEMO_LAYOUT_ID: &str = "demo";
pub const DEMO_REVISION_ID: &str = "demo1";

pub fn demo_device() -> Device {
    Device::from_usb(Fingerprint(1), UsbId::new(VENDOR_ZSA, 0x1977), "usb demo")
}

#[derive(Default)]
pub struct DemoDevices;

impl DeviceScanner for DemoDevices {
    fn scan(&self) -> PortResult<Vec<Device>> {
        Ok(vec![demo_device()])
    }
}

#[derive(Default)]
pub struct DemoLink;

struct DemoConnection {
    running: Arc<AtomicBool>,
    events: KeyboardEventSink,
}

impl KeyboardLink for DemoLink {
    fn open(&self, _device: &Device, events: KeyboardEventSink) -> PortResult<Box<dyn KeyboardConnection>> {
        let running = Arc::new(AtomicBool::new(true));
        let flag = running.clone();
        let sink = events.clone();
        thread::spawn(move || {
            // Type "hello" over and over, like someone using the keyboard.
            // (column, row) on the Voyager matrix: h, e, l, l, o
            let keys: [(u8, u8); 5] = [(0, 8), (4, 1), (3, 8), (3, 8), (3, 7)];
            let mut i = 0usize;
            while flag.load(Ordering::Relaxed) {
                let (column, row) = keys[i % keys.len()];
                sink(KeyboardEvent::Key { column, row, pressed: true });
                thread::sleep(Duration::from_millis(180));
                sink(KeyboardEvent::Key { column, row, pressed: false });
                thread::sleep(Duration::from_millis(320));
                i += 1;
            }
        });
        // Only for trying the overlay and the status bar: KEYBOARD_FORGE_DEMO_CYCLE=1 changes layer every 2 s.
        if std::env::var_os("KEYBOARD_FORGE_DEMO_CYCLE").is_some() {
            let flag = running.clone();
            let sink = events.clone();
            thread::spawn(move || {
                let mut layer = 0u8;
                while flag.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_secs(2));
                    layer = (layer + 1) % 3;
                    sink(KeyboardEvent::LayerChanged(layer));
                }
            });
        }
        Ok(Box::new(DemoConnection { running, events }))
    }
}

impl KeyboardConnection for DemoConnection {
    fn send(&mut self, command: &KeyboardCommand) -> PortResult<()> {
        match command {
            KeyboardCommand::RequestFirmwareVersion => (self.events)(KeyboardEvent::FirmwareVersion(FirmwareVersion {
                layout_id: DEMO_LAYOUT_ID.into(),
                revision_id: DEMO_REVISION_ID.into(),
                forge_mark: None,
            })),
            KeyboardCommand::RequestProtocolVersion => (self.events)(KeyboardEvent::ProtocolVersion(4)),
            KeyboardCommand::SetLayer { layer, on } => {
                (self.events)(KeyboardEvent::LayerChanged(if *on { *layer } else { 0 }))
            }
            _ => {}
        }
        Ok(())
    }

    fn close(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

fn tap(code: &str) -> Key {
    Key { tap: Some(KeyAction { code: code.into(), ..Default::default() }), ..Default::default() }
}

fn tap_hold(code: &str, hold: &str) -> Key {
    Key {
        hold: Some(KeyAction { code: hold.into(), ..Default::default() }),
        ..tap(code)
    }
}

fn layer_key(code: &str, layer: usize) -> Key {
    Key { tap: Some(KeyAction { code: code.into(), layer: Some(layer), ..Default::default() }), ..Default::default() }
}

fn from_codes(codes: &[&str]) -> Vec<Key> {
    codes.iter().map(|c| tap(c)).collect()
}

/// A plain QWERTY Voyager layout with symbols and navigation layers.
pub fn demo_layout() -> Layout {
    let t = "KC_TRANSPARENT";
    let mut base: Vec<Key> = Vec::new();
    base.extend(from_codes(&["KC_ESCAPE", "KC_1", "KC_2", "KC_3", "KC_4", "KC_5"]));
    base.extend(from_codes(&["KC_TAB", "KC_Q", "KC_W", "KC_E", "KC_R", "KC_T"]));
    base.push(tap("KC_BSPC"));
    base.push(tap_hold("KC_A", "KC_LEFT_CTRL"));
    base.extend(from_codes(&["KC_S", "KC_D", "KC_F", "KC_G"]));
    base.extend(from_codes(&["KC_LEFT_SHIFT", "KC_Z", "KC_X", "KC_C", "KC_V", "KC_B"]));
    base.push(layer_key("MO", 1));
    base.push(tap("KC_ENTER"));
    base.extend(from_codes(&["KC_6", "KC_7", "KC_8", "KC_9", "KC_0", "KC_MINUS"]));
    base.extend(from_codes(&["KC_Y", "KC_U", "KC_I", "KC_O", "KC_P", "KC_BSLS"]));
    base.extend(from_codes(&["KC_H", "KC_J", "KC_K", "KC_L"]));
    base.push(tap_hold("KC_SCLN", "KC_RIGHT_CTRL"));
    base.push(tap("KC_QUOTE"));
    base.extend(from_codes(&["KC_N", "KC_M", "KC_COMMA", "KC_DOT", "KC_SLASH", "KC_RIGHT_SHIFT"]));
    base.push(tap("KC_SPACE"));
    base.push(layer_key("MO", 2));

    let mut sym = vec![tap(t); 52];
    for (i, c) in ["KC_F1", "KC_F2", "KC_F3", "KC_F4", "KC_F5"].iter().enumerate() {
        sym[1 + i] = tap(c);
    }
    for (i, c) in ["KC_EXLM", "KC_AT", "KC_HASH", "KC_DLR", "KC_PERC"].iter().enumerate() {
        sym[7 + i] = tap(c);
    }
    for (i, c) in ["KC_CIRC", "KC_AMPR", "KC_ASTR", "KC_LPRN", "KC_RPRN"].iter().enumerate() {
        sym[32 + i] = tap(c);
    }
    sym[13] = tap("RGB_TOG");
    sym[14] = tap("RGB_MOD");
    sym[20] = Key::default();

    let mut nav = vec![tap(t); 52];
    nav[39] = tap("KC_LEFT");
    nav[40] = tap("KC_DOWN");
    nav[41] = tap("KC_UP");
    nav[42] = tap("KC_RIGHT");
    nav[33] = tap("KC_HOME");
    nav[34] = tap("KC_PGDN");
    nav[35] = tap("KC_PAGE_UP");
    nav[36] = tap("KC_END");
    nav[8] = tap("KC_AUDIO_VOL_UP");
    nav[14] = tap("KC_AUDIO_VOL_DOWN");
    nav[20] = tap("KC_MEDIA_PLAY_PAUSE");

    let layer = |i: usize, title: &str, keys: Vec<Key>| Layer { title: title.into(), position: i, color: None, keys };
    Layout {
        hash_id: DEMO_LAYOUT_ID.into(),
        title: "My Layout".into(),
        geometry: KeyboardModel::Voyager,
        private: false,
        revision: Revision {
            hash_id: DEMO_REVISION_ID.into(),
            title: String::new(),
            model: "v1".into(),
            created_at: String::new(),
            layers: vec![layer(0, "Main", base), layer(1, "Symbols", sym), layer(2, "Navigation", nav)],
            qmk_version: String::new(),
            config: Default::default(),
            combos: Vec::new(),
            swatch: Vec::new(),
        },
    }
}

#[derive(Default)]
pub struct DemoLayouts;

impl LayoutSource for DemoLayouts {
    fn fetch(&self, _request: &LayoutRequest) -> Result<Layout, LayoutError> {
        Ok(demo_layout())
    }
}

/// Pretends to build firmware (demo mode).
#[derive(Default)]
pub struct DemoBuilder;

impl keyboard_forge_application::ports::FirmwareBuilder for DemoBuilder {
    fn check(&self) -> Result<String, String> {
        Ok("demo".into())
    }

    fn build(&self, keyboard: &str, _sources: &keyboard_forge_domain::QmkSources, log: &mut dyn FnMut(String)) -> PortResult<std::path::PathBuf> {
        log(format!("Building {keyboard} (demo) ..."));
        thread::sleep(Duration::from_millis(800));
        Ok(std::env::temp_dir().join("keyboard-forge-demo.bin"))
    }
}

/// Pretends to flash, slowly, so the progress screen can be seen.
#[derive(Default)]
pub struct DemoFlasher;

impl FirmwareFlasher for DemoFlasher {
    fn flash(&self, _device: &Device, _firmware: &Path, progress: &mut dyn FnMut(FlashProgress)) -> PortResult<()> {
        for i in 0..=20 {
            progress(FlashProgress { done: i, total: 20, phase: FlashPhase::Block { n: i, of: 20 } });
            thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn demo_layout_fits_voyager() {
        let l = super::demo_layout();
        for layer in &l.revision.layers {
            assert_eq!(layer.keys.len(), 52);
        }
    }
}
