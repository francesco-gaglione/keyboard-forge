//! Finestra della nuova interfaccia: sfondo animato e un pannello di vetro segnaposto.
//! Vede il nucleo solo tramite `Forge`.
use std::path::Path;
use std::time::Duration;

use eframe::egui;
use keyboard_forge_application::Forge;
use keyboard_forge_domain::heatmap::{COLD, HOT};
use keyboard_forge_domain::{Heatmap, ThemePreference};

use keyboard_forge_presentation::advice_panel::{self, AdviceAction};
use keyboard_forge_presentation::board;
use keyboard_forge_presentation::dock::layer_error_text;
use keyboard_forge_presentation::inspector::palette_colors;
use keyboard_forge_presentation::picker_logic::existing_macros;
use keyboard_forge_presentation::layer_logic::{after_move, after_remove, layer_swatch, use_text};
use keyboard_forge_presentation::mode::{shown_layer, Mode};
use keyboard_forge_domain::editing::KeyEdit;
use keyboard_forge_domain::layers::LayerError;
use keyboard_forge_presentation::combos::{combo_action, combo_keys, combo_title, new_combo, toggle_combo_key};
use keyboard_forge_presentation::library::{dance_keys, indices_in_layer, key_ref_text, macro_uses, new_macro, own_color_keys, KeyRef};
use keyboard_forge_presentation::problem_text::kind_text;
use keyboard_forge_domain::qmk_source::combo_problem;

use crate::inspector::{DemoPicker, draw_link, height as inspector_height, inspector, panel_rect, Where, InspectorEvent, InspectorInput, InspectorState, Tab};
use crate::rail::{layer_dialog, layer_rail, LayerDialog, RailCard, RailEvent, RailState, RailView, RAIL_W};

use crate::library::{library, toggle_button, ComboRow, Demo as LibraryDemo, LayerColorRow, LibraryEvent, LibraryInput, LibraryState, BUTTON_H, BUTTON_W, WIDTH as LIBRARY_W};
use crate::palette::{self, PaletteEvent, PaletteState};
use keyboard_forge_presentation::commands::{self, Command, CommandContext, LibrarySection, SHORTCUTS};
use crate::library::Section as LibSection;
use crate::dock::{dock, DockEvent, DockInput, DockState, DOCK_H};
use crate::flash::{flash_sheet, FlashEvent, SheetInput};
use crate::switch::{mode_switch, switch_rect};
use keyboard_forge_presentation::i18n::{msg, text, Lang, Msg, Text};
use crate::start::{fatal_sheet, start_screen, FatalEvent, StartEvent, StartInput};
use crate::sheets::{sheet, SheetData, SheetEvent, SheetState};
use keyboard_forge_presentation::sheets::{apply_setting, update_text, SettingChange, Sheet};
use keyboard_forge_application::state::{BuildFailure, BuildStatus, LayoutStatus};
use keyboard_forge_presentation::layout_notice::{self, NoticeAction};
use keyboard_forge_application::UiEvent;
use keyboard_forge_domain::{FlashStep, KeyboardModel, ProblemPlace};
use keyboard_forge_presentation::dock::{changes_detail, changes_text, flash_blocked_reason, keyboard_text, ring};
use keyboard_forge_presentation::flash_steps::FlashView;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use crate::{anim, apply_style, fonts::install_fonts, install, keys, Glass, GlassMode, Theme, Tokens};

const WINDOW_SIZE: (f32, f32) = (1280.0, 800.0);
const MIN_SIZE: (f32, f32) = (900.0, 600.0);
/// Lo sfondo si muove piano: 10 ridisegni al secondo bastano.
const BACKDROP_REPAINT: Duration = Duration::from_millis(100);

/// Tema effettivo: con «Sistema» segue quello che dà egui (o il ripiego fuori schermo).
pub fn resolve_theme(pref: ThemePreference, system: Option<egui::Theme>) -> Theme {
    match pref {
        ThemePreference::Light => Theme::Light,
        ThemePreference::Dark => Theme::Dark,
        ThemePreference::System => match system {
            Some(egui::Theme::Dark) => Theme::Dark,
            _ => Theme::Light,
        },
    }
}

/// Opzioni di avvio della finestra glass (da riga di comando).
#[derive(Debug, Clone, Default)]
pub struct GlassOptions {
    pub select_key: Option<usize>,
    /// Modalità di partenza (`--open`); senza, Modifica.
    pub mode: Option<Mode>,
    /// Solo per gli screenshot dimostrativi: tasti da mostrare premuti.
    pub demo_pressed: Vec<usize>,
    /// Solo per gli screenshot dimostrativi: heatmap d'esempio al posto di quella vera.
    pub demo_heatmap: Option<Heatmap>,
    /// Layer da mostrare all'avvio (in Modifica), per gli screenshot.
    pub layer: Option<usize>,
    /// Finestra dei layer aperta all'avvio, per gli screenshot.
    pub dialog: LayerDialog,
    /// Scheda dell'ispettore aperta all'avvio, per gli screenshot.
    pub inspector_tab: Option<Tab>,
    /// Selettore dei tasti aperto all'avvio (ricerca o ascolto), per gli screenshot.
    pub picker_demo: Option<DemoPicker>,
    /// Cassetto «Libreria» aperto all'avvio, per gli screenshot.
    pub library: Option<LibraryDemo>,
    /// Foglio del flash forzato all'avvio (`--demo-state flash-*`), per gli screenshot.
    pub flash: Option<FlashView>,
    /// Menu del dock aperto all'avvio, per gli screenshot.
    pub dock_menu: bool,
    /// Foglio aperto all'avvio (`--demo-state sheet-*`), per gli screenshot.
    pub sheet: Option<Sheet>,
    /// Con `sheet-settings-overlay`: il foglio scorre fino alla sezione «Sovrimpressione».
    pub sheet_scroll_overlay: bool,
    /// Errore fatale mostrato all'avvio (`--demo-state fatal`), per gli screenshot.
    pub fatal: Option<keyboard_forge_application::LogEvent>,
    /// Stato del layout forzato (`--demo-state layout-loading|layout-failed`), per gli screenshot.
    pub layout_status: Option<LayoutStatus>,
    /// Palette comandi aperta all'avvio con questo testo (`--demo-state palette*`), per gli screenshot.
    pub palette: Option<String>,
    /// Comandi del socket di controllo (`show`, ...): con la finestra aperta `show` la porta in primo piano.
    pub commands: Option<std::sync::Arc<std::sync::Mutex<std::sync::mpsc::Receiver<String>>>>,
}

/// Il nucleo dentro la finestra. Alla chiusura torna nello `slot` (se c'è), così il
/// processo può vivere senza finestra e aprirne un'altra dopo.
struct CoreHandle {
    core: Option<Forge>,
    slot: Option<std::rc::Rc<std::cell::RefCell<Option<Forge>>>>,
}

/// Impostato quando l'utente chiede «Esci»: chiudere la finestra non deve mandare in background.
type QuitFlag = std::rc::Rc<std::cell::Cell<bool>>;

impl std::ops::Deref for CoreHandle {
    type Target = Forge;
    fn deref(&self) -> &Forge {
        self.core.as_ref().expect("nucleo presente")
    }
}

impl std::ops::DerefMut for CoreHandle {
    fn deref_mut(&mut self) -> &mut Forge {
        self.core.as_mut().expect("nucleo presente")
    }
}

impl Drop for CoreHandle {
    fn drop(&mut self) {
        if let (Some(core), Some(slot)) = (self.core.take(), &self.slot) {
            *slot.borrow_mut() = Some(core);
        }
    }
}

impl GlassOptions {
    /// Tasti premuti e heatmap d'esempio, sempre uguali, per le immagini dimostrative.
    pub fn set_demo_data(&mut self, layers: usize, keys: usize) {
        self.demo_pressed = vec![14, 15, 28];
        self.demo_heatmap = Some(board::demo_heatmap(layers, keys));
    }
}

/// Vetro con sfocatura solo se c'è la GPU e non è stato spento.
pub fn glass_mode(gpu: bool, solid_requested: bool) -> GlassMode {
    if gpu && !solid_requested { GlassMode::Blur } else { GlassMode::Solid }
}

pub struct GlassApp {
    core: CoreHandle,
    /// Lingua dei testi, in un punto solo: si ricalcola a ogni frame da `Settings.language`.
    lang: Lang,
    /// Locale dell'ambiente, letta una volta all'avvio.
    env_locale: Option<String>,
    commands: Option<std::sync::Arc<std::sync::Mutex<std::sync::mpsc::Receiver<String>>>>,
    quit: QuitFlag,
    ctx: egui::Context,
    glass: Glass,
    applied: Option<Theme>,
    mode: Mode,
    /// Layer in modifica (solo vista: il nucleo non lo sa).
    layer: usize,
    /// Layer guardato a mano in Live e Heatmap; torna a seguire la tastiera quando questa cambia.
    viewed: Option<usize>,
    last_keyboard_layer: usize,
    /// Layer disegnato nel fotogramma precedente, per la dissolvenza.
    prev_shown: Option<usize>,
    demo_pressed: Vec<usize>,
    demo_heatmap: Option<Heatmap>,
    /// Tasto selezionato nel layer mostrato.
    selected: Option<usize>,
    /// Istante dell'ultimo cambio layer, per la dissolvenza.
    layer_changed_at: Option<f64>,
    reduce_motion: bool,
    /// `FORGE_REDUCE_MOTION=1`: forza le animazioni ridotte anche con l'impostazione spenta.
    reduce_env: bool,
    /// C'è la GPU per la sfocatura (altrimenti vetro spento da sé).
    gpu: bool,
    /// `FORGE_SOLID_GLASS=1`: forza il vetro spento (per gli screenshot).
    solid_env: bool,
    rail: RailState,
    dialog: LayerDialog,
    inspector: InspectorState,
    /// Lato su cui sta l'ispettore (quello del tasto scelto).
    inspector_left: bool,
    library: LibraryState,
    flash: FlashView,
    /// Scelta del firmware in corso su un altro thread.
    firmware_pick: Option<Receiver<Option<PathBuf>>>,
    dock: DockState,
    /// Foglio aperto dal menu del dock (Versioni, Log, ...).
    sheet: Option<Sheet>,
    sheet_state: SheetState,
    /// Messaggio dell'errore fatale (foglio che copre tutto finché non si chiude).
    fatal: Option<keyboard_forge_application::LogEvent>,
    /// Stato del layout forzato per gli screenshot: mostra il segnaposto.
    forced_layout_status: Option<LayoutStatus>,
    fatal_copied: bool,
    /// Comando per i permessi copiato dalla schermata di avvio.
    copied_fix: bool,
    palette: PaletteState,
    /// Layer chiesto da un comando (tasti 1-9, palette): lo applica `board_view`, che conosce i layer.
    pending_layer: Option<usize>,
    /// Ultimo rettangolo dell'ispettore, per la dissolvenza in chiusura.
    last_panel: Option<egui::Rect>,
    /// Foglio chiuso da poco e palette chiusa da poco, ridisegnati mentre si dissolvono.
    last_sheet: Option<Sheet>,
    palette_ghost: PaletteState,
}

impl GlassApp {
    pub fn new(cc: &eframe::CreationContext<'_>, core: Forge, options: GlassOptions) -> Self {
        Self::with_slot(cc, core, options, None, QuitFlag::default())
    }

    fn with_slot(cc: &eframe::CreationContext<'_>, core: Forge, options: GlassOptions, slot: Option<std::rc::Rc<std::cell::RefCell<Option<Forge>>>>, quit: QuitFlag) -> Self {
        install_fonts(&cc.egui_ctx);
        let gpu = cc.wgpu_render_state.as_ref().is_some_and(|rs| {
            install(rs);
            true
        });
        let flag = |name: &str| std::env::var(name).is_ok_and(|v| v == "1");
        let (reduce_env, solid_env) = (flag("FORGE_REDUCE_MOTION"), flag("FORGE_SOLID_GLASS"));
        let mode = glass_mode(gpu, solid_env || core.settings().solid_glass);
        let reduce_motion = reduce_env || core.settings().reduce_motion;
        let mut flash = options.flash.unwrap_or_default();
        // `--flash <file>`: la sessione c'è già prima della finestra.
        if core.snapshot().flash.is_some() {
            flash.open = true;
        }
        let env_locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty());
        let mut app = Self {
            lang: Lang::resolve(core.settings().language, env_locale.as_deref()),
            env_locale,
            palette: options.palette.as_deref().map(PaletteState::opened).unwrap_or_default(),
            pending_layer: None,
            last_panel: None,
            last_sheet: None,
            palette_ghost: PaletteState::default(),
            sheet: None,
            sheet_state: SheetState::default(),
            fatal: options.fatal,
            forced_layout_status: options.layout_status,
            fatal_copied: false,
            copied_fix: false,
            core: CoreHandle { core: Some(core), slot },
            commands: options.commands,
            quit,
            ctx: cc.egui_ctx.clone(),
            flash,
            firmware_pick: None,
            dock: DockState { menu_open: options.dock_menu },
            glass: Glass::new(Theme::Light, mode),
            applied: None,
            mode: options.mode.unwrap_or(Mode::Edit),
            layer: options.layer.unwrap_or(0),
            viewed: None,
            last_keyboard_layer: 0,
            prev_shown: None,
            demo_pressed: options.demo_pressed,
            demo_heatmap: options.demo_heatmap,
            selected: options.select_key,
            layer_changed_at: None,
            reduce_motion,
            reduce_env,
            gpu,
            solid_env,
            rail: RailState::default(),
            dialog: options.dialog,
            inspector_left: true,
            library: options.library.map(LibraryDemo::state).unwrap_or_default(),
            inspector: match (options.picker_demo, options.select_key) {
                (Some(demo), Some(key)) => demo.state(options.layer.unwrap_or(0), key),
                _ => InspectorState { tab: options.inspector_tab.unwrap_or_default(), ..Default::default() },
            },
        };
        if let Some(kind) = options.sheet {
            app.open_sheet(kind);
            app.sheet_state.scroll_to_overlay = options.sheet_scroll_overlay;
        }
        app
    }

    /// Apre un foglio con i campi puliti.
    fn open_sheet(&mut self, kind: Sheet) {
        self.sheet_state = SheetState::default();
        if kind == Sheet::SmartLayers {
            self.sheet_state.running_apps = self.core.running_apps();
        }
        self.sheet = Some(kind);
    }

    /// Applica un evento del binario al nucleo e alla vista (solo Modifica). `count` è il numero di layer prima.
    fn apply_rail(&mut self, event: RailEvent, count: usize) {
        let refuse = |app: &mut Self, layer: usize, e: LayerError| {
            let Some(layout) = app.core.snapshot().draft.cloned() else { return };
            let title = layout.layer_title(layer);
            app.dialog = match &e {
                LayerError::InUse(uses) => LayerDialog::Refused {
                    reason: msg(&Msg::LayerStillUsed { title: &title, count: uses.len() }, app.lang),
                    uses: uses.iter().map(|u| use_text(u, &layout, app.lang)).collect(),
                    title,
                },
                other => LayerDialog::Refused { reason: layer_error_text(other, &title, app.lang), title, uses: Vec::new() },
            };
        };
        match event {
            RailEvent::Pick(_) => {}
            RailEvent::Add => match self.core.add_layer("") {
                Ok(()) => self.layer = count,
                Err(e) => refuse(self, count, e),
            },
            RailEvent::Move { from, to } => match self.core.move_layer(from, to) {
                Ok(()) => self.layer = after_move(self.layer, from, to),
                Err(e) => refuse(self, from, e),
            },
            RailEvent::AskRename(layer) => {
                let text = self.core.snapshot().draft.and_then(|l| l.layer(layer)).map(|l| l.title.clone()).unwrap_or_default();
                self.dialog = LayerDialog::Rename { layer, text };
            }
            RailEvent::AskRemove(layer) => self.dialog = LayerDialog::ConfirmRemove { layer },
            RailEvent::Rename(layer, text) => {
                if let Err(e) = self.core.rename_layer(layer, &text) {
                    refuse(self, layer, e);
                }
            }
            RailEvent::Remove(layer) => match self.core.remove_layer(layer) {
                Ok(()) => self.layer = after_remove(self.layer, layer, count - 1),
                Err(e) => refuse(self, layer, e),
            },
        }
    }

    /// Segnaposto al centro: il messaggio segue lo stato del layout (`status` è `None`
    /// senza tastiera). Restituisce l'azione scelta, se c'è.
    fn placeholder(&mut self, ui: &mut egui::Ui, tokens: &Tokens, ppp: f32, status: Option<&LayoutStatus>) -> Option<NoticeAction> {
        let notice = layout_notice::notice(status, self.lang);
        let rect = egui::Rect::from_center_size(ui.max_rect().center(), egui::vec2(420.0, 220.0));
        self.glass.pane(ui.painter(), rect, tokens.radius_panel, None, ppp);
        let mut chosen = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(tokens.space_lg)), |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(tokens.space_md);
                ui.label(egui::RichText::new("Keyboard Forge").size(30.0).color(tokens.text));
                ui.add_space(tokens.space_sm);
                ui.label(egui::RichText::new(notice.message).color(tokens.text_secondary));
                if let Some(detail) = &notice.detail {
                    ui.add(egui::Label::new(egui::RichText::new(detail).size(12.0).color(tokens.text_secondary)).truncate());
                }
                if let Some((action, label)) = notice.action {
                    ui.add_space(tokens.space_md);
                    if ui.add(egui::Button::new(egui::RichText::new(label).color(tokens.on_accent)).fill(tokens.accent)).clicked() {
                        chosen = Some(action);
                    }
                }
            });
        });
        chosen
    }

    /// Segnaposto con tastiera collegata, e applica l'azione scelta.
    fn layout_placeholder(&mut self, ui: &mut egui::Ui, tokens: &Tokens, ppp: f32, status: &LayoutStatus) {
        match self.placeholder(ui, tokens, ppp, Some(status)) {
            Some(NoticeAction::Retry) => self.core.request_layout(),
            Some(NoticeAction::SignIn) => self.open_sheet(Sheet::Oryx),
            None => {}
        }
    }

    /// Schermata di avvio: nessuna tastiera collegata (anche dopo il flash, per ricollegarla).
    fn show_start(&mut self, ui: &mut egui::Ui, tokens: &Tokens, area: egui::Rect, devices: Vec<keyboard_forge_domain::Device>, connect_error: Option<String>) {
        let input = StartInput { devices: &devices, connect_error: connect_error.as_deref(), copied_fix: self.copied_fix, lang: self.lang };
        for event in start_screen(ui, &mut self.glass, tokens, area, &input) {
            match event {
                StartEvent::Connect(fp) => {
                    self.copied_fix = false;
                    self.core.connect(fp);
                }
                StartEvent::FlashDevice(fp) => {
                    let device = devices.iter().find(|d| d.fingerprint == fp).cloned();
                    self.core.start_flash(device);
                    self.flash = FlashView { open: true, ..FlashView::default() };
                }
                StartEvent::CopyFix(command) => {
                    ui.ctx().copy_text(command);
                    self.copied_fix = true;
                }
            }
        }
    }

    /// Un riquadro di vetro con un messaggio e, se serve, un pulsante (restituisce se è stato premuto).
    fn notice(&mut self, ui: &mut egui::Ui, tokens: &Tokens, text: &str, button: Option<&str>) -> bool {
        let ppp = ui.ctx().pixels_per_point();
        let rect = egui::Rect::from_center_size(ui.max_rect().center(), egui::vec2(560.0, 230.0));
        self.glass.pane(ui.painter(), rect, tokens.radius_panel, None, ppp);
        let mut pressed = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(tokens.space_lg)), |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(tokens.space_sm);
                ui.label(egui::RichText::new(text).size(16.0).color(tokens.text));
                if let Some(label) = button {
                    ui.add_space(tokens.space_lg);
                    pressed = ui.add(egui::Button::new(egui::RichText::new(label).size(16.0).color(tokens.on_accent)).fill(tokens.accent)).clicked();
                }
            });
        });
        pressed
    }

    /// Tastiera al centro nelle tre modalità, con l'interruttore in alto e il binario dei layer a sinistra.
    fn board_view(&mut self, ui: &mut egui::Ui, tokens: &Tokens, time: f64) {
        let ppp = ui.ctx().pixels_per_point();
        let edited = self.core.edited_keys();
        let snap = self.core.snapshot();
        let connected = snap.connected;
        let model = connected.map(|c| c.device.model);
        let keyboard_layer = connected.map_or(0, |c| c.current_layer);
        let pressed: Vec<bool> = connected.map(|c| c.pressed.clone()).unwrap_or_default();
        let real_heatmap = snap.heatmap.cloned();
        // In Modifica si disegna la bozza (se c'è), altrimenti il layout caricato.
        let layout = if self.mode == Mode::Edit { snap.draft.or(snap.layout) } else { snap.layout.or(snap.draft) };
        let full = ui.max_rect();
        // In basso c'è il dock: il resto è della tastiera.
        let screen = egui::Rect::from_min_max(full.min, egui::pos2(full.max.x, full.max.y - DOCK_H - tokens.space_md));
        if connected.is_none() {
            let devices = snap.devices.to_vec();
            let connect_error = snap.connect_error.map(|e| keyboard_forge_presentation::log_text::log_text(e, self.lang));
            return self.show_start(ui, tokens, screen, devices, connect_error);
        }
        let status = self.forced_layout_status.clone().or_else(|| connected.map(|c| c.layout_status.clone())).unwrap_or(LayoutStatus::Loading);
        if self.forced_layout_status.is_some() {
            return self.layout_placeholder(ui, tokens, ppp, &status);
        }
        let (Some(model), Some(layout)) = (model, layout) else {
            return self.layout_placeholder(ui, tokens, ppp, &status);
        };
        let count = layout.layer_count();
        let key_count = model.key_count().unwrap_or(0);
        if count == 0 || key_count == 0 {
            return self.layout_placeholder(ui, tokens, ppp, &status);
        }
        // La tastiera ha cambiato layer: Live e Heatmap tornano a seguirla.
        if keyboard_layer != self.last_keyboard_layer {
            self.last_keyboard_layer = keyboard_layer;
            self.viewed = None;
        }
        let layer = shown_layer(self.mode, self.layer, self.viewed, keyboard_layer, count);
        let layer_titles: Vec<String> = (0..count).map(|i| layout.layer_title(i)).collect();
        let editable = self.mode == Mode::Edit && snap.draft.is_some();
        let cards: Vec<RailCard> = (0..count)
            .map(|i| RailCard {
                title: layout.layer_title(i),
                color: layer_swatch(layout.layer(i).and_then(|l| l.color.as_deref()), i),
                follows: self.mode != Mode::Edit && i == keyboard_layer,
            })
            .collect();
        let heatmap = self.demo_heatmap.clone().or(real_heatmap);
        let advice_view = if self.mode == Mode::Heatmap { heatmap.as_ref().filter(|h| h.enabled).map(|h| advice_panel::build(layout, h, self.lang)) } else { None };
        let mut tiles = match self.mode {
            Mode::Edit => {
                let in_layer: Vec<usize> = edited.iter().filter(|(l, _)| *l == layer).map(|(_, i)| *i).collect();
                board::tiles(layout.layer(layer), key_count, &in_layer)
            }
            Mode::Live => board::with_pressed(board::tiles(layout.layer(layer), key_count, &[]), &pressed, &self.demo_pressed),
            Mode::Heatmap => {
                let base = board::tiles(layout.layer(layer), key_count, &[]);
                match heatmap.as_ref().filter(|h| h.enabled) {
                    Some(h) => board::with_heat(base, h, layer),
                    None => base,
                }
            }
        };
        if self.mode != Mode::Edit {
            tiles.iter_mut().for_each(|t| t.marked = false);
        }
        // Dati dell'ispettore, presi ora perché il layout è prestato dal nucleo.
        let lib_open = self.library.open && self.mode == Mode::Edit;
        let inspect = self.selected.filter(|i| self.mode == Mode::Edit && !lib_open && *i < key_count).map(|index| InspectorInput {
            layer,
            layer_title: layout.layer_title(layer),
            index,
            key: layout.layer(layer).and_then(|l| l.keys.get(index)).cloned().unwrap_or_default(),
            layer_color: layout.layer(layer).and_then(|l| l.color.clone()),
            swatch: palette_colors(&layout.revision.swatch, &layout.revision.layers.iter().filter_map(|l| l.color.clone()).collect::<Vec<_>>()),
            edited: edited.contains(&(layer, index)),
            layer_titles: layer_titles.clone(),
            macros: existing_macros(layout),
            lang: self.lang,
        });
        let mut inspector_events: Vec<InspectorEvent> = Vec::new();

        // Binario dei layer a sinistra; il resto dello schermo è della tastiera.
        let rail_rect = egui::Rect::from_min_max(
            egui::pos2(screen.min.x + tokens.space_lg, screen.min.y + tokens.space_md),
            egui::pos2(screen.min.x + tokens.space_lg + RAIL_W, screen.max.y - tokens.space_lg),
        );
        let view = RailView { cards: &cards, shown: layer, editable, model, lang: self.lang };
        let rail_events = layer_rail(ui, &mut self.glass, tokens, rail_rect, &view, &mut self.rail);
        let main = egui::Rect::from_min_max(egui::pos2(rail_rect.max.x, screen.min.y), screen.max);
        // Interruttore delle modalità, al centro in alto.
        let switch = switch_rect(main, tokens.space_md);
        let chosen = mode_switch(ui, &mut self.glass, tokens, switch, self.mode, !self.reduce_motion, self.lang);
        // Libreria: pulsante sempre visibile, cassetto a destra (solo in Modifica).
        let lib_button = egui::Rect::from_min_size(egui::pos2(screen.max.x - tokens.space_lg - BUTTON_W, screen.min.y + tokens.space_md), egui::vec2(BUTTON_W, BUTTON_H));
        let lib_toggled = toggle_button(ui, &mut self.glass, tokens, self.lang, lib_button, lib_open);
        let mut highlight: Vec<usize> = Vec::new();
        let mut library_events: Vec<LibraryEvent> = Vec::new();
        let mut combo_toggle: Option<(usize, keyboard_forge_domain::Combo)> = None;
        let lib_rect = egui::Rect::from_min_max(egui::pos2(screen.max.x - tokens.space_lg - LIBRARY_W, switch.max.y + tokens.space_sm), egui::pos2(screen.max.x - tokens.space_lg, screen.max.y - tokens.space_lg));
        let lib_t = anim::amount(ui.ctx(), ui.make_persistent_id("library-anim"), lib_open, self.reduce_motion);
        if lib_open {
            let macros = macro_uses(layout);
            let macro_users = macros.iter().map(|m| m.users.iter().map(|u| key_ref_text(layout, u, self.lang)).collect::<Vec<_>>().join(" · ")).collect();
            let dances = dance_keys(layout, self.lang);
            let dance_places = dances.iter().map(|d| key_ref_text(layout, &d.key, self.lang)).collect();
            let target = self.selected.filter(|i| *i < key_count).map(|index| {
                let key = KeyRef { layer, index };
                (key, key_ref_text(layout, &key, self.lang))
            });
            let own_keys = own_color_keys(layout, None);
            let combos = layout
                .revision
                .combos
                .iter()
                .enumerate()
                .map(|(i, c)| ComboRow {
                    combo: c.clone(),
                    title: combo_title(c, i),
                    keys: combo_keys(layout, c, self.lang),
                    action: combo_action(c, self.lang),
                    problem: combo_problem(layout, i).map(|p| kind_text(&p, self.lang)),
                })
                .collect();
            let layer_colors = (0..count)
                .map(|l| LayerColorRow {
                    title: layer_titles[l].clone(),
                    color: layout.layer(l).and_then(|x| x.color.clone()),
                    own_keys: own_keys.iter().filter(|k| k.layer == l).count(),
                })
                .collect();
            let input = LibraryInput {
                lang: self.lang,
                macros,
                macro_users,
                dances,
                dance_places,
                target,
                combos,
                layer_titles: layer_titles.clone(),
                shown_layer: layer,
                layer_colors,
                swatch: palette_colors(&layout.revision.swatch, &layout.revision.layers.iter().filter_map(|l| l.color.clone()).collect::<Vec<_>>()),
                own_color_keys: own_keys,
                config: layout.revision.config.clone(),
            };
            let slide = egui::vec2(anim::lift(lib_t), 0.0);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(ui.max_rect()));
            let out = library(&mut child, &mut self.glass, tokens, lib_rect.translate(slide), &input, &mut self.library, lib_t);
            highlight = indices_in_layer(&out.highlight, layer);
            library_events = out.events;
        }
        if !lib_open && lib_t > 0.0 {
            // Chiusura: il vetro del cassetto si dissolve (il contenuto è già sparito).
            self.glass.alpha = anim::alpha(lib_t);
            self.glass.pane(ui.painter(), lib_rect.translate(egui::vec2(anim::lift(lib_t), 0.0)), tokens.radius_panel, None, ppp);
            self.glass.alpha = 1.0;
        }
        // Seconda riga: comandi della heatmap.
        let mut new_layer = layer;
        let mut heat_action: Option<bool> = None;
        let mut clear_heat = false;
        let mut advice_action: Option<AdviceAction> = None;
        let row_y = switch.max.y + tokens.space_sm;
        let top_h = row_y - screen.min.y + 40.0;
        let bar = egui::Rect::from_min_size(egui::pos2(main.min.x + tokens.space_lg, row_y), egui::vec2(main.width() - 2.0 * tokens.space_lg, 36.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            if self.mode == Mode::Heatmap && heatmap.as_ref().is_some_and(|h| h.enabled) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(text(Text::HeatOff, self.lang)).clicked() {
                        heat_action = Some(false);
                    }
                    if ui.button(text(Text::HeatReset, self.lang)).clicked() {
                        clear_heat = true;
                    }
                });
            }
        });
        // Layer chiesto da un comando (tasti 1-9 o palette).
        if let Some(n) = self.pending_layer.take().filter(|n| *n < count) {
            new_layer = n;
        }

        // Heatmap spenta: spiegazione e pulsante al posto della tastiera.
        let heat_off = self.mode == Mode::Heatmap && !heatmap.as_ref().is_some_and(|h| h.enabled);
        if heat_off {
            let intro = if heatmap.is_some() {
                text(Text::HeatIntro, self.lang)
            } else {
                text(Text::HeatNoLayout, self.lang)
            };
            if self.notice(ui, tokens, intro, heatmap.is_some().then_some(text(Text::HeatOn, self.lang))) {
                heat_action = Some(true);
            }
        } else {
            // Tastiera in un pannello di vetro, centrata nello spazio rimasto.
            let pad = tokens.space_lg;
            let caption_h = if self.mode == Mode::Heatmap { 30.0 } else { 0.0 };
            let lib_ease = if self.reduce_motion { if lib_open { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_with_time(ui.make_persistent_id("library-room"), lib_open, 0.18) };
            let lib_room = (LIBRARY_W + tokens.space_sm) * lib_ease;
            let advice_room = if advice_view.is_some() { crate::advice::WIDTH + tokens.space_sm } else { 0.0 };
            let area = egui::Rect::from_min_max(egui::pos2(main.min.x + tokens.space_lg, screen.min.y + top_h + tokens.space_sm), screen.max - egui::vec2(tokens.space_lg + lib_room + advice_room, tokens.space_lg));
            // Con l'ispettore aperto la tastiera si rimpicciolisce e si sposta, per lasciargli
            // una colonna accanto (dalla parte del tasto) invece di coprire i tasti.
            let strip = crate::inspector::WIDTH + tokens.space_sm;
            let open = inspect.is_some();
            let ease = if self.reduce_motion { if open { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_with_time(ui.make_persistent_id("inspector-room"), open, 0.18) };
            if let Some(input) = &inspect {
                let full = board::fit_unit(model, area.width() - 2.0 * pad, area.height() - 2.0 * pad - caption_h);
                let (_, r) = board::tile_rects(model, full);
                let ((bw, _), _) = board::tile_rects(model, full);
                self.inspector_left = r.get(input.index).is_none_or(|k| k.x + k.w / 2.0 < bw / 2.0);
            }
            let insp_t = anim::amount(ui.ctx(), ui.make_persistent_id("inspector-anim"), open, self.reduce_motion);
            if !open && insp_t > 0.0 {
                if let Some(panel) = self.last_panel {
                    self.glass.alpha = anim::alpha(insp_t);
                    self.glass.pane(ui.painter(), panel.translate(egui::vec2(0.0, anim::lift(insp_t))), tokens.radius_panel, None, ppp);
                    self.glass.alpha = 1.0;
                }
            }
            let room = strip * ease;
            let region = if self.inspector_left {
                egui::Rect::from_min_max(egui::pos2(area.min.x + room, area.min.y), area.max)
            } else {
                egui::Rect::from_min_max(area.min, egui::pos2(area.max.x - room, area.max.y))
            };
            let unit = board::fit_unit(model, region.width() - 2.0 * pad, region.height() - 2.0 * pad - caption_h);
            let ((bw, bh), _) = board::tile_rects(model, unit);
            let pane = egui::Rect::from_center_size(region.center(), egui::vec2(bw + 2.0 * pad, bh + 2.0 * pad + caption_h));
            self.glass.pane(ui.painter(), pane, tokens.radius_panel, None, ppp);
            let origin = pane.min + egui::vec2(pad, pad);
            let fade = match self.layer_changed_at {
                Some(t0) => board::layer_fade((time - t0) as f32, self.reduce_motion),
                None => 1.0,
            };
            let hover_secs = if self.reduce_motion { 0.0 } else { 0.12 };
            let selected = if self.mode == Mode::Edit { self.selected.filter(|i| *i < key_count) } else { None };
            if let Some(view) = &advice_view {
                let panel = egui::Rect::from_min_max(egui::pos2(area.max.x + tokens.space_sm, area.min.y), screen.max - egui::vec2(tokens.space_lg, tokens.space_lg));
                advice_action = crate::advice::advice_panel(ui, &mut self.glass, tokens, panel, view, self.lang);
            }
            let tiles = board::with_highlight(tiles, &highlight);
            let clicked = keys::keyboard(ui, tokens, model, &tiles, origin, unit, selected, fade, hover_secs);
            let caption_pos = egui::pos2(pane.center().x, pane.max.y - pad * 0.5 - caption_h * 0.4);
            if self.mode == Mode::Heatmap {
                if let Some(h) = &heatmap {
                    let text = msg(&Msg::HeatPresses { count: h.total(layer) as usize }, self.lang);
                    ui.painter().text(caption_pos, egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(16.0), tokens.text_secondary);
                    heat_legend(ui, tokens, egui::pos2(pane.max.x - pad, caption_pos.y), h.scale_max());
                }
            }
            if fade < 1.0 {
                ui.ctx().request_repaint();
            }
            if let (Some(i), Mode::Edit) = (clicked, self.mode) {
                // Con una combo scelta nella Libreria, il clic ne cambia i tasti invece di selezionare.
                match self.library.editing_combo().filter(|c| lib_open && *c < layout.revision.combos.len()) {
                    Some(ci) => combo_toggle = Some((ci, toggle_combo_key(&layout.revision.combos[ci], layer, i))),
                    None => self.selected = Some(i),
                }
            }
            // Ispettore accanto al tasto scelto; un clic fuori (non su un tasto) lo chiude.
            if let Some(input) = &inspect {
                let (_, rects) = board::tile_rects(model, unit);
                if let Some(r) = rects.get(input.index) {
                    let key_rect = egui::Rect::from_min_size(origin + egui::vec2(r.x, r.y), egui::vec2(r.w, r.h));
                    let tile_rects: Vec<egui::Rect> = rects.iter().map(|t| egui::Rect::from_min_size(origin + egui::vec2(t.x, t.y), egui::vec2(t.w, t.h))).collect();
                    let at = Where { key: key_rect, tiles: &tile_rects, board: pane, avoid: &[rail_rect, switch], bounds: screen.shrink(tokens.space_sm), gap: tokens.space_sm };
                    let panel = panel_rect(&at, inspector_height(&self.inspector, input));
                    draw_link(ui, tokens, panel, key_rect, &tile_rects);
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(ui.max_rect()));
                    inspector_events = inspector(&mut child, &mut self.glass, tokens, panel.translate(egui::vec2(0.0, anim::lift(insp_t))), input, &mut self.inspector, insp_t);
                    self.last_panel = Some(panel);
                    let outside = ui.ctx().input(|i| i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|p| !panel.contains(p)));
                    // Un clic sul binario dei layer o sull'interruttore non chiude l'ispettore.
                    let on_chrome = ui.ctx().input(|i| i.pointer.interact_pos().is_some_and(|p| rail_rect.contains(p) || switch.contains(p)));
                    if outside && !on_chrome && clicked.is_none() && inspector_events.is_empty() {
                        self.selected = None;
                    }
                }
            }
        }

        // Effetti sul nucleo e sulla vista, dopo il disegno.
        let mut dialog_event = layer_dialog(ui.ctx(), &mut self.dialog, tokens, self.lang, &|i| layer_titles.get(i).cloned().unwrap_or_default());
        for event in rail_events {
            match event {
                RailEvent::Pick(i) => new_layer = i,
                other => self.apply_rail(other, count),
            }
        }
        if let Some(event) = dialog_event.take() {
            self.apply_rail(event, count);
        }
        if let Some(input) = &inspect {
            for event in inspector_events {
                match event {
                    InspectorEvent::Edit(edit) => self.core.edit_key(input.layer, input.index, edit),
                    InspectorEvent::Revert => self.core.revert_key(input.layer, input.index),
                }
            }
        }
        if lib_toggled {
            self.toggle_library();
        }
        for event in library_events {
            match event {
                LibraryEvent::SetMacro { targets, macro_ } => {
                    for t in targets {
                        self.core.edit_key(t.layer, t.index, KeyEdit::SetMacro(macro_.clone()));
                    }
                }
                LibraryEvent::NewMacro(key) => self.core.edit_key(key.layer, key.index, KeyEdit::SetMacro(Some(new_macro()))),
                LibraryEvent::JumpToKey(key) => {
                    self.library.open = false;
                    self.layer = key.layer;
                    self.selected = Some(key.index);
                    self.inspector = InspectorState { tab: Tab::DoubleTap, ..Default::default() };
                    new_layer = key.layer;
                }
                LibraryEvent::AddCombo(layer) => self.core.add_combo(new_combo(layer)),
                LibraryEvent::ReplaceCombo(i, combo) => self.core.replace_combo(i, combo),
                LibraryEvent::RemoveCombo(i) => self.core.remove_combo(i),
                LibraryEvent::SetLayerColor(l, color) => self.core.set_layer_color(l, color),
                LibraryEvent::SetConfig(config) => self.core.set_firmware_config(config),
                LibraryEvent::ShowLayer(l) => new_layer = l,
                LibraryEvent::Close => self.library.open = false,
            }
        }
        if let Some((i, combo)) = combo_toggle {
            self.core.replace_combo(i, combo);
        }
        match heat_action {
            Some(on) => self.core.set_heatmap_enabled(on),
            None if clear_heat => self.core.clear_heatmap(),
            None => {}
        }
        if let Some(mode) = chosen {
            self.mode = mode;
            self.selected = None;
        }
        match advice_action {
            // Apre l'ispettore sul tasto, nel suo layer (l'ispettore c'è solo in Modifica).
            Some(AdviceAction::OpenKey { layer: l, index }) => {
                self.mode = Mode::Edit;
                self.library.open = false;
                self.layer = l;
                self.selected = Some(index);
                self.inspector = InspectorState::default();
                new_layer = l;
            }
            Some(AdviceAction::ShowLayer(l)) => new_layer = l,
            None => {}
        }
        if new_layer != layer {
            match self.mode {
                Mode::Edit => self.layer = new_layer,
                Mode::Live | Mode::Heatmap => self.viewed = Some(new_layer),
            }
        }
        let shown = shown_layer(self.mode, self.layer, self.viewed, keyboard_layer, count);
        if self.prev_shown.is_some_and(|p| p != shown) {
            self.layer_changed_at = Some(time);
            // In Modifica il tasto resta selezionato nel nuovo layer (l'ispettore resta aperto).
            if self.mode != Mode::Edit {
                self.selected = None;
            }
        }
        self.prev_shown = Some(shown);
    }
}

impl GlassApp {
    /// Apre o chiude la Libreria; da Live e Heatmap passa a Modifica e la apre.
    fn toggle_library(&mut self) {
        if self.mode != Mode::Edit {
            self.mode = Mode::Edit;
            self.library.open = true;
        } else {
            self.library.open = !self.library.open;
        }
    }

    /// Ciò che serve a decidere quali comandi sono disponibili ora.
    fn command_context(&self) -> CommandContext {
        let snap = self.core.snapshot();
        let connected = snap.connected.is_some();
        let layout = snap.draft.or(snap.layout);
        let building = matches!(snap.build, BuildStatus::Building(_));
        let step_busy = snap.flash.is_some_and(|f| !matches!(f.step, FlashStep::Complete | FlashStep::Failed(_)));
        let busy = building || step_busy || self.flash.open;
        CommandContext {
            connected,
            has_draft: connected && snap.draft.is_some(),
            mode: self.mode,
            layer_titles: if connected { layout.map(|l| (0..l.layer_count()).map(|i| l.layer_title(i)).collect()).unwrap_or_default() } else { Vec::new() },
            edited: self.core.edited_count(),
            has_selection: self.selected.is_some() && self.mode == Mode::Edit,
            library_open: self.library.open && self.mode == Mode::Edit,
            theme: self.core.settings().theme,
            language: self.core.settings().language,
            reduce_motion: self.core.settings().reduce_motion,
            solid_glass: self.core.settings().solid_glass,
            flash_blocked: flash_blocked_reason(connected, self.core.can_export_qmk(), busy, self.lang),
            can_flash_file: !busy,
        }
    }

    /// Esegue un comando della palette o di una scorciatoia.
    fn run_command(&mut self, command: Command) {
        match command {
            Command::OpenPalette => self.palette = PaletteState::opened(""),
            Command::SetMode(mode) => {
                self.mode = mode;
                self.selected = None;
            }
            Command::GoToLayer(n) => self.pending_layer = Some(n),
            Command::AddLayer => {
                let count = self.core.snapshot().draft.map_or(0, |l| l.layer_count());
                self.mode = Mode::Edit;
                self.apply_rail(RailEvent::Add, count);
            }
            Command::ToggleLibrary => self.toggle_library(),
            Command::OpenLibrary(section) => {
                self.mode = Mode::Edit;
                self.library.open = true;
                self.library.section = match section {
                    LibrarySection::Macros => LibSection::Macros,
                    LibrarySection::Combos => LibSection::Combos,
                    LibrarySection::Dances => LibSection::Dances,
                    LibrarySection::Colors => LibSection::Colors,
                    LibrarySection::Settings => LibSection::Settings,
                };
            }
            Command::Flash => self.start_build(),
            Command::FlashFile => self.start_file_flash(),
            Command::OpenSheet(kind) => self.open_sheet(kind),
            Command::SetTheme(theme) => self.core.update_settings(|s| apply_setting(s, SettingChange::Theme(theme))),
            Command::SetLanguage(l) => self.core.update_settings(|s| apply_setting(s, SettingChange::Language(l))),
            Command::SetReduceMotion(v) => self.core.update_settings(|s| apply_setting(s, SettingChange::ReduceMotion(v))),
            Command::SetSolidGlass(v) => self.core.update_settings(|s| apply_setting(s, SettingChange::SolidGlass(v))),
            Command::Deselect => self.selected = None,
            Command::Quit => self.quit_now(),
            Command::RevertAll => {
                self.core.revert_all_edits();
                self.selected = None;
            }
        }
    }

    /// Scorciatoie da tastiera. Quelle senza Ctrl non scattano con un campo di testo in
    /// primo piano, né mentre il selettore ascolta; con un foglio aperto non scatta nulla.
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let palette_chord = commands::shortcut_of(Command::OpenPalette);
        let palette_pressed = palette_chord.is_some_and(|s| palette::pressed(ctx, &s));
        if self.palette.open {
            if palette_pressed {
                self.palette.open = false;
            }
            return;
        }
        let modal = self.sheet.is_some() || self.flash.open || self.fatal.is_some() || self.dialog != LayerDialog::Closed;
        if modal {
            return;
        }
        if palette_pressed {
            self.palette = PaletteState::opened("");
            return;
        }
        if ctx.egui_wants_keyboard_input() || self.inspector.listening {
            return;
        }
        let items = commands::all(&self.command_context(), self.lang);
        for (command, shortcut) in SHORTCUTS {
            if *command == Command::OpenPalette || !items.iter().any(|i| i.command == *command && i.enabled()) {
                continue;
            }
            // Il menu del dock chiude da sé con Esc.
            if *command == Command::Deselect && self.dock.menu_open {
                continue;
            }
            if shortcut.active_in(self.mode) && palette::pressed(ctx, shortcut) {
                self.run_command(*command);
            }
        }
    }

    /// Palette comandi, se aperta; applica gli eventi.
    fn show_palette(&mut self, ctx: &egui::Context, tokens: &Tokens) {
        let t = anim::amount(ctx, egui::Id::unique("palette-anim"), self.palette.open, self.reduce_motion);
        if !self.palette.open {
            if t > 0.0 {
                // Chiusa da poco: si dissolve con il testo di prima, senza dargli ascolto.
                let items = commands::all(&self.command_context(), self.lang);
                let mut ghost = self.palette_ghost.clone();
                palette::palette(ctx, &mut self.glass, tokens, &items, &mut ghost, t, false, self.lang);
            }
            return;
        }
        self.palette_ghost = self.palette.clone();
        let items = commands::all(&self.command_context(), self.lang);
        for event in palette::palette(ctx, &mut self.glass, tokens, &items, &mut self.palette, t, true, self.lang) {
            self.palette.open = false;
            if let PaletteEvent::Run(command) = event {
                self.palette = PaletteState::default();
                self.run_command(command);
            }
        }
        // Un comando che chiede conferma tiene la palette aperta.
        if self.palette.armed.is_some() {
            self.palette.open = true;
        }
    }

    /// Nome del layer dell'errore del generatore, se è su un tasto.
    fn problem_layer_title(&self, build: &BuildStatus) -> Option<String> {
        let BuildStatus::Failed(BuildFailure::Generator(problem)) = build else { return None };
        let (ProblemPlace::Key { layer, .. } | ProblemPlace::Macro { layer, .. }) = problem.place else { return None };
        let snap = self.core.snapshot();
        let layout = snap.draft.or(snap.layout)?;
        layout.revision.layers.get(layer).map(|l| l.display_title())
    }

    /// Dock in basso e, se aperto, foglio del flash; applica gli eventi.
    fn dock_and_sheet(&mut self, ui: &mut egui::Ui, tokens: &Tokens, time: f64) {
        let snap = self.core.snapshot();
        let keyboard = snap.connected.map(|c| c.device.friendly_name.clone()).or_else(|| snap.flash.and_then(|f| f.target.as_ref().map(|d| d.friendly_name.clone())));
        let connected = snap.connected.is_some();
        let (build, step) = match &self.flash.forced {
            Some(f) => (f.build.clone(), f.step.clone()),
            None => (snap.build.clone(), snap.flash.map(|f| f.step.clone())),
        };
        let building = matches!(build, BuildStatus::Building(_));
        let busy = building || step.as_ref().is_some_and(|s| !matches!(s, FlashStep::Complete | FlashStep::Failed(_))) || self.flash.open;
        let counts = self.core.change_counts();
        let changes = changes_text(counts.total(), self.lang);
        let changes_hint = changes_detail(counts.keys, counts.combos, counts.layers, counts.settings, self.lang);
        let keyboard_name = keyboard_text(keyboard.as_deref(), self.lang);
        let input = DockInput {
            keyboard: &keyboard_name,
            connected,
            changes: if connected { &changes } else { "" },
            changes_hint: changes_hint.as_deref().filter(|_| connected),
            ring: ring(&build, step.as_ref()),
            busy,
            blocked: flash_blocked_reason(connected, self.core.can_export_qmk(), busy, self.lang),
            can_flash_file: !busy,
            time,
            reduce_motion: self.reduce_motion,
            lang: self.lang,
        };
        let full = ui.max_rect();
        let events = dock(ui, &mut self.glass, tokens, full, &input, &mut self.dock);
        for event in events {
            match event {
                DockEvent::Flash => self.start_build(),
                DockEvent::FlashFile => self.start_file_flash(),
                DockEvent::OpenSheet(kind) => self.open_sheet(kind),
                DockEvent::OpenPalette => self.palette = PaletteState::opened(""),
                DockEvent::Quit => self.quit_now(),
            }
        }
        if let Some(event) = self.fatal.clone() {
            let message = keyboard_forge_presentation::log_text::log_text(&event, self.lang);
            for event in fatal_sheet(ui.ctx(), &mut self.glass, tokens, &message, self.fatal_copied, self.lang) {
                match event {
                    FatalEvent::CopyLogs => {
                        ui.ctx().copy_text(keyboard_forge_presentation::log_text::logs_text(self.core.logs(), self.lang));
                        self.fatal_copied = true;
                    }
                    FatalEvent::Dismiss => {
                        self.fatal = None;
                        self.fatal_copied = false;
                    }
                }
            }
            return;
        }
        if !self.flash.open {
            self.show_sheet(ui.ctx(), tokens);
            return;
        }
        let snap = self.core.snapshot();
        let layer_title = self.problem_layer_title(&build);
        let session = snap.flash;
        let (has_bootloader, model, format) = match &self.flash.forced {
            Some(f) => (!matches!(f.step, None | Some(FlashStep::WaitingForBootloader)), KeyboardModel::Voyager, "bin".to_owned()),
            None => {
                let model = session
                    .and_then(|s| s.target.as_ref().map(|d| d.model).filter(|m| m.has_layout()).or(s.bootloader.as_ref().map(|d| d.model)))
                    .unwrap_or(KeyboardModel::Unknown);
                (session.is_some_and(|s| s.bootloader.is_some()), model, self.core.flash_format().map_or("bin", |f| f.extension()).to_owned())
            }
        };
        let sheet = SheetInput { build: &build, step: step.as_ref(), has_bootloader, model, format: &format, built: self.flash.built, picking: self.firmware_pick.is_some(), problem_layer: layer_title.as_deref(), lang: self.lang };
        let events = flash_sheet(ui.ctx(), &mut self.glass, tokens, &sheet);
        for event in events {
            match event {
                FlashEvent::Build => self.start_build(),
                FlashEvent::Retry => {
                    self.flash.forced = None;
                    self.core.start_flash(None);
                }
                FlashEvent::Close => self.close_flash(),
                FlashEvent::PickFirmware => self.start_pick_firmware(ui.ctx().clone()),
                FlashEvent::GoTo(place) => self.go_to_problem(place),
            }
        }
    }

    /// Foglio del menu, se aperto; applica gli eventi.
    fn show_sheet(&mut self, ctx: &egui::Context, tokens: &Tokens) {
        if let Some(kind) = self.sheet {
            self.last_sheet = Some(kind);
        }
        let t = anim::amount(ctx, egui::Id::unique("sheet-anim"), self.sheet.is_some(), self.reduce_motion);
        // Chiuso da poco: si ridisegna mentre si dissolve, senza dargli ascolto.
        let live = self.sheet.is_some();
        let Some(kind) = self.sheet.or(self.last_sheet.filter(|_| t > 0.0)) else { return };
        let snap = self.core.snapshot();
        let titles: Vec<String> = snap.layout.map(|l| (0..l.layer_count()).map(|i| l.layer_title(i)).collect()).unwrap_or_default();
        let versions = if snap.layout.is_some() { self.core.flash_history() } else { Vec::new() };
        let logs: Vec<&keyboard_forge_application::LogEntry> = self.core.logs().rev().collect();
        let data = SheetData {
            lang: self.lang,
            versions: &versions,
            has_layout: snap.layout.is_some(),
            edited: self.core.edited_count(),
            logs: &logs,
            smart: snap.layout.is_some().then_some(snap.smart_layers),
            layer_titles: &titles,
            settings: self.core.settings(),
            autostart: self.core.autostart_enabled(),
            api_running: self.core.api_running(),
            version: self.core.version(),
            signed_in_as: snap.signed_in_as,
        };
        let events = sheet(ctx, &mut self.glass, tokens, kind, &data, &mut self.sheet_state, t);
        for event in events.into_iter().filter(|_| live) {
            self.apply_sheet_event(ctx, event);
        }
    }

    fn apply_sheet_event(&mut self, ctx: &egui::Context, event: SheetEvent) {
        match event {
            SheetEvent::Close => self.sheet = None,
            SheetEvent::ReopenVersion(id) => {
                self.core.reopen_version(&id);
                self.mode = Mode::Edit;
                self.selected = None;
                self.sheet = None;
            }
            SheetEvent::CopyLogs => {
                ctx.copy_text(keyboard_forge_presentation::log_text::logs_text(self.core.logs(), self.lang));
                self.sheet_state.copied_logs = true;
            }
            SheetEvent::SmartEnabled(on) => self.core.set_smart_layers_enabled(on),
            SheetEvent::Overlay(on) => self.core.set_overlay(on),
            SheetEvent::OverlayLook(look) => self.core.set_overlay_appearance(look),
            SheetEvent::AddBinding { app, layer } => self.core.add_smart_layer_binding(app, layer),
            SheetEvent::RemoveBinding(id) => self.core.remove_smart_layer_binding(id),
            SheetEvent::RefreshApps => self.sheet_state.running_apps = self.core.running_apps(),
            SheetEvent::Setting(change) => self.core.update_settings(|s| apply_setting(s, change)),
            SheetEvent::Autostart(on) => self.core.set_autostart(on),
            SheetEvent::SavePort(text) => match keyboard_forge_domain::settings::parse_port(&text) {
                Some(p) => self.core.update_settings(|s| s.api_port = p),
                None => self.core.log(keyboard_forge_domain::LogLevel::Warning, keyboard_forge_application::LogEvent::InvalidPort { text: text.to_string() }),
            },
            SheetEvent::CheckUpdates => self.sheet_state.update_message = Some(update_text(self.core.check_for_updates(), self.lang)),
            SheetEvent::ResetData => self.core.reset_data(),
            SheetEvent::SignIn(code) => {
                self.sheet_state.busy = true;
                self.sheet_state.error = None;
                self.core.sign_in(code);
            }
            SheetEvent::SignOut => self.core.sign_out(),
            SheetEvent::OpenUrl(url) => ctx.open_url(egui::OpenUrl::new_tab(url)),
        }
    }

    /// «Flasha»: compila la bozza e apre il foglio.
    fn start_build(&mut self) {
        self.flash.forced = None;
        self.core.build_and_flash();
        if !matches!(self.core.snapshot().build, BuildStatus::Idle) {
            self.flash.open = true;
            self.flash.built = false; // FlashStarted lo segna a compilazione finita
        }
    }

    /// «Flasha un file»: parte dalla tastiera collegata (o da nulla) e apre il foglio.
    fn start_file_flash(&mut self) {
        let device = self.core.snapshot().connected.map(|c| c.device.clone());
        self.core.start_flash(device);
        self.flash = FlashView { open: true, ..FlashView::default() };
    }

    /// Annulla o chiude: durante la scrittura il nucleo non si lascia interrompere.
    fn close_flash(&mut self) {
        self.core.cancel_flash();
        if self.core.snapshot().flash.is_none() {
            self.flash.close();
        }
    }

    /// Chiude il foglio e porta dove indica l'errore: il tasto scelto, con l'ispettore aperto.
    fn go_to_problem(&mut self, place: ProblemPlace) {
        match place {
            ProblemPlace::Key { layer, index } | ProblemPlace::Macro { layer, index } => {
                self.mode = Mode::Edit;
                self.layer = layer;
                self.selected = Some(index);
                self.library.open = false;
                self.inspector = InspectorState::default();
            }
            ProblemPlace::Combo(_) | ProblemPlace::Settings => {
                self.mode = Mode::Edit;
                self.library.open = true;
            }
            ProblemPlace::None => return,
        }
        self.close_flash();
    }

    fn start_pick_firmware(&mut self, ctx: egui::Context) {
        if self.firmware_pick.is_some() {
            return;
        }
        let format = self.core.flash_format();
        let lang = self.lang;
        let (ext, label) = format.map_or(("bin", "Firmware".to_owned()), |f| (f.extension(), f.dialog_label()));
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let file = rfd::FileDialog::new().set_title(text(Text::SheetChooseFirmware, lang)).add_filter(label, &[ext]).pick_file();
            let _ = tx.send(file);
            ctx.request_repaint();
        });
        self.firmware_pick = Some(rx);
    }

    /// Se il file è stato scelto, lo scrive (la tastiera è già in reset).
    fn poll_firmware(&mut self) {
        let Some(rx) = &self.firmware_pick else { return };
        let file: Option<PathBuf> = match rx.try_recv() {
            Ok(file) => file,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
        };
        self.firmware_pick = None;
        if let Some(file) = file {
            self.core.flash_firmware(file);
        }
    }
}

/// Legenda piccola della scala: sfumata dal freddo al caldo, da 0 al massimo.
fn heat_legend(ui: &egui::Ui, tokens: &Tokens, right_center: egui::Pos2, max: u32) {
    let (w, h) = (110.0, 10.0);
    let bar = egui::Rect::from_min_size(egui::pos2(right_center.x - 44.0 - w, right_center.y - h / 2.0), egui::vec2(w, h));
    let rgb = |c: (u8, u8, u8)| egui::Color32::from_rgb(c.0, c.1, c.2);
    let mut mesh = egui::Mesh::default();
    for (x, c) in [(bar.min.x, COLD), (bar.max.x, HOT)] {
        mesh.colored_vertex(egui::pos2(x, bar.min.y), rgb(c));
        mesh.colored_vertex(egui::pos2(x, bar.max.y), rgb(c));
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    let painter = ui.painter();
    painter.add(egui::Shape::mesh(mesh));
    painter.rect_stroke(bar, egui::CornerRadius::same(2), egui::Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.5)), egui::StrokeKind::Outside);
    let font = egui::FontId::proportional(13.0);
    painter.text(egui::pos2(bar.min.x - 6.0, bar.center().y), egui::Align2::RIGHT_CENTER, "0", font.clone(), tokens.text_secondary);
    painter.text(egui::pos2(bar.max.x + 6.0, bar.center().y), egui::Align2::LEFT_CENTER, max.to_string(), font, tokens.text_secondary);
}

impl GlassApp {
    /// «Esci»: segna la richiesta e chiude la finestra.
    fn quit_now(&mut self) {
        self.quit.set(true);
        self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Comandi del socket di controllo: `show` porta la finestra in primo piano.
    fn poll_commands(&mut self, ctx: &egui::Context) {
        let Some(commands) = &self.commands else { return };
        let lines: Vec<String> = commands.lock().map(|rx| rx.try_iter().collect()).unwrap_or_default();
        for line in lines {
            if line == "show" {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            } else {
                self.core.overlay_command(&line);
            }
        }
    }
}

impl eframe::App for GlassApp {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        let ctx = &ctx;
        self.core.pump();
        self.poll_commands(ctx);
        for event in self.core.take_ui_events() {
            match event {
                UiEvent::FlashStarted => self.flash.started(),
                UiEvent::Fatal(event) => self.fatal = Some(event),
                // Layout privato: il foglio di Oryx chiede il codice.
                UiEvent::NeedsSignIn => self.open_sheet(Sheet::Oryx),
                UiEvent::SignedIn(_) if self.sheet == Some(Sheet::Oryx) => self.sheet = None,
                UiEvent::SignInFailed(error) => {
                    self.sheet_state.busy = false;
                    self.sheet_state.error = Some(error);
                }
                _ => {}
            }
        }
        self.poll_firmware();
        self.lang = Lang::resolve(self.core.settings().language, self.env_locale.as_deref());
        let system = ctx.system_theme().or_else(|| Some(ctx.options(|o| o.fallback_theme)));
        let theme = resolve_theme(self.core.settings().theme, system);
        if self.applied != Some(theme) {
            apply_style(ctx, theme);
            self.glass.theme = theme;
            self.applied = Some(theme);
        }
        let settings = self.core.settings();
        self.reduce_motion = self.reduce_env || settings.reduce_motion;
        self.glass.mode = glass_mode(self.gpu, self.solid_env || settings.solid_glass);
        let time = ctx.input(|i| i.time);
        let tokens = Tokens::of(theme);
        self.handle_shortcuts(ctx);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(root, |ui| {
            self.glass.backdrop(ui, time as f32);
            self.board_view(ui, &tokens, time);
            self.dock_and_sheet(ui, &tokens, time);
            self.show_palette(ctx, &tokens);
        });
        self.pending_layer = None;
        ctx.request_repaint_after(BACKDROP_REPAINT);
    }
}

/// Apre la finestra e, alla chiusura, restituisce il nucleo (`Some`) così si può riaprirla.
/// `None` solo se la finestra non è mai nata (errore restituito). Il `bool` è vero se l'utente
/// ha scelto «Esci» (il programma deve finire, non andare in background).
pub fn run_returning(core: Forge, options: GlassOptions) -> (Option<Forge>, anyhow::Result<()>, bool) {
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let quit = QuitFlag::default();
    let result = {
        let slot = slot.clone();
        let quit = quit.clone();
        let creator: eframe::AppCreator<'_> = Box::new(move |cc| Ok(Box::new(GlassApp::with_slot(cc, core, options, Some(slot), quit))));
        run_window(creator)
    };
    let core = slot.borrow_mut().take();
    (core, result, quit.get())
}

fn run_window(creator: eframe::AppCreator<'_>) -> anyhow::Result<()> {
    let viewport = egui::ViewportBuilder::default()
        .with_title("Keyboard Forge")
        .with_app_id("keyboard-forge")
        .with_inner_size([WINDOW_SIZE.0, WINDOW_SIZE.1])
        .with_min_inner_size([MIN_SIZE.0, MIN_SIZE.1]);
    let native = eframe::NativeOptions { viewport, run_and_return: true, ..Default::default() };
    eframe::run_native("Keyboard Forge", native, creator).map_err(|e| anyhow::anyhow!("finestra: {e}"))
}

pub fn run(core: Forge, options: GlassOptions) -> anyhow::Result<()> {
    let viewport = egui::ViewportBuilder::default()
        .with_title("Keyboard Forge")
        .with_app_id("keyboard-forge")
        .with_inner_size([WINDOW_SIZE.0, WINDOW_SIZE.1])
        .with_min_inner_size([MIN_SIZE.0, MIN_SIZE.1]);
    let native = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("Keyboard Forge", native, Box::new(move |cc| Ok(Box::new(GlassApp::new(cc, core, options)))))
        .map_err(|e| anyhow::anyhow!("finestra: {e}"))
}

/// Rende la finestra fuori schermo e salva il PNG. Fuori schermo non c'è un tema di
/// sistema: con «Sistema» vale il chiaro, o lo scuro con FORGE_SHOT_THEME=dark.
pub fn screenshot(core: Forge, output: &Path, options: GlassOptions) -> anyhow::Result<()> {
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::Vec2::new(WINDOW_SIZE.0, WINDOW_SIZE.1))
        .wgpu()
        .build_eframe(|cc| {
            let dark = std::env::var("FORGE_SHOT_THEME").is_ok_and(|v| v == "dark");
            cc.egui_ctx.options_mut(|o| o.fallback_theme = if dark { egui::Theme::Dark } else { egui::Theme::Light });
            GlassApp::new(cc, core, options)
        });
    for _ in 0..10 {
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    let image = harness.render().map_err(|e| anyhow::anyhow!("render fuori schermo: {e}"))?;
    if let Some(dir) = output.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    image.save(output)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_glass_when_asked_or_without_gpu() {
        assert_eq!(glass_mode(true, false), GlassMode::Blur);
        assert_eq!(glass_mode(true, true), GlassMode::Solid);
        assert_eq!(glass_mode(false, false), GlassMode::Solid);
    }

    #[test]
    fn theme_follows_choice_or_system() {
        use egui::Theme as E;
        assert_eq!(resolve_theme(ThemePreference::Dark, Some(E::Light)), Theme::Dark);
        assert_eq!(resolve_theme(ThemePreference::Light, Some(E::Dark)), Theme::Light);
        assert_eq!(resolve_theme(ThemePreference::System, Some(E::Dark)), Theme::Dark);
        assert_eq!(resolve_theme(ThemePreference::System, None), Theme::Light);
    }
}
