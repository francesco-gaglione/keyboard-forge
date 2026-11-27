//! Composition root: the only place that knows every layer. It picks the
//! adapters (real or demo), builds the application core and starts the UI.
//!
//! Subcommand (no window, handled first):
//!   layer [--follow] [--plain]   print the active layer line from the running Forge
//!                          (JSON for Waybar by default, --plain: only the badge text, for Polybar);
//!                          --follow keeps running and reconnects; see docs/layer-bar.md
//!   overlay --toggle|--show|--hide   switch the overlay of the running Forge on/off (control socket);
//!                          exit 1 with a message if none is running; see docs/layer-bar.md
//!
//! Options:
//!   --background           no window at start: keeps the core running (layer socket, keyboard link,
//!                          autoconnect); a second launch asks it, on the control socket, to show the
//!                          window; closing the window goes back to background (used by XDG autostart).
//!                          Without it, closing the window also goes to background while the overlay is
//!                          on; with the overlay off it quits. "Quit" (Ctrl+Q, palette, dock menu) always quits
//!   --demo                 pretend a Voyager is plugged in (sample layout)
//!   --demo-state <s>       with --demo: force a state for screenshots (layers|layers-rename|layers-confirm|inspector-tap|inspector-hold|inspector-double|inspector-color|picker|picker-search|picker-overlay|picker-listen|library-macros|library-macro-edit|library-tapdance|library-combos|library-colors|library-settings|dock-menu|sheet-versions|sheet-logs|sheet-smart-layers|sheet-settings|sheet-settings-overlay|sheet-oryx|palette|palette-search|start|start-empty|none|signin|fatal|layout-loading|layout-failed|flash-build|flash-build-error|flash-source-error|flash-reset|flash-pick|flash-writing|flash-done|flash-error|sample-data); FORGE_SHOT_THEME=dark forces dark in screenshots
//!   --demo-edit            with --demo: change one key of the draft after loading (for screenshots)
//!   --autoconnect          connect to the first keyboard found right away
//!   --select-key <n>       with --open edit: select key n
//!   --open <screen>        start on: live, edit, heatmap, settings, logs, smart-layers, macro, combo, firmware, versions
//!                          (sheets for settings/logs/smart-layers/versions; Library drawer for macro/combo/firmware)
//!   --screenshot <file>    draw the window off-screen, save a PNG, exit
//!   --flash <file>         open the flash panel with this firmware already chosen: it is
//!                          written as soon as the keyboard is in reset mode,
//!                          with no click needed while the keyboard is out
//!
//! Single instance: sockets in `$XDG_RUNTIME_DIR/keyboard-forge/` (`layer.sock`, `control.sock`);
//! `$KEYBOARD_FORGE_RUNTIME_DIR` replaces `$XDG_RUNTIME_DIR` (the demo uses sockets only if it is set).

use std::path::PathBuf;
use std::sync::Arc;

use keyboard_forge_application::ports::Ports;
use keyboard_forge_application::Forge;
use keyboard_forge_glass::{library::Demo, sheets::Sheet};
use keyboard_forge_infrastructure::{control_socket, demo, flash, hid, layer_socket, oryx, qmk, storage, system, usb};
use keyboard_forge_presentation::mode::Mode;

/// Stati dimostrativi di `--demo-state` (oltre a `flash-*`).
const DEMO_STATES: &[&str] = &[
    "layers", "layers-rename", "layers-confirm", "inspector-tap", "inspector-hold", "inspector-double", "inspector-color",
    "picker", "picker-search", "picker-overlay", "picker-listen", "library-macros", "library-macro-edit", "library-tapdance", "library-combos",
    "library-colors", "library-settings", "dock-menu", "sheet-versions", "sheet-logs", "sheet-smart-layers", "sheet-settings", "sheet-settings-overlay",
    "sheet-oryx", "palette", "palette-search", "start", "start-empty", "none", "signin", "fatal", "sample-data",
    "layout-loading", "layout-failed",
];

struct Options {
    demo: bool,
    autoconnect: bool,
    background: bool,
    screenshot: Option<PathBuf>,
    select_key: Option<usize>,
    flash: Option<PathBuf>,
    mode: Option<Mode>,
    sheet: Option<Sheet>,
    library: Option<Demo>,
    demo_edit: bool,
    /// Stato dimostrativo (`--demo-state`), per gli screenshot.
    glass_state: Option<String>,
}

fn parse_args() -> Options {
    let mut opts = Options { demo: false, autoconnect: false, background: false, screenshot: None, mode: None, sheet: None, library: None, select_key: None, flash: None, demo_edit: false, glass_state: None };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--demo" => opts.demo = true,
            "--demo-edit" => opts.demo_edit = true,
            "--demo-state" => {
                let name = args.next().unwrap_or_default();
                if DEMO_STATES.contains(&name.as_str()) || name.starts_with("flash-") {
                    opts.glass_state = Some(name);
                } else {
                    eprintln!("--demo-state: unknown state {name:?} (see the top of src/main.rs)");
                }
            }
            "--autoconnect" => opts.autoconnect = true,
            "--background" => opts.background = true,
            "--select-key" => opts.select_key = args.next().and_then(|n| n.parse().ok()),
            "--open" => {
                let name = args.next().unwrap_or_default();
                opts.mode = Mode::from_name(&name);
                (opts.sheet, opts.library) = match name.to_ascii_lowercase().as_str() {
                    "settings" | "impostazioni" => (Some(Sheet::Settings), None),
                    "smart-layers" | "smart" | "smartlayers" => (Some(Sheet::SmartLayers), None),
                    "logs" => (Some(Sheet::Logs), None),
                    "versions" | "versioni" => (Some(Sheet::Versions), None),
                    "macro" | "macros" => (None, Some(Demo::Macros)),
                    "combo" | "combos" => (None, Some(Demo::Combos)),
                    // La pagina Firmware sta nella Libreria, in «Impostazioni».
                    "firmware" => (None, Some(Demo::Settings)),
                    _ => (None, None),
                };
                if opts.mode.is_none() && opts.sheet.is_none() && opts.library.is_none() {
                    eprintln!("--open: unknown screen {name:?} (see the top of src/main.rs)");
                }
            }
            "--screenshot" => opts.screenshot = args.next().map(PathBuf::from),
            "--flash" => opts.flash = args.next().map(PathBuf::from),
            "--help" | "-h" => {
                println!("keyboard-forge [--background] [--demo] [--autoconnect] [--open <screen>] [--screenshot <file.png>] [--flash <firmware.bin>]");
                println!("keyboard-forge overlay --toggle|--show|--hide   accende/spegne la sovrimpressione dell'istanza in esecuzione");
                println!("keyboard-forge layer [--follow] [--plain]   layer attivo per Waybar (JSON) o Polybar (--plain)");
                std::process::exit(0);
            }
            other => eprintln!("Unknown option {other}"),
        }
    }
    opts
}

/// Demo only (`--demo-state start-empty`): no keyboard is plugged in.
struct NoDevices;

impl keyboard_forge_application::ports::DeviceScanner for NoDevices {
    fn scan(&self) -> keyboard_forge_application::ports::PortResult<Vec<keyboard_forge_domain::Device>> {
        Ok(Vec::new())
    }
}

/// Demo only: a pretend history of flashed versions (never written to disk).
struct DemoHistory;

impl keyboard_forge_application::ports::FlashHistoryStore for DemoHistory {
    fn add(&self, _layout: &keyboard_forge_domain::Layout, flashed_at: u64) -> keyboard_forge_application::ports::PortResult<String> {
        Ok(format!("demo-{flashed_at}"))
    }
    fn list(&self, _revision_id: &str) -> Vec<keyboard_forge_application::ports::FlashedVersion> {
        use keyboard_forge_application::ports::FlashedVersion;
        let entry = |id: &str, flashed_at: u64, title: &str, layer_count: usize| FlashedVersion { id: id.to_owned(), flashed_at, title: title.to_owned(), layer_count };
        vec![
            entry("demo-3", 1_794_867_240, "Layout demo", 5),
            entry("demo-2", 1_794_510_000, "Layout demo", 4),
            entry("demo-1", 1_793_200_800, "Layout demo", 4),
        ]
    }
    fn load(&self, _revision_id: &str, _id: &str) -> Option<keyboard_forge_domain::Layout> {
        Some(demo::demo_layout())
    }
    fn remove(&self, _revision_id: &str, _id: &str) -> keyboard_forge_application::ports::PortResult<()> {
        Ok(())
    }
}

/// Manda ogni layer a più destinatari (socket e sovrimpressione).
struct FanOut(Vec<Box<dyn keyboard_forge_application::ports::LayerPublisher>>);

impl keyboard_forge_application::ports::LayerPublisher for FanOut {
    fn publish(&mut self, layer: Option<&keyboard_forge_application::ports::ActiveLayer>) {
        for p in &mut self.0 {
            p.publish(layer);
        }
    }

    fn publish_view(&mut self, view: Option<&keyboard_forge_application::ports::LiveView>) {
        for p in &mut self.0 {
            p.publish_view(view);
        }
    }

    fn publish_overlay_enabled(&mut self, enabled: bool) {
        for p in &mut self.0 {
            p.publish_overlay_enabled(enabled);
        }
    }

    fn publish_overlay_appearance(&mut self, look: keyboard_forge_domain::OverlayAppearance) {
        for p in &mut self.0 {
            p.publish_overlay_appearance(look);
        }
    }
}

/// Socket del layer attivo (`$XDG_RUNTIME_DIR/keyboard-forge/layer.sock`); se non
/// si può aprire (nessuna cartella di runtime, altra istanza viva) non fa nulla.
fn layer_publisher() -> Arc<std::sync::Mutex<dyn keyboard_forge_application::ports::LayerPublisher>> {
    use keyboard_forge_application::ports::LayerPublisher;
    let mut all: Vec<Box<dyn LayerPublisher>> = Vec::new();
    match layer_socket::default_socket_path() {
        None => eprintln!("Layer attivo: XDG_RUNTIME_DIR non impostata, socket disattivato"),
        Some(path) => {
            let format = Box::new(|l: Option<&keyboard_forge_application::ports::ActiveLayer>| keyboard_forge_presentation::layer_badge::waybar_line(l, keyboard_forge_presentation::i18n::Lang::It));
            match layer_socket::LayerSocket::bind(&path, format) {
                Ok(socket) => all.push(Box::new(socket)),
                Err(e) => eprintln!("Layer attivo: socket disattivato ({e})"),
            }
        }
    }
    if let Some(overlay) = keyboard_forge_overlay::spawn(keyboard_forge_overlay::OverlayConfig::default()) {
        all.push(Box::new(overlay));
    }
    Arc::new(std::sync::Mutex::new(FanOut(all)))
}

/// `keyboard-forge layer [--follow] [--plain]`: copia le righe del socket su stdout.
fn layer_command(args: &[String]) -> ! {
    use std::io::{BufRead, BufReader, Write};
    let follow = args.iter().any(|a| a == "--follow");
    let plain = args.iter().any(|a| a == "--plain");
    if let Some(bad) = args.iter().find(|a| !matches!(a.as_str(), "--follow" | "--plain")) {
        eprintln!("layer: opzione sconosciuta {bad}");
        std::process::exit(2);
    }
    let render = |line: &str| -> String {
        if !plain {
            return line.to_owned();
        }
        serde_json::from_str::<serde_json::Value>(line).ok().and_then(|v| v["text"].as_str().map(str::to_owned)).unwrap_or_else(|| line.to_owned())
    };
    let disconnected = render(&keyboard_forge_presentation::layer_badge::waybar_line(None, keyboard_forge_presentation::i18n::Lang::It));
    let mut stdout = std::io::stdout();
    let mut last: Option<String> = None;
    let mut emit = |text: String| -> bool {
        if last.as_ref() == Some(&text) {
            return true;
        }
        let ok = writeln!(stdout, "{text}").and_then(|()| stdout.flush()).is_ok();
        last = Some(text);
        ok
    };
    loop {
        let stream = layer_socket::default_socket_path().and_then(|p| std::os::unix::net::UnixStream::connect(p).ok());
        match stream {
            Some(stream) => {
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    if !emit(render(&line)) {
                        std::process::exit(0); // stdout chiuso
                    }
                    if !follow {
                        std::process::exit(0);
                    }
                }
                if !emit(disconnected.clone()) {
                    std::process::exit(0);
                }
            }
            None => {
                if !emit(disconnected.clone()) || !follow {
                    std::process::exit(if follow { 0 } else { 1 });
                }
            }
        }
        if !follow {
            std::process::exit(1);
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

/// `keyboard-forge overlay --toggle|--show|--hide`: lo dice all'istanza in esecuzione (non ne avvia una).
fn overlay_command(args: &[String]) -> ! {
    let action = match args {
        [a] if a == "--toggle" => "toggle",
        [a] if a == "--show" => "show",
        [a] if a == "--hide" => "hide",
        _ => {
            eprintln!("Uso: keyboard-forge overlay --toggle|--show|--hide");
            std::process::exit(2);
        }
    };
    let sent = control_socket::default_socket_path().ok_or_else(|| "XDG_RUNTIME_DIR non impostata".to_string()).and_then(|p| control_socket::send(&p, &format!("overlay {action}")));
    match sent {
        Ok(_) => std::process::exit(0),
        Err(_) => {
            eprintln!("Keyboard Forge non è in esecuzione: avvialo (anche con --background) e riprova.");
            std::process::exit(1);
        }
    }
}

fn build_ports(demo_mode: bool, sockets: bool) -> Ports {
    let data = if demo_mode {
        std::env::temp_dir().join("keyboard-forge-demo")
    } else {
        keyboard_forge_infrastructure::data_dir()
    };
    let store = Arc::new(storage::JsonStore::new(&data));
    let oryx = Arc::new(oryx::OryxClient::new(Some(data.join("layouts"))));
    let base = Ports {
        scanner: Arc::new(usb::SysfsDeviceScanner::default()),
        link: Arc::new(hid::HidrawKeyboardLink),
        layouts: oryx.clone(),
        auth: oryx,
        settings: store.clone(),
        heatmaps: store.clone(),
        smart_layers: store.clone(),
        accounts: store.clone(),
        drafts: store.clone(),
        history: store,
        clock: Arc::new(storage::SystemClock),
        files: Arc::new(storage::LocalFiles),
        builder: Arc::new(qmk::QmkBuilder::new(
            dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("keyboard-forge").join("build"),
            dirs::data_dir().unwrap_or_else(std::env::temp_dir).join("keyboard-forge"),
        )),
        windows: system::active_windows(),
        flasher: Arc::new(flash::UsbFirmwareFlasher),
        autostart: Arc::new(system::LoginAutostart::default()),
        api: Arc::new(system::ApiServerNotBuilt),
        updates: Arc::new(system::NoUpdates),
        layer_publisher: Arc::new(std::sync::Mutex::new(keyboard_forge_application::ports::NoLayerPublisher)),
    };
    // Il socket del layer solo per l'uso vero: demo, screenshot e test non creano file
    // (la demo lo usa solo con KEYBOARD_FORGE_RUNTIME_DIR).
    let base = if sockets { Ports { layer_publisher: layer_publisher(), ..base } } else { base };
    if demo_mode {
        Ports {
            scanner: Arc::new(demo::DemoDevices),
            link: Arc::new(demo::DemoLink),
            layouts: Arc::new(demo::DemoLayouts),
            flasher: Arc::new(demo::DemoFlasher),
            builder: Arc::new(demo::DemoBuilder),
            history: Arc::new(DemoHistory),
            ..base
        }
    } else {
        base
    }
}

/// Demo only: the demo data folder is kept between runs, so start from a clean
/// draft; with `edit`, change one key through the normal use case.
fn demo_draft(core: &mut Forge, edit: bool) {
    for _ in 0..100 {
        core.pump();
        if core.snapshot().layout.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    if !core.start_editing() {
        return;
    }
    core.revert_all_edits();
    if edit {
        use keyboard_forge_domain::editing::{KeyChoice, KeyEdit};
        core.edit_key(0, 14, KeyEdit::SetTap(KeyChoice::Code("KC_F12".into())));
        // A macro, a tap dance and a tap with modifiers, to picture their editors.
        let steps = keyboard_forge_domain::editing::text_to_steps("Ciao!").unwrap_or_default();
        let name = Some("Saluto".to_string());
        core.edit_key(0, 15, KeyEdit::SetMacro(Some(keyboard_forge_domain::Macro { name, steps, ..Default::default() })));
        core.edit_key(0, 17, KeyEdit::SetDoubleTap(Some(KeyChoice::Code("KC_ESCAPE".into()))));
        core.edit_key(0, 17, KeyEdit::SetTapHold(Some(KeyChoice::Layer { code: "MO".into(), layer: 1 })));
        core.edit_key(0, 17, KeyEdit::SetTappingTerm(Some(250)));
        core.edit_key(0, 19, KeyEdit::SetTap(KeyChoice::Code(keyboard_forge_domain::qmk_source::OVERLAY_CODE.into())));
        core.edit_key(0, 18, KeyEdit::SetHold(Some(KeyChoice::Code("KC_LEFT_SHIFT".into()))));
        core.edit_key(0, 16, KeyEdit::SetTapModifiers(vec![keyboard_forge_domain::Modifier::LeftCtrl, keyboard_forge_domain::Modifier::LeftShift]));
        // LED colours: one layer colour, one key of its own.
        core.set_layer_color(0, Some("#0075ff".into()));
        core.edit_key(0, 5, KeyEdit::SetColor(Some("#ff00e5".into())));
        // A combo, to picture the Combo page.
        let trigger = keyboard_forge_domain::KeyAction { code: "KC_ESCAPE".into(), ..Default::default() };
        core.add_combo(keyboard_forge_domain::Combo { key_indices: vec![1, 2], layer: 0, name: "Esci".into(), trigger: Some(trigger) });
        let save = keyboard_forge_domain::KeyAction { code: "KC_S".into(), modifiers: vec![keyboard_forge_domain::Modifier::LeftCtrl], ..Default::default() };
        core.add_combo(keyboard_forge_domain::Combo { key_indices: vec![7, 8, 9], layer: 0, name: "Salva".into(), trigger: Some(save) });
        // A layer added from Forge, to picture the layer tabs.
        let _ = core.add_layer("Gaming");
        eprintln!("--demo-edit: {} modified key(s)", core.edited_keys().len());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("layer") {
        layer_command(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("overlay") {
        overlay_command(&args[1..]);
    }
    let mut opts = parse_args();
    let empty_scan = opts.glass_state.as_deref() == Some("start-empty");
    // Socket solo per l'uso vero; la demo solo con KEYBOARD_FORGE_RUNTIME_DIR; mai negli screenshot.
    let sockets = opts.screenshot.is_none() && (!opts.demo || keyboard_forge_infrastructure::runtime_dir_overridden());
    let control = if sockets { control_socket::default_socket_path() } else { None };
    // Istanza unica: se ne risponde già una, la seconda la avvisa ed esce.
    if let Some(path) = &control {
        let command = if opts.background { "ping" } else { "show" };
        if control_socket::send(path, command).is_ok() {
            eprintln!("Keyboard Forge è già in esecuzione{}", if opts.background { "" } else { ": mostro la finestra" });
            std::process::exit(0);
        }
    }
    let control_server = control.as_deref().and_then(|path| match control_socket::ControlServer::bind(path) {
        Ok(server) => Some(server),
        Err(e) => {
            eprintln!("Istanza unica: socket di controllo disattivato ({e})");
            None
        }
    });
    let mut ports = build_ports(opts.demo, sockets);
    if opts.demo && empty_scan {
        ports.scanner = Arc::new(NoDevices);
    }
    let mut core = Forge::new(ports, env!("CARGO_PKG_VERSION"));
    let no_keyboard = matches!(opts.glass_state.as_deref(), Some("none" | "start" | "start-empty")) && opts.demo;
    if (opts.demo || opts.autoconnect || opts.background) && !no_keyboard {
        core.pump();
        let first = core.snapshot().devices.iter().find(|d| !d.bootloader && d.model.has_layout()).map(|d| d.fingerprint);
        if let Some(fp) = first {
            core.connect(fp);
        }
    }
    // Only for pictures and --demo-edit: an interactive demo keeps its draft.
    if opts.demo && !no_keyboard && (opts.screenshot.is_some() || opts.demo_edit) {
        demo_draft(&mut core, opts.demo_edit);
    } else if opts.demo_edit {
        eprintln!("--demo-edit needs --demo: ignored");
    }
    if let Some(file) = opts.flash.take() {
        core.pump();
        let target = core.snapshot().devices.iter().find(|d| d.model.has_layout() || d.bootloader).cloned();
        core.start_flash_with(target, file);
    }
    {
        let mut glass_options = keyboard_forge_glass::app::GlassOptions { select_key: opts.select_key, mode: opts.mode, ..Default::default() };
        match opts.glass_state.as_deref() {
            Some(state) if opts.demo && state.starts_with("library-") => {
                glass_options.library = keyboard_forge_glass::library::Demo::from_name(state);
            }
            Some("fatal") if opts.demo => glass_options.fatal = Some(keyboard_forge_application::LogEvent::External("Il layout della tastiera non è leggibile (errore dimostrativo)".into())),
            Some("layout-loading") if opts.demo => glass_options.layout_status = Some(keyboard_forge_application::state::LayoutStatus::Loading),
            Some("layout-failed") if opts.demo => {
                glass_options.layout_status = Some(keyboard_forge_application::state::LayoutStatus::Failed("Oryx non raggiungibile (errore dimostrativo)".into()));
            }
            Some("signin") if opts.demo => glass_options.sheet = Some(keyboard_forge_glass::sheets::Sheet::Oryx),
            Some("start" | "start-empty" | "none" | "sample-data") if opts.demo => {}
            Some("picker") if opts.demo => {
                glass_options.picker_demo = Some(keyboard_forge_glass::inspector::DemoPicker::Empty);
                glass_options.select_key.get_or_insert(14);
            }
            Some("dock-menu") if opts.demo => glass_options.dock_menu = true,
            Some("palette") if opts.demo => glass_options.palette = Some(String::new()),
            Some("palette-search") if opts.demo => glass_options.palette = Some("fla".into()),
            Some("sheet-settings-overlay") if opts.demo => {
                glass_options.sheet = Some(keyboard_forge_glass::sheets::Sheet::Settings);
                glass_options.sheet_scroll_overlay = true;
            }
            Some(state) if opts.demo && state.starts_with("sheet-") => {
                glass_options.sheet = keyboard_forge_glass::sheets::Sheet::from_demo_name(state);
            }
            Some(state) if opts.demo && state.starts_with("flash-") => {
                glass_options.flash = keyboard_forge_glass::flash::forced(state);
            }
            Some(state) if opts.demo && state.starts_with("picker-") => {
                use keyboard_forge_glass::inspector::DemoPicker;
                glass_options.picker_demo = Some(match state {
                    "picker-listen" => DemoPicker::Listen,
                    "picker-overlay" => DemoPicker::Overlay,
                    _ => DemoPicker::Search,
                });
            }
            Some(state) if opts.demo && state.starts_with("inspector-") => {
                glass_options.inspector_tab = keyboard_forge_glass::inspector::Tab::from_name(&state["inspector-".len()..]);
            }
            Some(state @ ("layers" | "layers-rename" | "layers-confirm")) if opts.demo => {
                glass_options.layer = Some(1);
                glass_options.dialog = match state {
                    "layers-rename" => keyboard_forge_glass::rail::LayerDialog::Rename { layer: 1, text: "Navigazione".into() },
                    "layers-confirm" => keyboard_forge_glass::rail::LayerDialog::ConfirmRemove { layer: 1 },
                    _ => keyboard_forge_glass::rail::LayerDialog::Closed,
                };
            }
            Some(_) => eprintln!("--demo-state needs --demo: ignored"),
            None => {}
        }
        glass_options.sheet = glass_options.sheet.or(opts.sheet);
        glass_options.library = glass_options.library.or(opts.library);
        // Solo per le immagini della demo: tasti premuti e heatmap d'esempio, sempre uguali.
        if opts.demo && (opts.screenshot.is_some() || opts.glass_state.as_deref() == Some("sample-data")) {
            let snap = core.snapshot();
            let model = snap.connected.map(|c| c.device.model);
            let layers = snap.layout.as_ref().map_or(1, |l| l.layer_count());
            if let Some(keys) = model.and_then(|m| m.key_count()) {
                glass_options.set_demo_data(layers, keys);
            }
        }
        if let Some(path) = opts.screenshot {
            if let Err(e) = keyboard_forge_glass::app::screenshot(core, &path, glass_options) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
            return;
        }
        glass_options.commands = control_server.as_ref().map(control_socket::ControlServer::commands);
        let code = windows_and_background(core, glass_options, opts.background, control_server.as_ref());
        drop(control_server);
        if code != 0 {
            std::process::exit(code);
        }
    }
}

/// Impostato da SIGINT/SIGTERM: il ciclo in background esce e i socket si tolgono da soli (Drop).
static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

extern "C" fn on_signal(_: libc::c_int) {
    STOP.store(true, std::sync::atomic::Ordering::Relaxed);
}

fn stop_on_signals() {
    let handler = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
    // SAFETY: the handler only stores into an atomic, which is async-signal-safe.
    unsafe {
        libc::signal(libc::SIGINT, handler);
        libc::signal(libc::SIGTERM, handler);
    }
}

#[derive(Debug, PartialEq, Eq)]
enum AfterClose {
    Quit,
    Background,
}

/// Cosa fare quando la finestra si chiude: «Esci» chiude sempre; altrimenti si resta in
/// background se è stato chiesto (`--background`) o se la sovrimpressione è accesa.
fn after_window_closes(quit_requested: bool, background: bool, overlay_enabled: bool) -> AfterClose {
    if !quit_requested && (background || overlay_enabled) { AfterClose::Background } else { AfterClose::Quit }
}

/// Finestra e modalità background. In background il nucleo resta acceso senza finestra
/// (`pump` ogni 50 ms, così il layer arriva al socket); `show` sul socket di controllo
/// apre la finestra e chiuderla riporta in background. Chiudere la finestra riporta in
/// background anche senza `--background` se la sovrimpressione è accesa (vive in questo
/// processo); altrimenti chiude il programma. «Esci» chiude sempre il programma.
fn windows_and_background(mut core: Forge, first: keyboard_forge_glass::app::GlassOptions, background: bool, control: Option<&control_socket::ControlServer>) -> i32 {
    let commands = control.map(control_socket::ControlServer::commands);
    let mut show = !background;
    let mut options = first;
    // I segnali si intercettano solo quando c'è il ciclo in background: con la sola finestra
    // Ctrl+C deve continuare a chiudere il programma.
    let mut in_loop = background;
    if in_loop {
        stop_on_signals();
    }
    loop {
        if in_loop && !show && STOP.load(std::sync::atomic::Ordering::Relaxed) {
            eprintln!("Segnale di chiusura: esco");
            return 0;
        }
        if show {
            let (back, result, quit) = keyboard_forge_glass::app::run_returning(core, options);
            if let Err(e) = &result {
                eprintln!("Error: {e}");
            }
            let Some(c) = back else { return i32::from(result.is_err()) };
            if after_window_closes(quit, background, c.settings().overlay_enabled) == AfterClose::Quit {
                return i32::from(result.is_err());
            }
            core = c;
            if !in_loop {
                stop_on_signals();
                in_loop = true;
            }
            options = keyboard_forge_glass::app::GlassOptions { commands: commands.clone(), ..Default::default() };
            show = false;
        }
        core.pump();
        let _ = core.take_ui_events();
        let lines: Vec<String> = commands.as_ref().and_then(|c| c.lock().ok()).map(|rx| rx.try_iter().collect()).unwrap_or_default();
        for line in lines {
            match line.as_str() {
                "show" => {
                    eprintln!("Comando «show»: apro la finestra");
                    show = true;
                }
                "ping" => {}
                other if core.overlay_command(other) => {
                    eprintln!("Comando «{other}»: sovrimpressione {}", if core.settings().overlay_enabled { "accesa" } else { "spenta" });
                }
                other => eprintln!("Comando sconosciuto: {other}"),
            }
        }
        if !show {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

#[cfg(test)]
mod close_tests {
    use super::*;

    #[test]
    fn closing_goes_to_background_only_when_asked_or_overlay_is_on() {
        assert_eq!(after_window_closes(false, false, false), AfterClose::Quit);
        assert_eq!(after_window_closes(false, false, true), AfterClose::Background);
        assert_eq!(after_window_closes(false, true, false), AfterClose::Background);
        assert_eq!(after_window_closes(false, true, true), AfterClose::Background);
    }

    #[test]
    fn quit_always_ends_the_process() {
        for background in [false, true] {
            for overlay in [false, true] {
                assert_eq!(after_window_closes(true, background, overlay), AfterClose::Quit);
            }
        }
    }
}
