//! Ispettore flottante del tasto selezionato: pannello di vetro con le schede
//! Tocco, Tieni, Doppio tocco e Colore. Disegna soltanto: restituisce eventi
//! che applica `GlassApp` tramite `Forge`.
use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use keyboard_forge_domain::editing::{normalize_color, KeyChoice, KeyEdit};
use keyboard_forge_domain::keycodes::catalog;
use keyboard_forge_domain::qmk_source::OVERLAY_CODE;
use keyboard_forge_domain::layout::KeyAction;
use keyboard_forge_domain::{Key, Macro};
use keyboard_forge_presentation::i18n::{msg, text, Lang, Msg, Text};
use keyboard_forge_presentation::inspector::{inspector_rect, link_points, slot_text, Placement, R};
use keyboard_forge_presentation::picker_logic::{display, group_of, heard, layer_kinds, macro_title, macros_matching, hold_slot, offers, overlay_refusal, ranked_search, tooltip, section_name, sections, Heard, PickSlot, Section};

use crate::key_map::key_to_code;
use crate::style::secondary_button;
use crate::{Glass, Tokens};

/// Larghezza del pannello.
pub const WIDTH: f32 = 330.0;
/// Altezza dell'elenco dei codici (la più alta).
const LIST_HEIGHT: f32 = 560.0;
const PAD: f32 = 16.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Tap,
    Hold,
    DoubleTap,
    Color,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Tap, Tab::Hold, Tab::DoubleTap, Tab::Color];
    fn name(self, lang: Lang) -> &'static str {
        text(match self {
            Tab::Tap => Text::DanceTap,
            Tab::Hold => Text::DanceHold,
            Tab::DoubleTap => Text::TabDoubleTap,
            Tab::Color => Text::TabColor,
        }, lang)
    }
    /// Nome della scheda da riga di comando (`--demo-state inspector-<nome>`).
    pub fn from_name(name: &str) -> Option<Tab> {
        match name {
            "tap" => Some(Tab::Tap),
            "hold" => Some(Tab::Hold),
            "double" => Some(Tab::DoubleTap),
            "color" => Some(Tab::Color),
            _ => None,
        }
    }
}

/// Stato di vista dell'ispettore.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InspectorState {
    pub tab: Tab,
    /// Elenco dei codici aperto nella scheda corrente.
    pub choosing: bool,
    /// Voce mostrata nell'elenco (indice in `sections`).
    pub section: usize,
    /// Testo cercato; con il testo l'elenco mostra i risultati.
    pub query: String,
    /// In attesa di un tasto dalla tastiera del computer.
    pub listening: bool,
    /// Messaggio sotto il campo di ricerca (ascolto rifiutato).
    pub notice: Option<String>,
    /// Tipo di tasto layer scelto (indice in `layer_kinds`).
    pub layer_kind: usize,
    /// Il campo di ricerca deve prendere il fuoco al prossimo fotogramma.
    pub focus_search: bool,
    /// Tasto a cui si riferisce lo stato: cambiando tasto l'elenco si chiude.
    pub for_key: Option<(usize, usize)>,
}

/// Cosa serve all'ispettore del tasto.
pub struct InspectorInput {
    pub layer: usize,
    /// Nome del layer, per il titolo.
    pub layer_title: String,
    pub index: usize,
    pub key: Key,
    /// Colore del layer (`#rrggbb`), se ha un colore.
    pub layer_color: Option<String>,
    pub swatch: Vec<String>,
    pub edited: bool,
    /// Nomi dei layer, per i tasti di layer.
    pub layer_titles: Vec<String>,
    /// Macro già presenti nel layout.
    pub macros: Vec<Macro>,
    pub lang: Lang,
}

/// Cosa sceglie il selettore.
#[derive(Debug, Clone, PartialEq)]
enum Picked {
    Choice(KeyChoice),
    Macro(Macro),
}

/// Stato dimostrativo del selettore (solo screenshot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoPicker {
    /// Selettore aperto, senza testo.
    Empty,
    Search,
    /// Ricerca «sovrimpressione».
    Overlay,
    Listen,
}

impl DemoPicker {
    /// Stato di vista di partenza per il tasto `key` del layer `layer`.
    pub fn state(self, layer: usize, key: usize) -> InspectorState {
        let mut s = InspectorState { tab: Tab::Tap, choosing: true, for_key: Some((layer, key)), ..Default::default() };
        match self {
            DemoPicker::Empty => {}
            DemoPicker::Search => s.query = "shift".to_owned(),
            DemoPicker::Overlay => s.query = "sovrimpressione".to_owned(),
            DemoPicker::Listen => s.listening = true,
        }
        s
    }
}

/// Cosa chiede l'ispettore.
#[derive(Debug, Clone, PartialEq)]
pub enum InspectorEvent {
    Edit(KeyEdit),
    Revert,
}

pub(crate) fn parse(hex: &str) -> Option<Color32> {
    let h = normalize_color(hex)?;
    let n = u32::from_str_radix(&h[1..], 16).ok()?;
    Some(Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

fn tabs(ui: &mut egui::Ui, tokens: &Tokens, lang: Lang, state: &mut InspectorState) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for tab in Tab::ALL {
            let on = state.tab == tab;
            let label = RichText::new(tab.name(lang)).size(15.0).color(if on { tokens.on_accent } else { tokens.text });
            let mut b = egui::Button::new(label).selected(on);
            b = if on { b.fill(tokens.accent) } else { b.stroke(Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.6))) };
            let r = ui.add(b);
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tab.name(lang)));
            if r.clicked() && !on {
                state.tab = tab;
                state.choosing = false;
                state.listening = false;
            }
        }
    });
}

    fn chip(ui: &mut egui::Ui, tokens: &Tokens, text: &str, on: bool, min: Vec2) -> egui::Response {
    let t = RichText::new(text).size(14.0).color(if on { tokens.on_accent } else { tokens.text });
    let b = egui::Button::new(t).min_size(min).selected(on);
    let b = if on { b.fill(tokens.accent) } else { b.stroke(Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.6))) };
    let r = ui.add(b);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, text));
    r
}

/// Primo tasto premuto in questo fotogramma; toglie dagli eventi tasti e
/// testo, così i controlli sotto (e le scorciatoie) non li vedono.
fn take_pressed_key(ctx: &egui::Context) -> Option<egui::Key> {
    ctx.input_mut(|i| {
        let key = i.events.iter().find_map(|e| match e {
            egui::Event::Key { key, pressed: true, repeat: false, .. } => Some(*key),
            _ => None,
        });
        i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)));
        key
    })
}

/// Selettore: ricerca e «Ascolta» in alto, voci (gruppi, layer, macro) sotto,
/// poi l'elenco che scorre. Restituisce ciò che è stato scelto.
fn picker(ui: &mut egui::Ui, tokens: &Tokens, state: &mut InspectorState, input: &InspectorInput, slot: PickSlot, current: Option<&KeyAction>) -> Option<Picked> {
    let groups = catalog();
    let secs = sections(slot, !input.macros.is_empty());
    state.section = state.section.min(secs.len().saturating_sub(1));
    let kinds = layer_kinds(slot, input.lang);
    state.layer_kind = state.layer_kind.min(kinds.len().saturating_sub(1));
    let current_code = current.map(|a| a.code.as_str());
    let mut picked: Option<Picked> = None;

    if state.listening {
        if let Some(key) = take_pressed_key(ui.ctx()) {
            state.listening = false;
            match heard(slot, key_to_code(key), key == egui::Key::Escape, key.name(), input.lang) {
                Heard::Chosen(code) => {
                    state.notice = None;
                    state.query.clear();
                    picked = Some(Picked::Choice(KeyChoice::Code(code.to_owned())));
                }
                Heard::Cancelled => state.notice = None,
                Heard::Refused(why) => state.notice = Some(why),
            }
        }
    }

    let results: Vec<&'static str> = ranked_search(&state.query, |c| offers(slot, c));
    let macro_hits: Vec<&Macro> = if slot == PickSlot::Tap { macros_matching(&input.macros, &state.query, input.lang) } else { Vec::new() };
    let searching = !state.query.trim().is_empty();

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let field = ui.add_enabled(!state.listening, egui::TextEdit::singleline(&mut state.query).desired_width(ui.available_width() - 110.0).hint_text(text(Text::SearchByName, input.lang)));
        if state.focus_search && !state.listening {
            field.request_focus();
            state.focus_search = false;
        }
        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            if let Some(first) = results.first() {
                picked = Some(Picked::Choice(KeyChoice::Code((*first).to_owned())));
            } else if let Some(m) = macro_hits.first() {
                picked = Some(Picked::Macro((*m).clone()));
            }
        }
        let label = text(if state.listening { Text::Cancel } else { Text::Listen }, input.lang);
        let b = egui::Button::new(RichText::new(label).size(15.0).color(if state.listening { tokens.text } else { tokens.on_accent }));
        let b = if state.listening { b.stroke(Stroke::new(1.5, tokens.text_secondary)) } else { b.fill(tokens.accent) };
        let r = ui.add(b);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text(if state.listening { Text::ListenCancelA11y } else { Text::ListenA11y }, input.lang)));
        if r.clicked() {
            state.listening = !state.listening;
            state.notice = None;
        }
    });
    // Riga sempre presente: il pannello non cambia altezza.
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 38.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        if state.listening {
            egui::Frame::new().fill(tokens.accent.gamma_multiply(0.22)).corner_radius(CornerRadius::same(6)).inner_margin(egui::Margin::symmetric(8, 3)).show(ui, |ui| {
                ui.label(RichText::new(text(Text::Listening, input.lang)).size(14.0).color(tokens.text));
            });
        } else if let Some(n) = &state.notice {
            ui.label(RichText::new(n).size(14.0).color(tokens.text_secondary));
        } else if let Some(why) = overlay_refusal(slot, input.lang).filter(|_| searching && !results.contains(&OVERLAY_CODE) && ranked_search(&state.query, |_| true).contains(&OVERLAY_CODE)) {
            ui.label(RichText::new(why).size(14.0).color(tokens.text_secondary));
        }
    });
    ui.add_enabled_ui(!state.listening, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (i, s) in secs.iter().enumerate() {
                if chip(ui, tokens, &section_name(*s, input.lang), !searching && i == state.section, Vec2::ZERO).clicked() {
                    state.section = i;
                    state.query.clear();
                }
            }
        });
    });
    ui.add_space(4.0);
    let code_button = |ui: &mut egui::Ui, code: &str| {
        let on = current_code == Some(code) && current.is_some_and(|a| a.layer.is_none() && a.macro_.is_none());
        let r = chip(ui, tokens, &display(code), on, Vec2::new(34.0, 28.0));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, display(code)));
        r.on_hover_text(tooltip(code, input.lang).unwrap_or(code))
    };
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_enabled_ui(!state.listening, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            if searching {
                if results.is_empty() && macro_hits.is_empty() {
                    ui.label(RichText::new(text(Text::NoResults, input.lang)).size(14.0).color(tokens.text_secondary));
                }
                ui.horizontal_wrapped(|ui| {
                    for code in &results {
                        if code_button(ui, code).clicked() {
                            picked = Some(Picked::Choice(KeyChoice::Code((*code).to_owned())));
                        }
                    }
                });
                for m in &macro_hits {
                    if ui.add(egui::Button::new(RichText::new(macro_title(m, input.lang)).size(14.0).color(tokens.text)).stroke(Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.5)))).clicked() {
                        picked = Some(Picked::Macro((*m).clone()));
                    }
                }
                return;
            }
            match secs.get(state.section).copied().unwrap_or(Section::Group(0)) {
                Section::Group(g) => {
                    ui.horizontal_wrapped(|ui| {
                        for code in groups[g].codes.iter().filter(|c| offers(slot, c)) {
                            if code_button(ui, code).clicked() {
                                picked = Some(Picked::Choice(KeyChoice::Code((*code).to_owned())));
                            }
                        }
                    });
                }
                Section::Layers => {
                    if kinds.len() > 1 {
                        ui.horizontal_wrapped(|ui| {
                            for (i, (_, name)) in kinds.iter().enumerate() {
                                if chip(ui, tokens, name, i == state.layer_kind, Vec2::ZERO).clicked() {
                                    state.layer_kind = i;
                                }
                            }
                        });
                    } else if let Some((_, name)) = kinds.first() {
                        ui.label(RichText::new(*name).size(14.0).color(tokens.text_secondary));
                    }
                    ui.add_space(2.0);
                    ui.label(RichText::new(text(Text::TowardLayer, input.lang)).size(14.0).color(tokens.text_secondary));
                    let code = kinds.get(state.layer_kind).map_or("MO", |k| k.0);
                    ui.horizontal_wrapped(|ui| {
                        for (i, title) in input.layer_titles.iter().enumerate() {
                            let on = current.is_some_and(|a| a.code == code && a.layer == Some(i));
                            if chip(ui, tokens, title, on, Vec2::new(34.0, 28.0)).clicked() {
                                picked = Some(Picked::Choice(KeyChoice::Layer { code: code.to_owned(), layer: i }));
                            }
                        }
                    });
                }
                Section::Macros => {
                    for m in &input.macros {
                        let on = current.and_then(|a| a.macro_.as_ref()) == Some(m);
                        if chip(ui, tokens, &macro_title(m, input.lang), on, Vec2::new(0.0, 28.0)).clicked() {
                            picked = Some(Picked::Macro(m.clone()));
                        }
                    }
                }
            }
        });
    });
    picked
}

fn slot_tab(ui: &mut egui::Ui, tokens: &Tokens, state: &mut InspectorState, input: &InspectorInput, events: &mut Vec<InspectorEvent>) {
    let key = &input.key;
    let lang = input.lang;
    let (title, action, removable) = match state.tab {
        Tab::Tap => (text(Text::SlotTap, lang), key.tap.as_ref(), false),
        Tab::Hold => (text(Text::SlotHold, lang), key.hold.as_ref(), true),
        _ => (text(Text::SlotDouble, lang), key.double_tap.as_ref(), true),
    };
    let which = state.tab;
    let has_tap = key.tap.is_some();
    let set = |c: KeyChoice| match which {
        Tab::Tap => KeyEdit::SetTap(c),
        Tab::Hold => KeyEdit::SetHold(Some(c)),
        _ => KeyEdit::SetDoubleTap(Some(c)),
    };
    let remove = || match which {
        Tab::Hold => KeyEdit::SetHold(None),
        _ => KeyEdit::SetDoubleTap(None),
    };
    ui.label(RichText::new(title).size(14.0).color(tokens.text_secondary));
    ui.label(RichText::new(slot_text(action, lang)).size(22.0).strong().color(tokens.text));
    if state.choosing {
        let pick_slot = match which {
            Tab::Hold => hold_slot(has_tap),
            Tab::DoubleTap => PickSlot::DoubleTap,
            _ => PickSlot::Tap,
        };
        match picker(ui, tokens, state, input, pick_slot, action) {
            Some(Picked::Choice(c)) => {
                events.push(InspectorEvent::Edit(set(c)));
                state.choosing = false;
            }
            Some(Picked::Macro(m)) => {
                events.push(InspectorEvent::Edit(KeyEdit::SetMacro(Some(m))));
                state.choosing = false;
            }
            None => {}
        }
        return;
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let label = text(if action.is_some() { Text::Change } else { Text::Choose }, lang);
        let go = egui::Button::new(RichText::new(label).size(15.0).color(tokens.on_accent)).fill(tokens.accent);
        if ui.add(go).clicked() {
            state.choosing = true;
            state.focus_search = true;
            state.query.clear();
            state.notice = None;
            state.listening = false;
            let pick_slot = match which {
                Tab::Hold => hold_slot(has_tap),
                Tab::DoubleTap => PickSlot::DoubleTap,
                _ => PickSlot::Tap,
            };
            let secs = sections(pick_slot, !input.macros.is_empty());
            let wanted = match action {
                Some(a) if a.macro_.is_some() => Some(Section::Macros),
                Some(a) if a.layer.is_some() => Some(Section::Layers),
                Some(a) => group_of(&a.code).map(Section::Group),
                None => None,
            };
            state.section = wanted.and_then(|w| secs.iter().position(|s| *s == w)).unwrap_or(0);
            if let Some(i) = action.and_then(|a| layer_kinds(pick_slot, lang).iter().position(|k| k.0 == a.code)) {
                state.layer_kind = i;
            }
        }
        if removable {
            if ui.add_enabled(action.is_some(), egui::Button::new(RichText::new(text(Text::StepRemove, lang)).size(15.0).color(tokens.text)).stroke(Stroke::new(1.5, tokens.text_secondary))).clicked() {
                events.push(InspectorEvent::Edit(remove()));
            }
        } else {
            if secondary_button(ui, tokens, text(Text::Transparent, lang)).clicked() {
                events.push(InspectorEvent::Edit(KeyEdit::SetTap(KeyChoice::Transparent)));
            }
            if secondary_button(ui, tokens, text(Text::NoAction, lang)).clicked() {
                events.push(InspectorEvent::Edit(KeyEdit::SetTap(KeyChoice::None)));
            }
        }
    });
    if !removable {
        return;
    }
    ui.add_space(4.0);
    let hint = text(if state.tab == Tab::Hold { Text::HoldHint } else { Text::DoubleHint }, lang);
    ui.label(RichText::new(hint).size(14.0).color(tokens.text_secondary));
}

fn color_tab(ui: &mut egui::Ui, tokens: &Tokens, input: &InspectorInput, events: &mut Vec<InspectorEvent>) {
    let own = input.key.glow_color.as_deref().and_then(parse);
    let from_layer = input.layer_color.as_deref().and_then(parse);
    let shown = own.or(from_layer);
    ui.label(RichText::new(text(Text::KeyColor, input.lang)).size(14.0).color(tokens.text_secondary));
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(44.0, 28.0), Sense::hover());
        match shown {
            Some(c) => {
                ui.painter().rect_filled(rect, CornerRadius::same(6), c);
            }
            None => {
                ui.painter().line_segment([rect.left_bottom(), rect.right_top()], Stroke::new(2.0, tokens.text_secondary));
            }
        }
        ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.5, tokens.text_secondary), StrokeKind::Inside);
        let note = match (&input.key.glow_color, own, from_layer) {
            (Some(h), Some(_), _) => h.to_lowercase(),
            (_, _, Some(_)) => msg(&Msg::ColorFromLayer { hex: &input.layer_color.as_deref().unwrap_or("").to_lowercase() }, input.lang),
            _ => text(Text::ColorOff, input.lang).to_owned(),
        };
        ui.label(RichText::new(note).size(18.0).color(tokens.text));
    });
    ui.add_space(6.0);
    ui.label(RichText::new(text(Text::Swatch, input.lang)).size(14.0).color(tokens.text_secondary));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
        for hex in &input.swatch {
            let Some(c) = parse(hex) else { continue };
            let on = input.key.glow_color.as_deref().and_then(parse) == Some(c);
            let (rect, r) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::same(6), c);
            let stroke = if on { Stroke::new(3.0, tokens.accent) } else { Stroke::new(1.5, tokens.text_secondary) };
            ui.painter().rect_stroke(rect, CornerRadius::same(6), stroke, StrokeKind::Inside);
            let name = msg(&Msg::ColorHex { hex }, input.lang);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
            if r.on_hover_text(hex.as_str()).clicked() {
                events.push(InspectorEvent::Edit(KeyEdit::SetColor(Some(hex.to_lowercase()))));
            }
        }
    });
    ui.add_space(8.0);
    let reset = egui::Button::new(RichText::new(text(Text::UseLayerColor, input.lang)).size(15.0).color(tokens.text)).stroke(Stroke::new(1.5, tokens.text_secondary));
    if ui.add_enabled(input.key.glow_color.is_some(), reset).clicked() {
        events.push(InspectorEvent::Edit(KeyEdit::SetColor(None)));
    }
}

/// Disegna l'ispettore in `rect` (già calcolato da `inspector_rect`).
pub fn inspector(ui: &mut egui::Ui, glass: &mut Glass, tokens: &Tokens, rect: Rect, input: &InspectorInput, state: &mut InspectorState, open_t: f32) -> Vec<InspectorEvent> {
    let ppp = ui.ctx().pixels_per_point();
    if state.for_key != Some((input.layer, input.index)) {
        state.for_key = Some((input.layer, input.index));
        state.choosing = false;
        state.listening = false;
        state.notice = None;
    }
    glass.alpha = crate::anim::alpha(open_t);
    glass.pane(ui.painter(), rect, tokens.radius_panel, None, ppp);
    glass.alpha = 1.0;
    ui.set_opacity(crate::anim::alpha(open_t));
    // Il pannello assorbe i clic: sotto di lui non si seleziona nulla.
    ui.interact(rect, ui.make_persistent_id("inspector-body"), Sense::click_and_drag());
    let mut events = Vec::new();
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(PAD)), |ui| {
        ui.set_clip_rect(rect.shrink(4.0));
        let head = format!("{} · {}", slot_text(input.key.tap.as_ref(), input.lang), input.layer_title);
        ui.horizontal(|ui| {
            ui.label(RichText::new(head).size(17.0).strong().color(tokens.text));
            if input.edited {
                ui.label(RichText::new(text(Text::Modified, input.lang)).size(14.0).color(tokens.text_secondary));
            }
        });
        tabs(ui, tokens, input.lang, state);
        ui.add_space(4.0);
        match state.tab {
            Tab::Color => color_tab(ui, tokens, input, &mut events),
            _ => slot_tab(ui, tokens, state, input, &mut events),
        }
        if input.edited && !state.choosing {
            ui.add_space(6.0);
            if secondary_button(ui, tokens, text(Text::RevertKey, input.lang)).clicked() {
                events.push(InspectorEvent::Revert);
            }
        }
    });
    events
}

/// Altezza del pannello per il contenuto della scheda corrente.
pub fn height(state: &InspectorState, input: &InspectorInput) -> f32 {
    let head = 2.0 * PAD + 26.0 + 4.0 + 70.0;
    let revert = if input.edited && !state.choosing { 44.0 } else { 0.0 };
    let body = if state.choosing {
        return LIST_HEIGHT;
    } else {
        match state.tab {
            Tab::Tap => 150.0,
            Tab::Hold | Tab::DoubleTap => 160.0,
            Tab::Color => {
                let per_row = ((WIDTH - 2.0 * PAD) / 34.0).floor().max(1.0);
                let rows = (input.swatch.len() as f32 / per_row).ceil().max(1.0);
                150.0 + rows * 34.0
            }
        }
    };
    head + body + revert
}

/// Dove sta il pannello, in coordinate di schermo.
pub struct Where<'a> {
    pub key: Rect,
    pub tiles: &'a [Rect],
    pub board: Rect,
    pub avoid: &'a [Rect],
    pub bounds: Rect,
    pub gap: f32,
}

fn to_r(r: Rect) -> R {
    R::new(r.min.x, r.min.y, r.width(), r.height())
}

fn from_r(r: R) -> Rect {
    Rect::from_min_size(egui::pos2(r.x, r.y), Vec2::new(r.w, r.h))
}

/// Rettangolo del pannello per un tasto, alto quanto serve al contenuto.
pub fn panel_rect(at: &Where, height: f32) -> Rect {
    let tiles: Vec<R> = at.tiles.iter().copied().map(to_r).collect();
    let avoid: Vec<R> = at.avoid.iter().copied().map(to_r).collect();
    let p = Placement { key: to_r(at.key), tiles: &tiles, board: to_r(at.board), avoid: &avoid, bounds: to_r(at.bounds), gap: at.gap };
    let out = inspector_rect(&p, (WIDTH, height));
    from_r(out)
}

/// Linea discreta dal pannello al tasto, se sono lontani e se non attraversa
/// altre tessere (altrimenti basta l'evidenza del tasto selezionato).
pub fn draw_link(ui: &egui::Ui, tokens: &Tokens, panel: Rect, key: Rect, tiles: &[Rect]) {
    if let Some((a, b)) = link_points(to_r(panel), to_r(key), 24.0) {
        let (a, b) = (egui::pos2(a.0, a.1), egui::pos2(b.0, b.1));
        let crosses = tiles.iter().filter(|t| **t != key).any(|t| segment_hits(a, b, *t));
        if crosses {
            return;
        }
        let stroke = Stroke::new(1.5, tokens.accent.gamma_multiply(0.8));
        ui.painter().line_segment([a, b], stroke);
        ui.painter().circle_filled(b, 3.5, tokens.accent);
    }
}

/// Vero se il segmento a–b entra nel rettangolo (campionato ogni 2 pt).
fn segment_hits(a: egui::Pos2, b: egui::Pos2, r: Rect) -> bool {
    let steps = ((b - a).length() / 2.0).ceil().max(1.0) as usize;
    (0..=steps).any(|i| r.contains(a + (b - a) * (i as f32 / steps as f32)))
}
