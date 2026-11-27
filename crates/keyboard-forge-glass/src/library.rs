//! Libreria: cassetto di vetro a destra con Macro, Combo, Tap dance, Colori e
//! Impostazioni della tastiera. Disegna soltanto: restituisce eventi e i tasti
//! da evidenziare; li applica `GlassApp` tramite `Forge`.
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use keyboard_forge_domain::keycodes;
use keyboard_forge_domain::qmk_source::is_macro_step;
use keyboard_forge_domain::editing::{takes_modifiers, KeyChoice, AUTOSHIFT_TIMEOUT_RANGE, RGB_BRI_STEP_RANGE, RGB_TIMEOUT_MAX};
use keyboard_forge_domain::keycodes::LAYER_CODES;
use keyboard_forge_domain::layout::VOYAGER_ANIMATIONS;
use keyboard_forge_domain::{Combo, FirmwareConfig, Macro, Modifier};
use keyboard_forge_presentation::i18n::{msg, text, Lang, Msg, Text};
use keyboard_forge_presentation::combos::{combo_refs, layer_kind_code, layer_kind_name, layer_kind_of, with_layer, with_modifier, with_name, with_trigger, MAX_COMBO_KEYS};
use keyboard_forge_presentation::keyboard_settings::{animation_label, animations_on, timeout_note, with_animation};
use keyboard_forge_presentation::library::{
    append_step, append_text, layer_color_summary, macro_name, move_step, remove_step, rename_macro, set_step_code, set_step_delay,
    toggle_step_modifier, DanceUse, KeyRef, MacroUse, MAX_DELAY_MS,
};
use keyboard_forge_presentation::picker_logic::display;

use crate::inspector::parse;
use crate::style::secondary_button;
use crate::{Glass, Tokens};

/// Larghezza del cassetto.
pub const WIDTH: f32 = 330.0;
/// Pulsante che lo apre e lo chiude.
pub const BUTTON_W: f32 = 132.0;
pub const BUTTON_H: f32 = 38.0;
const PAD: f32 = 14.0;

/// Sezioni della libreria.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Macros,
    Combos,
    Dances,
    Colors,
    Settings,
}

impl Section {
    pub const ALL: [Section; 5] = [Section::Macros, Section::Combos, Section::Dances, Section::Colors, Section::Settings];
    pub fn name(self, lang: Lang) -> &'static str {
        text(
            match self {
                Section::Macros => Text::LibMacros,
                Section::Combos => Text::LibCombos,
                Section::Dances => Text::LibDances,
                Section::Colors => Text::LibColors,
                Section::Settings => Text::SheetSettings,
            },
            lang,
        )
    }
}

/// Stato del cassetto da mostrare all'avvio, per gli screenshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Demo {
    Macros,
    MacroEdit,
    TapDance,
    Combos,
    Colors,
    Settings,
}

impl Demo {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "library-macros" => Some(Demo::Macros),
            "library-macro-edit" => Some(Demo::MacroEdit),
            "library-tapdance" => Some(Demo::TapDance),
            "library-combos" => Some(Demo::Combos),
            "library-colors" => Some(Demo::Colors),
            "library-settings" => Some(Demo::Settings),
            _ => None,
        }
    }
    pub fn state(self) -> LibraryState {
        let base = LibraryState { open: true, ..Default::default() };
        match self {
            Demo::Macros => LibraryState { macro_sel: Some(0), ..base },
            Demo::MacroEdit => LibraryState { macro_sel: Some(0), ..base },
            Demo::TapDance => LibraryState { section: Section::Dances, dance_sel: Some(0), ..base },
            Demo::Combos => LibraryState { section: Section::Combos, combo_sel: Some(0), ..base },
            Demo::Colors => LibraryState { section: Section::Colors, color_sel: Some(0), ..base },
            Demo::Settings => LibraryState { section: Section::Settings, ..base },
        }
    }
}

/// Stato di vista del cassetto.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibraryState {
    pub open: bool,
    pub section: Section,
    pub macro_sel: Option<usize>,
    pub dance_sel: Option<usize>,
    /// Testo del campo «Nome» e macro a cui si riferisce.
    pub name_text: String,
    pub name_for: Option<usize>,
    /// Testo da aggiungere come passi e carattere rifiutato.
    pub text: String,
    pub text_error: Option<char>,
    /// L'eliminazione della macro scelta aspetta la conferma.
    pub confirm_delete: bool,
    /// Tasto che ha appena ricevuto una macro nuova: la si sceglie appena compare.
    pub pending_focus: Option<KeyRef>,
    pub combo_sel: Option<usize>,
    /// Combo appena aggiunta: quando l'elenco arriva a questa lunghezza, si sceglie l'ultima.
    pub combo_pending: Option<usize>,
    pub combo_name: String,
    pub combo_name_for: Option<usize>,
    pub confirm_combo_delete: bool,
    /// Tipo di tasto layer scelto per l'azione della combo (indice di `LAYER_CODES`).
    pub combo_layer_kind: usize,
    pub color_sel: Option<usize>,
    /// Altezza dell'area fissa in fondo (misurata al fotogramma prima).
    footer_h: f32,
}

impl LibraryState {
    /// Combo scelta nel cassetto aperto: i clic sui tasti della tastiera ne cambiano i tasti.
    pub fn editing_combo(&self) -> Option<usize> {
        if self.open && self.section == Section::Combos { self.combo_sel } else { None }
    }
}

/// Una combo con i testi già pronti.
pub struct ComboRow {
    pub combo: Combo,
    pub title: String,
    /// «A + S».
    pub keys: Vec<String>,
    pub action: String,
    /// Perché non si compila, se non si compila.
    pub problem: Option<String>,
}

/// Un layer nella sezione Colori.
pub struct LayerColorRow {
    pub title: String,
    pub color: Option<String>,
    pub own_keys: usize,
}

/// Cosa serve al cassetto, già estratto dal layout.
pub struct LibraryInput {
    pub lang: Lang,
    pub macros: Vec<MacroUse>,
    /// «Base, tasto 3 · …» per ogni macro.
    pub macro_users: Vec<String>,
    pub dances: Vec<DanceUse>,
    /// «Base, tasto 17» per ogni tasto con tap dance.
    pub dance_places: Vec<String>,
    /// Tasto scelto sulla tastiera: dove va la macro nuova.
    pub target: Option<(KeyRef, String)>,
    pub combos: Vec<ComboRow>,
    pub layer_titles: Vec<String>,
    /// Layer mostrato sulla tastiera.
    pub shown_layer: usize,
    pub layer_colors: Vec<LayerColorRow>,
    /// Tavolozza: i colori salvati e quelli dei layer.
    pub swatch: Vec<String>,
    /// Tasti con un colore proprio, di tutti i layer.
    pub own_color_keys: Vec<KeyRef>,
    pub config: FirmwareConfig,
}

/// Cosa chiede il cassetto.
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryEvent {
    /// Sostituisce (o toglie, con `None`) la macro su tutti questi tasti.
    SetMacro { targets: Vec<KeyRef>, macro_: Option<Macro> },
    /// Trasforma in macro il tasto scelto.
    NewMacro(KeyRef),
    /// Va al tasto: apre l'ispettore sulla scheda Doppio tocco.
    JumpToKey(KeyRef),
    AddCombo(usize),
    ReplaceCombo(usize, Combo),
    RemoveCombo(usize),
    SetLayerColor(usize, Option<String>),
    SetConfig(FirmwareConfig),
    /// Mostra questo layer sulla tastiera.
    ShowLayer(usize),
    Close,
}

/// Esito di un fotogramma.
#[derive(Debug, Default)]
pub struct LibraryOutput {
    pub events: Vec<LibraryEvent>,
    /// Tasti da evidenziare sulla tastiera (voce sotto il puntatore, o scelta).
    pub highlight: Vec<KeyRef>,
}

/// Pulsante «Libreria» sempre visibile; restituisce se è stato premuto.
pub fn toggle_button(ui: &mut egui::Ui, glass: &mut Glass, tokens: &Tokens, lang: Lang, rect: Rect, open: bool) -> bool {
    let ppp = ui.ctx().pixels_per_point();
    glass.pane(ui.painter(), rect, BUTTON_H / 2.0, None, ppp);
    let resp = ui.interact(rect, ui.make_persistent_id("library-toggle"), Sense::click());
    let radius = CornerRadius::same((BUTTON_H / 2.0) as u8);
    if open {
        ui.painter().rect_filled(rect.shrink(3.0), radius, tokens.accent);
    } else if resp.hovered() {
        ui.painter().rect_stroke(rect, radius, Stroke::new(1.5, tokens.accent.gamma_multiply(0.7)), StrokeKind::Inside);
    }
    let color = if open { tokens.on_accent } else { tokens.text };
    let label = keyboard_forge_presentation::commands::with_shortcut(text(Text::LibraryTitle, lang), keyboard_forge_presentation::commands::Command::ToggleLibrary, lang).replacen(" (", "  (", 1);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(15.0), color);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, text(Text::LibraryTitle, lang)));
    resp.clicked()
}

fn chip(ui: &mut egui::Ui, tokens: &Tokens, text: &str, on: bool) -> egui::Response {
    let t = RichText::new(text).size(14.0).color(if on { tokens.on_accent } else { tokens.text });
    let b = egui::Button::new(t).selected(on);
    let b = if on { b.fill(tokens.accent) } else { b.stroke(Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.6))) };
    let r = ui.add(b);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, text));
    r
}

/// Riga d'elenco con titolo e sottotitolo (al massimo due righe, poi «…» e testo
/// intero al passaggio del mouse); `lead` è un riquadro di colore a sinistra
/// (`Some(None)` = spento); `action` è un pulsante a destra.
/// Restituisce (riga sotto il puntatore, riga cliccata, azione premuta).
#[allow(clippy::too_many_arguments)]
fn list_row(ui: &mut egui::Ui, tokens: &Tokens, id: egui::Id, selected: bool, title: &str, subtitle: &str, action: Option<&str>, lead: Option<Option<Color32>>) -> (bool, bool, bool) {
    let action_w = action.map_or(0.0, |_| 68.0);
    let text_x = if lead.is_some() { 46.0 } else { 12.0 };
    let width = ui.available_width();
    let mut job = egui::text::LayoutJob::simple(subtitle.to_owned(), FontId::proportional(13.0), tokens.text_secondary, (width - text_x - action_w - 6.0).max(40.0));
    job.wrap.max_rows = 2;
    let galley = ui.painter().layout_job(job);
    let height = (29.0 + galley.size().y + 8.0).max(50.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let mut resp = ui.interact(rect, id, Sense::click());
    if galley.elided {
        resp = resp.on_hover_text(subtitle);
    }
    let radius = CornerRadius::same(10);
    if selected {
        ui.painter().rect_filled(rect, radius, tokens.accent.gamma_multiply(0.16));
        ui.painter().rect_stroke(rect, radius, Stroke::new(2.0, tokens.accent), StrokeKind::Inside);
    } else {
        ui.painter().rect_stroke(rect, radius, Stroke::new(1.0, tokens.text_secondary.gamma_multiply(if resp.hovered() { 0.9 } else { 0.4 })), StrokeKind::Inside);
    }
    if let Some(color) = lead {
        let b = Rect::from_center_size(egui::pos2(rect.min.x + 26.0, rect.center().y), Vec2::new(28.0, 22.0));
        match color {
            Some(c) => {
                ui.painter().rect_filled(b, CornerRadius::same(5), c);
            }
            None => {
                ui.painter().line_segment([b.left_bottom(), b.right_top()], Stroke::new(1.5, tokens.text_secondary));
            }
        }
        ui.painter().rect_stroke(b, CornerRadius::same(5), Stroke::new(1.5, tokens.text_secondary), StrokeKind::Inside);
    }
    let clip = ui.painter().with_clip_rect(Rect::from_min_size(rect.min, Vec2::new(rect.width() - action_w, rect.height())));
    clip.text(rect.min + Vec2::new(text_x, 16.0), Align2::LEFT_CENTER, title, FontId::proportional(16.0), tokens.text);
    clip.galley(rect.min + Vec2::new(text_x, 29.0), galley, tokens.text_secondary);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{title}, {subtitle}")));
    let mut pressed = false;
    if let Some(label) = action {
        let b = Rect::from_center_size(egui::pos2(rect.max.x - 38.0, rect.center().y), Vec2::new(56.0, 28.0));
        let br = ui.interact(b, id.with("action"), Sense::click());
        let fill = if br.hovered() { tokens.accent } else { tokens.accent.gamma_multiply(0.85) };
        ui.painter().rect_filled(b, CornerRadius::same(8), fill);
        ui.painter().text(b.center(), Align2::CENTER_CENTER, label, FontId::proportional(14.0), tokens.on_accent);
        br.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{label}: {title}")));
        pressed = br.clicked();
    }
    (resp.hovered(), resp.clicked() && !pressed, pressed)
}

fn modifier_name(m: Modifier) -> &'static str {
    match m {
        Modifier::LeftCtrl | Modifier::RightCtrl => "Ctrl",
        Modifier::LeftShift | Modifier::RightShift => "Shift",
        Modifier::LeftAlt | Modifier::RightAlt => "Alt",
        Modifier::LeftGui | Modifier::RightGui => "Super",
    }
}

fn heading(ui: &mut egui::Ui, tokens: &Tokens, text: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(text).size(16.0).strong().color(tokens.text));
    ui.add_space(2.0);
}

fn note(ui: &mut egui::Ui, tokens: &Tokens, text: &str) {
    ui.label(RichText::new(text).size(13.0).color(tokens.text_secondary));
}

/// Pulsante di conferma (accento) per le azioni che cambiano il layout.
fn accent_button(ui: &mut egui::Ui, tokens: &Tokens, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).size(15.0).color(tokens.on_accent)).fill(tokens.accent))
}

fn set_macro(events: &mut Vec<LibraryEvent>, targets: &[KeyRef], new: Macro) {
    events.push(LibraryEvent::SetMacro { targets: targets.to_vec(), macro_: Some(new) });
}

/// Parte che scorre dell'editor della macro scelta: chi la usa, nome e passi.
#[allow(clippy::too_many_arguments)]
fn macro_steps(ui: &mut egui::Ui, tokens: &Tokens, lang: Lang, entry: &MacroUse, position: usize, users: &str, state: &mut LibraryState, events: &mut Vec<LibraryEvent>) {
    let m = &entry.macro_;
    let targets = entry.editable.clone();
    let set = |events: &mut Vec<LibraryEvent>, new: Macro| set_macro(events, &targets, new);
    if state.name_for != Some(position) {
        state.name_for = Some(position);
        state.name_text = m.name.clone().unwrap_or_default();
        state.confirm_delete = false;
        state.text_error = None;
    }
    ui.add_space(6.0);
    note(ui, tokens, &msg(&Msg::UsedBy { users }, lang));
    if targets.is_empty() {
        ui.add_space(4.0);
        ui.label(RichText::new(text(Text::MacroNotTap, lang)).size(14.0).color(tokens.text));
        return;
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let label = ui.label(RichText::new(text(Text::FieldName, lang)).size(14.0).color(tokens.text_secondary)).id;
        let edit = ui.add(egui::TextEdit::singleline(&mut state.name_text).hint_text(macro_name(&Macro::default(), position)).desired_width(190.0));
        edit.clone().labelled_by(label);
        if edit.lost_focus() && state.name_text.trim() != m.name.as_deref().unwrap_or("") {
            set(events, rename_macro(m, &state.name_text));
        }
    });
    ui.add_space(6.0);
    let only_one = m.steps.len() <= 1;
    for (i, step) in m.steps.iter().enumerate() {
        ui.push_id(("macro-step", i), |ui| {
            ui.horizontal(|ui| {
                let number = ui.label(RichText::new(format!("{}", i + 1)).size(14.0).color(tokens.text_secondary)).id;
                let combo = egui::ComboBox::from_id_salt("code").width(120.0).selected_text(display(&step.code)).show_ui(ui, |ui| {
                    for group in keycodes::catalog() {
                        for code in group.codes.iter().filter(|c| is_macro_step(c)) {
                            if ui.selectable_label(step.code == *code, display(code)).clicked() && step.code != *code {
                                set(events, set_step_code(m, i, code));
                            }
                        }
                    }
                });
                combo.response.labelled_by(number).widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, msg(&Msg::StepCode { number: i + 1 }, lang)));
                let mut ms = step.delay_ms;
                if ui.add(egui::DragValue::new(&mut ms).range(0..=MAX_DELAY_MS).suffix(" ms")).on_hover_text(text(Text::StepPause, lang)).changed() {
                    set(events, set_step_delay(m, i, ms));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for md in &Modifier::ALL[..4] {
                    let on = step.modifiers.contains(md);
                    let name = modifier_name(*md);
                    if toggle_chip(ui, tokens, name, on, true).on_hover_text(msg(&Msg::ModWithStep { name }, lang)).clicked() {
                        set(events, toggle_step_modifier(m, i, *md));
                    }
                }
                if ui.add_enabled(i > 0, egui::Button::new(text(Text::StepUp, lang))).clicked() {
                    set(events, move_step(m, i, true));
                }
                if ui.add_enabled(i + 1 < m.steps.len(), egui::Button::new(text(Text::StepDown, lang))).clicked() {
                    set(events, move_step(m, i, false));
                }
                if ui.add_enabled(!only_one, egui::Button::new(text(Text::StepRemove, lang))).on_hover_text(text(Text::StepRemoveTip, lang)).clicked() {
                    set(events, remove_step(m, i));
                }
            });
        });
        ui.add_space(6.0);
    }
}

/// Un pulsante a due stati piccolo (modificatori).
fn toggle_chip(ui: &mut egui::Ui, tokens: &Tokens, text: &str, on: bool, enabled: bool) -> egui::Response {
    let t = RichText::new(text).size(13.0).color(if on { tokens.on_accent } else { tokens.text });
    let b = egui::Button::new(t).selected(on);
    let b = if on { b.fill(tokens.accent) } else { b.stroke(Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.6))) };
    ui.add_enabled(enabled, b)
}

/// Parte fissa in fondo all'editor della macro: aggiunta di passi e testo, eliminazione.
fn macro_footer(ui: &mut egui::Ui, tokens: &Tokens, lang: Lang, entry: &MacroUse, state: &mut LibraryState, events: &mut Vec<LibraryEvent>) {
    let m = &entry.macro_;
    let targets = entry.editable.clone();
    if secondary_button(ui, tokens, text(Text::AddStep, lang)).clicked() {
        set_macro(events, &targets, append_step(m));
    }
    ui.add_space(6.0);
    let text_id = ui.label(RichText::new(text(Text::WriteText, lang)).size(14.0).color(tokens.text_secondary)).id;
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut state.text).desired_width(170.0)).labelled_by(text_id);
        if secondary_button(ui, tokens, text(Text::AddText, lang)).clicked() {
            match append_text(m, &state.text) {
                Ok(new) => {
                    state.text_error = None;
                    state.text.clear();
                    set_macro(events, &targets, new);
                }
                Err(c) => state.text_error = Some(c),
            }
        }
    });
    if let Some(c) = state.text_error {
        ui.label(RichText::new(msg(&Msg::CharNoKey { ch: &c.to_string() }, lang)).size(13.0).color(tokens.text));
    }
    ui.add_space(8.0);
    if state.confirm_delete {
        ui.label(RichText::new(msg(&Msg::DeleteMacroAsk { count: targets.len() }, lang)).size(14.0).color(tokens.text));
        ui.horizontal(|ui| {
            if accent_button(ui, tokens, text(Text::Delete, lang)).clicked() {
                events.push(LibraryEvent::SetMacro { targets: targets.clone(), macro_: None });
                state.confirm_delete = false;
                state.macro_sel = None;
            }
            if secondary_button(ui, tokens, text(Text::VersionsCancel, lang)).clicked() {
                state.confirm_delete = false;
            }
        });
    } else if secondary_button(ui, tokens, text(Text::DeleteMacro, lang)).clicked() {
        state.confirm_delete = true;
    }
}

fn macros_section(ui: &mut egui::Ui, tokens: &Tokens, input: &LibraryInput, state: &mut LibraryState, out: &mut LibraryOutput) {
    let lang = input.lang;
    if let Some(key) = state.pending_focus {
        if let Some(p) = input.macros.iter().position(|e| e.users.contains(&key)) {
            state.macro_sel = Some(p);
            state.pending_focus = None;
        }
    }
    let create = ui.add_enabled(input.target.is_some(), egui::Button::new(RichText::new(text(Text::NewMacro, lang)).size(15.0).color(tokens.text)).stroke(Stroke::new(1.5, tokens.text_secondary)));
    if let (true, Some((key, _))) = (create.clicked(), &input.target) {
        out.events.push(LibraryEvent::NewMacro(*key));
        state.pending_focus = Some(*key);
    }
    let hint = match &input.target {
        Some((_, place)) => msg(&Msg::MacroGoesOn { place }, lang),
        None => text(Text::MacroPickKey, lang).to_owned(),
    };
    note(ui, tokens, &hint);
    ui.add_space(8.0);
    if input.macros.is_empty() {
        ui.label(RichText::new(text(Text::NoMacros, lang)).size(15.0).color(tokens.text));
        return;
    }
    let mut hovered: Option<usize> = None;
    for (n, e) in input.macros.iter().enumerate() {
        let subtitle = msg(&Msg::MacroSummary { steps: e.macro_.steps.len(), keys: e.users.len() }, lang);
        let (hover, clicked, _) = list_row(ui, tokens, ui.make_persistent_id(("macro-row", n)), state.macro_sel == Some(n), &macro_name(&e.macro_, n), &subtitle, None, None);
        if hover {
            hovered = Some(n);
        }
        if clicked {
            state.macro_sel = if state.macro_sel == Some(n) { None } else { Some(n) };
        }
        ui.add_space(4.0);
    }
    if let Some(n) = state.macro_sel {
        ui.separator();
        macro_steps(ui, tokens, lang, &input.macros[n], n, &input.macro_users[n], state, &mut out.events);
    }
    if let Some(n) = hovered.or(state.macro_sel) {
        out.highlight = input.macros[n].users.clone();
    }
}

fn dances_section(ui: &mut egui::Ui, tokens: &Tokens, input: &LibraryInput, state: &mut LibraryState, out: &mut LibraryOutput) {
    let lang = input.lang;
    if input.dances.is_empty() {
        ui.label(RichText::new(text(Text::NoDances, lang)).size(15.0).color(tokens.text));
        note(ui, tokens, text(Text::DanceHowTo, lang));
        return;
    }
    note(ui, tokens, text(Text::DanceNote, lang));
    ui.add_space(6.0);
    let mut hovered: Option<usize> = None;
    for (n, d) in input.dances.iter().enumerate() {
        let (hover, clicked, jump) = list_row(ui, tokens, ui.make_persistent_id(("dance-row", n)), state.dance_sel == Some(n), &input.dance_places[n], &d.summary, Some(text(Text::OpenButton, lang)), None);
        if hover {
            hovered = Some(n);
        }
        if clicked {
            state.dance_sel = Some(n);
        }
        if jump {
            out.events.push(LibraryEvent::JumpToKey(d.key));
        }
        ui.add_space(4.0);
    }
    if let Some(n) = hovered.or(state.dance_sel) {
        out.highlight = vec![input.dances[n].key];
    }
}

fn key_chip(ui: &mut egui::Ui, tokens: &Tokens, text: &str) {
    egui::Frame::new()
        .stroke(Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.7)))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| ui.label(RichText::new(text).size(14.0).color(tokens.text)));
}

/// Controlli dell'azione della combo: tasto, modificatori, tasti layer, nessuna azione.
fn combo_action_controls(ui: &mut egui::Ui, tokens: &Tokens, lang: Lang, c: &Combo, state: &mut LibraryState, input: &LibraryInput, mut set: impl FnMut(Combo)) {
    let trigger = c.trigger.as_ref();
    let is_layer = trigger.is_some_and(|a| a.layer.is_some());
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(RichText::new(text(Text::FieldKey, lang)).size(14.0).color(tokens.text_secondary)).id;
        let current = match trigger {
            Some(a) if !is_layer => display(&a.code),
            _ => text(Text::PickKey, lang).to_owned(),
        };
        let cb = egui::ComboBox::from_id_salt("combo-code").width(120.0).selected_text(current).show_ui(ui, |ui| {
            egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                for group in keycodes::catalog() {
                    ui.label(RichText::new(group.name).size(12.0).color(tokens.text_secondary));
                    for code in group.codes {
                        let on = !is_layer && trigger.is_some_and(|a| a.code == *code);
                        if ui.selectable_label(on, display(code)).clicked() && !on {
                            set(with_trigger(c, &KeyChoice::Code((*code).to_owned())));
                        }
                    }
                }
            });
        });
        cb.response.labelled_by(label).widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, text(Text::ComboKeyA11y, lang)));
        if trigger.is_some() && secondary_button(ui, tokens, text(Text::NoAction, lang)).clicked() {
            set(with_trigger(c, &KeyChoice::None));
        }
    });
    ui.add_space(4.0);
    let can_mod = trigger.is_some_and(takes_modifiers);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(RichText::new(text(Text::Modifiers, lang)).size(14.0).color(tokens.text_secondary));
        for md in &Modifier::ALL[..4] {
            let on = trigger.is_some_and(|a| a.modifiers.contains(md));
            let name = modifier_name(*md);
            if toggle_chip(ui, tokens, name, on, can_mod).on_hover_text(msg(&Msg::ModWithKey { name }, lang)).clicked() {
                set(with_modifier(c, *md));
            }
        }
    });
    ui.add_space(4.0);
    ui.label(RichText::new(text(Text::OrLayerKey, lang)).size(14.0).color(tokens.text_secondary));
    if let Some(k) = layer_kind_of(c) {
        state.combo_layer_kind = k;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        for (k, (code, _)) in LAYER_CODES.iter().enumerate() {
            if chip(ui, tokens, layer_kind_name(code, lang), state.combo_layer_kind == k).clicked() {
                state.combo_layer_kind = k;
                if let Some(layer) = trigger.and_then(|a| a.layer) {
                    set(with_trigger(c, &KeyChoice::Layer { code: (*code).to_owned(), layer }));
                }
            }
        }
    });
    ui.add_space(4.0);
    ui.label(RichText::new(text(Text::TowardLayer, lang)).size(14.0).color(tokens.text_secondary));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        for (l, title) in input.layer_titles.iter().enumerate() {
            let on = trigger.is_some_and(|a| a.layer == Some(l) && a.code == layer_kind_code(state.combo_layer_kind));
            if chip(ui, tokens, title, on).clicked() {
                set(with_trigger(c, &KeyChoice::Layer { code: layer_kind_code(state.combo_layer_kind).to_owned(), layer: l }));
            }
        }
    });
}

/// L'editor della combo scelta (parte che scorre).
fn combo_editor(ui: &mut egui::Ui, tokens: &Tokens, n: usize, input: &LibraryInput, state: &mut LibraryState, events: &mut Vec<LibraryEvent>) {
    let lang = input.lang;
    let row = &input.combos[n];
    let c = &row.combo;
    if state.combo_name_for != Some(n) {
        state.combo_name_for = Some(n);
        state.combo_name = c.name.clone();
        state.confirm_combo_delete = false;
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let label = ui.label(RichText::new(text(Text::FieldName, lang)).size(14.0).color(tokens.text_secondary)).id;
        let edit = ui.add(egui::TextEdit::singleline(&mut state.combo_name).hint_text(format!("Combo {}", n + 1)).desired_width(190.0));
        edit.clone().labelled_by(label);
        if edit.lost_focus() && state.combo_name.trim() != c.name.trim() {
            events.push(LibraryEvent::ReplaceCombo(n, with_name(c, state.combo_name.trim())));
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let label = ui.label(RichText::new("Layer").size(14.0).color(tokens.text_secondary)).id;
        let current = input.layer_titles.get(c.layer).cloned().unwrap_or_default();
        let cb = egui::ComboBox::from_id_salt("combo-layer").selected_text(current).show_ui(ui, |ui| {
            for (l, title) in input.layer_titles.iter().enumerate() {
                if ui.selectable_label(c.layer == l, title).clicked() && c.layer != l {
                    events.push(LibraryEvent::ReplaceCombo(n, with_layer(c, l)));
                    events.push(LibraryEvent::ShowLayer(l));
                }
            }
        });
        cb.response.labelled_by(label).widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, text(Text::ComboLayerA11y, lang)));
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        ui.label(RichText::new(text(Text::FieldKeys, lang)).size(14.0).color(tokens.text_secondary));
        if row.keys.is_empty() {
            ui.label(RichText::new(text(Text::NoneLower, lang)).size(14.0).color(tokens.text_secondary));
        }
        for k in &row.keys {
            key_chip(ui, tokens, k);
        }
    });
    let hint = if input.shown_layer != c.layer {
        msg(&Msg::ComboOnLayer { layer: input.layer_titles.get(c.layer).map_or("", String::as_str) }, lang)
    } else {
        msg(&Msg::ComboClickKeys { count: c.key_indices.len(), max: MAX_COMBO_KEYS }, lang)
    };
    note(ui, tokens, &hint);
    if input.shown_layer != c.layer && secondary_button(ui, tokens, text(Text::ShowLayer, lang)).clicked() {
        events.push(LibraryEvent::ShowLayer(c.layer));
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(text(Text::ComboAction, lang)).size(14.0).color(tokens.text_secondary));
        key_chip(ui, tokens, &row.action);
    });
    ui.add_space(4.0);
    combo_action_controls(ui, tokens, input.lang, c, state, input, |nc| events.push(LibraryEvent::ReplaceCombo(n, nc)));
    if let Some(problem) = &row.problem {
        ui.add_space(6.0);
        ui.label(RichText::new(msg(&Msg::ComboCantCompile { problem }, lang)).size(13.0).color(tokens.text));
    }
    ui.add_space(8.0);
}

/// Parte fissa in fondo all'editor della combo: eliminazione con conferma.
fn combo_footer(ui: &mut egui::Ui, tokens: &Tokens, lang: Lang, n: usize, state: &mut LibraryState, events: &mut Vec<LibraryEvent>) {
    if state.confirm_combo_delete {
        ui.label(RichText::new(text(Text::DeleteComboAsk, lang)).size(14.0).color(tokens.text));
        ui.horizontal(|ui| {
            if accent_button(ui, tokens, text(Text::Delete, lang)).clicked() {
                events.push(LibraryEvent::RemoveCombo(n));
                state.confirm_combo_delete = false;
                state.combo_sel = None;
                state.combo_name_for = None;
            }
            if secondary_button(ui, tokens, text(Text::VersionsCancel, lang)).clicked() {
                state.confirm_combo_delete = false;
            }
        });
    } else if secondary_button(ui, tokens, text(Text::DeleteCombo, lang)).clicked() {
        state.confirm_combo_delete = true;
    }
}

fn combos_section(ui: &mut egui::Ui, tokens: &Tokens, input: &LibraryInput, state: &mut LibraryState, out: &mut LibraryOutput) {
    let lang = input.lang;
    if let Some(expected) = state.combo_pending {
        if input.combos.len() >= expected {
            state.combo_sel = Some(expected - 1);
            state.combo_pending = None;
            out.events.push(LibraryEvent::ShowLayer(input.combos[expected - 1].combo.layer));
        }
    }
    if secondary_button(ui, tokens, text(Text::NewCombo, lang)).clicked() {
        out.events.push(LibraryEvent::AddCombo(input.shown_layer));
        state.combo_pending = Some(input.combos.len() + 1);
    }
    note(ui, tokens, text(Text::ComboNote, lang));
    ui.add_space(8.0);
    if input.combos.is_empty() {
        ui.label(RichText::new(text(Text::NoCombos, lang)).size(15.0).color(tokens.text));
        return;
    }
    let mut hovered: Option<usize> = None;
    for (n, r) in input.combos.iter().enumerate() {
        let keys = if r.keys.is_empty() { text(Text::NoKeysLower, lang).to_owned() } else { r.keys.join(" + ") };
        let subtitle = format!("{keys} → {}", r.action);
        let (hover, clicked, _) = list_row(ui, tokens, ui.make_persistent_id(("combo-row", n)), state.combo_sel == Some(n), &r.title, &subtitle, None, None);
        if hover {
            hovered = Some(n);
        }
        if clicked {
            if state.combo_sel == Some(n) {
                state.combo_sel = None;
            } else {
                state.combo_sel = Some(n);
                out.events.push(LibraryEvent::ShowLayer(r.combo.layer));
            }
        }
        ui.add_space(4.0);
    }
    if let Some(n) = state.combo_sel {
        ui.separator();
        combo_editor(ui, tokens, n, input, state, &mut out.events);
    }
    if let Some(n) = hovered.or(state.combo_sel) {
        out.highlight = combo_refs(&input.combos[n].combo);
    }
}

fn colors_section(ui: &mut egui::Ui, tokens: &Tokens, input: &LibraryInput, state: &mut LibraryState, out: &mut LibraryOutput) {
    let lang = input.lang;
    note(ui, tokens, text(Text::ColorsNote, lang));
    ui.add_space(8.0);
    let mut hovered: Option<usize> = None;
    for (l, row) in input.layer_colors.iter().enumerate() {
        let shown = row.color.as_deref().and_then(parse).filter(|c| *c != Color32::BLACK);
        let summary = layer_color_summary(row.color.as_deref(), row.own_keys, lang);
        let (hover, clicked, _) = list_row(ui, tokens, ui.make_persistent_id(("color-row", l)), state.color_sel == Some(l), &row.title, &summary, None, Some(shown));
        if hover {
            hovered = Some(l);
        }
        if clicked {
            if state.color_sel == Some(l) {
                state.color_sel = None;
            } else {
                state.color_sel = Some(l);
                out.events.push(LibraryEvent::ShowLayer(l));
            }
        }
        ui.add_space(4.0);
    }
    let focus = hovered.or(state.color_sel);
    if let Some(l) = state.color_sel.filter(|l| *l < input.layer_colors.len()) {
        let row = &input.layer_colors[l];
        ui.separator();
        heading(ui, tokens, &msg(&Msg::LayerColorTitle { title: &row.title }, lang));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(6.0);
            for hex in &input.swatch {
                let Some(c) = parse(hex) else { continue };
                let on = row.color.as_deref().and_then(parse) == Some(c);
                let (rect, r) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                ui.painter().rect_filled(rect, CornerRadius::same(6), c);
                let stroke = if on { Stroke::new(3.0, tokens.accent) } else { Stroke::new(1.5, tokens.text_secondary) };
                ui.painter().rect_stroke(rect, CornerRadius::same(6), stroke, StrokeKind::Inside);
                let name = msg(&Msg::ColorHex { hex }, lang);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
                if r.on_hover_text(hex.as_str()).clicked() {
                    out.events.push(LibraryEvent::SetLayerColor(l, Some(hex.to_lowercase())));
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let label = ui.label(RichText::new(text(Text::OtherColor, lang)).size(14.0).color(tokens.text_secondary)).id;
            let mut rgb = row.color.as_deref().and_then(parse).map_or([0x60, 0xA5, 0x3F], |c| [c.r(), c.g(), c.b()]);
            let r = egui::color_picker::color_edit_button_srgb(ui, &mut rgb).labelled_by(label);
            if r.changed() {
                out.events.push(LibraryEvent::SetLayerColor(l, Some(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]))));
            }
            let none = egui::Button::new(RichText::new(text(Text::NoColorButton, lang)).size(15.0).color(tokens.text)).stroke(Stroke::new(1.5, tokens.text_secondary));
            if ui.add_enabled(row.color.is_some(), none).clicked() {
                out.events.push(LibraryEvent::SetLayerColor(l, None));
            }
        });
    }
    out.highlight = input.own_color_keys.iter().filter(|k| focus.is_none_or(|l| k.layer == l)).copied().collect();
}

fn settings_section(ui: &mut egui::Ui, tokens: &Tokens, input: &LibraryInput, out: &mut LibraryOutput) {
    let lang = input.lang;
    let config = &input.config;
    let mut next = config.clone();
    let number = |ui: &mut egui::Ui, label: &str, value: &mut u32, range: (u32, u32), suffix: &str| {
        ui.horizontal_wrapped(|ui| {
            let l = ui.label(RichText::new(label).size(14.0).color(tokens.text)).id;
            ui.add(egui::DragValue::new(value).range(range.0..=range.1).suffix(suffix)).labelled_by(l);
        });
    };
    let check = |ui: &mut egui::Ui, value: &mut bool, label: &str| {
        ui.checkbox(value, RichText::new(label).size(14.0).color(tokens.text));
    };
    note(ui, tokens, text(Text::KbSettingsNote, lang));
    heading(ui, tokens, "Autoshift");
    check(ui, &mut next.autoshift, text(Text::AutoshiftOn, lang));
    number(ui, text(Text::AutoshiftDelay, lang), &mut next.autoshift_timeout, AUTOSHIFT_TIMEOUT_RANGE, " ms");
    check(ui, &mut next.autoshift_enable_tab, text(Text::AutoshiftTab, lang));
    check(ui, &mut next.autoshift_enable_numeric, text(Text::AutoshiftNumbers, lang));
    check(ui, &mut next.autoshift_enable_special, text(Text::AutoshiftSymbols, lang));
    heading(ui, tokens, text(Text::GroupLighting, lang));
    number(ui, text(Text::LightsTimeout, lang), &mut next.rgb_timeout, (0, RGB_TIMEOUT_MAX), " min");
    note(ui, tokens, &timeout_note(next.rgb_timeout, lang));
    number(ui, text(Text::BrightnessStep, lang), &mut next.rgb_bri_step, RGB_BRI_STEP_RANGE, "");
    heading(ui, tokens, text(Text::LightAnimations, lang));
    note(ui, tokens, &msg(&Msg::AnimationsChosen { on: animations_on(config, VOYAGER_ANIMATIONS), total: VOYAGER_ANIMATIONS.len() }, lang));
    ui.add_space(2.0);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for name in VOYAGER_ANIMATIONS.iter() {
            let mut on = !config.disabled_animations.iter().any(|a| a == name);
            if ui.checkbox(&mut on, RichText::new(animation_label(name, lang)).size(13.0).color(tokens.text)).changed() {
                next = with_animation(&next, name, !on);
            }
        }
    });
    ui.add_space(8.0);
    if next != *config {
        out.events.push(LibraryEvent::SetConfig(next));
    }
}

/// Altezza minima dell'area fissa in fondo, prima di averla misurata.
const FOOTER_GUESS: f32 = 150.0;

/// Disegna il cassetto in `rect`.
pub fn library(ui: &mut egui::Ui, glass: &mut Glass, tokens: &Tokens, rect: Rect, input: &LibraryInput, state: &mut LibraryState, open_t: f32) -> LibraryOutput {
    let ppp = ui.ctx().pixels_per_point();
    glass.alpha = crate::anim::alpha(open_t);
    glass.pane(ui.painter(), rect, tokens.radius_panel, None, ppp);
    glass.alpha = 1.0;
    ui.set_opacity(crate::anim::alpha(open_t));
    // Il pannello assorbe i clic: sotto di lui non si seleziona nulla.
    ui.interact(rect, ui.make_persistent_id("library-body"), Sense::click_and_drag());
    let lang = input.lang;
    let mut out = LibraryOutput::default();
    state.macro_sel = state.macro_sel.filter(|s| *s < input.macros.len());
    state.dance_sel = state.dance_sel.filter(|s| *s < input.dances.len());
    if state.combo_pending.is_none() {
        state.combo_sel = state.combo_sel.filter(|s| *s < input.combos.len());
    }
    state.color_sel = state.color_sel.filter(|s| *s < input.layer_colors.len());
    let inner = rect.shrink(PAD);
    // Area fissa in fondo: i pulsanti che devono restare sempre raggiungibili.
    let has_macro_footer = state.section == Section::Macros && state.macro_sel.is_some_and(|s| !input.macros[s].editable.is_empty());
    let has_combo_footer = state.section == Section::Combos && state.combo_sel.is_some_and(|s| s < input.combos.len());
    let has_footer = has_macro_footer || has_combo_footer;
    let mut footer_h = if !has_footer { 0.0 } else if state.footer_h > 0.0 { state.footer_h } else { FOOTER_GUESS };
    footer_h = footer_h.min(inner.height() * 0.6);
    let footer_rect = Rect::from_min_max(egui::pos2(inner.min.x, inner.max.y - footer_h), inner.max);
    let mut top = inner.min.y;
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.set_clip_rect(rect.shrink(4.0));
        ui.horizontal(|ui| {
            ui.label(RichText::new(text(Text::LibraryTitle, lang)).size(19.0).strong().color(tokens.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if secondary_button(ui, tokens, text(Text::Close, lang)).clicked() {
                    out.events.push(LibraryEvent::Close);
                }
            });
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            for s in Section::ALL {
                if chip(ui, tokens, s.name(lang), state.section == s).clicked() && state.section != s {
                    state.section = s;
                    state.pending_focus = None;
                }
            }
        });
        ui.add_space(8.0);
        top = ui.cursor().min.y;
    });
    let gap = if has_footer { 8.0 } else { 0.0 };
    let body = Rect::from_min_max(egui::pos2(inner.min.x, top), egui::pos2(inner.max.x, (inner.max.y - footer_h - gap).max(top + 40.0)));
    ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
        ui.set_clip_rect(body.expand2(Vec2::new(PAD - 4.0, 0.0)).intersect(rect.shrink(4.0)));
        // Barra di scorrimento sempre visibile: senza, non si capisce che c'è altro.
        ui.style_mut().spacing.scroll = egui::style::ScrollStyle { foreground_color: true, bar_width: 8.0, ..egui::style::ScrollStyle::solid() };
        ui.style_mut().visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, tokens.text_secondary);
        egui::ScrollArea::vertical()
            .id_salt(state.section.name(lang))
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show(ui, |ui| match state.section {
                Section::Macros => macros_section(ui, tokens, input, state, &mut out),
                Section::Combos => combos_section(ui, tokens, input, state, &mut out),
                Section::Dances => dances_section(ui, tokens, input, state, &mut out),
                Section::Colors => colors_section(ui, tokens, input, state, &mut out),
                Section::Settings => settings_section(ui, tokens, input, &mut out),
            });
    });
    if has_footer {
        ui.painter().hline(inner.x_range(), footer_rect.min.y - 4.0, Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.4)));
        let measured = ui
            .scope_builder(egui::UiBuilder::new().max_rect(footer_rect), |ui| {
                ui.set_clip_rect(rect.shrink(4.0));
                if has_macro_footer {
                    if let Some(s) = state.macro_sel {
                        macro_footer(ui, tokens, input.lang, &input.macros[s], state, &mut out.events);
                    }
                } else if let Some(n) = state.combo_sel {
                    combo_footer(ui, tokens, input.lang, n, state, &mut out.events);
                }
                ui.min_rect().height()
            })
            .inner;
        if (measured - state.footer_h).abs() > 0.5 {
            state.footer_h = measured;
            ui.ctx().request_repaint();
        }
    }
    out
}
