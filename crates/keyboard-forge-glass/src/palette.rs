//! Palette comandi (Ctrl+K): foglio di vetro in alto al centro con il campo di ricerca,
//! l'elenco filtrato e la scorciatoia di ogni voce. Disegna soltanto: restituisce gli
//! eventi, li applica l'app.
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Key, Modifiers, Pos2, Rect, RichText, Sense, Vec2};
use keyboard_forge_presentation::i18n::{msg, text, Lang, Msg, Text};
use keyboard_forge_presentation::commands::{self, Command, CommandItem, Key as ShortKey, Shortcut};

use crate::{anim, Glass, Theme, Tokens};

pub const WIDTH: f32 = 620.0;
const TOP: f32 = 84.0;
const ROW_H: f32 = 40.0;
const FIELD_H: f32 = 44.0;
const VISIBLE: usize = 8;

#[derive(Clone, Debug, Default)]
pub struct PaletteState {
    pub open: bool,
    pub query: String,
    pub selected: usize,
    /// Comando distruttivo in attesa del secondo Invio.
    pub armed: Option<Command>,
}

impl PaletteState {
    pub fn opened(query: &str) -> Self {
        Self { open: true, query: query.to_owned(), selected: 0, armed: None }
    }
}

#[derive(Debug, PartialEq)]
pub enum PaletteEvent {
    Run(Command),
    Close,
}

/// Comandi che chiedono una conferma prima di agire.
fn needs_confirm(command: Command) -> bool {
    command == Command::RevertAll
}

/// Tasto di una scorciatoia nel tipo di egui.
pub fn egui_key(key: ShortKey) -> Key {
    match key {
        ShortKey::Letter(c) => Key::from_name(&c.to_ascii_uppercase().to_string()).unwrap_or(Key::Questionmark),
        ShortKey::Digit(d) => [Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9][d as usize % 10],
        ShortKey::Comma => Key::Comma,
        ShortKey::Escape => Key::Escape,
    }
}

/// La scorciatoia è stata premuta in questo fotogramma (e la consuma).
pub fn pressed(ctx: &egui::Context, s: &Shortcut) -> bool {
    let mods = Modifiers { ctrl: s.ctrl, command: false, shift: s.shift, alt: false, mac_cmd: false };
    ctx.input_mut(|i| i.consume_key(mods, egui_key(s.key)))
}

/// Disegna la palette; `items` sono tutte le voci disponibili nel contesto.
#[allow(clippy::too_many_arguments)]
pub fn palette(ctx: &egui::Context, glass: &mut Glass, tokens: &Tokens, items: &[CommandItem], state: &mut PaletteState, open_t: f32, live: bool, lang: Lang) -> Vec<PaletteEvent> {
    let mut events = Vec::new();
    let ppp = ctx.pixels_per_point();
    let found = commands::filter(items, &state.query);
    state.selected = state.selected.min(found.len().saturating_sub(1));
    // Frecce e Invio si consumano prima del campo, che altrimenti li userebbe per sé.
    let (down, up, enter) = if live {
        ctx.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::ArrowDown), i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::Enter)))
    } else {
        (false, false, false)
    };
    if down {
        state.selected = commands::move_selection(state.selected, found.len(), 1);
    }
    if up {
        state.selected = commands::move_selection(state.selected, found.len(), -1);
    }
    let shown = found.len().min(VISIBLE);
    let list_h = if found.is_empty() { ROW_H } else { shown as f32 * ROW_H };
    let pad = tokens.space_md;
    let footer_h = 28.0;
    let height = pad + FIELD_H + tokens.space_sm + list_h + tokens.space_sm + footer_h + pad * 0.5;
    let width = WIDTH.min(ctx.content_rect().width() - 2.0 * tokens.space_lg);
    let rect = Rect::from_min_size(Pos2::new(ctx.content_rect().center().x - width / 2.0, ctx.content_rect().min.y + TOP + anim::lift(open_t)), Vec2::new(width, height));
    let al = anim::alpha(open_t);
    let mut run: Option<Command> = None;
    let modal = egui::Modal::new(egui::Id::unique("glass_palette")).backdrop_color(anim::scrim(tokens, open_t)).frame(egui::Frame::NONE).show(ctx, |ui| {
        ui.allocate_rect(rect, Sense::hover());
        glass.alpha = al;
        glass.pane(ui.painter(), rect, tokens.radius_panel, None, ppp);
        glass.alpha = 1.0;
        ui.set_opacity(al);
        let inner = rect.shrink2(Vec2::new(pad, pad));
        // Campo di ricerca.
        let field_rect = Rect::from_min_size(inner.min, Vec2::new(inner.width(), FIELD_H));
        let before = state.query.clone();
        let hint = RichText::new(text(Text::SearchCommandHint, lang)).color(tokens.text_secondary);
        let mut field_ui = ui.new_child(egui::UiBuilder::new().max_rect(field_rect));
        if tokens.theme == Theme::Dark {
            field_ui.style_mut().visuals.extreme_bg_color = Color32::from_rgb(64, 62, 96);
        }
        let field = field_ui.add_sized(field_rect.size(), egui::TextEdit::singleline(&mut state.query).hint_text(hint).font(FontId::proportional(18.0)).text_color(tokens.text).margin(Vec2::new(12.0, 8.0)));
        if live {
            field.request_focus();
        }
        field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, text(Text::SearchCommand, lang)));
        if state.query != before {
            state.selected = 0;
            state.armed = None;
        }
        let found = commands::filter(items, &state.query);
        // Elenco.
        let list_top = field_rect.max.y + tokens.space_sm;
        let radius = CornerRadius::same(tokens.radius_control as u8);
        if found.is_empty() {
            let r = Rect::from_min_size(Pos2::new(inner.min.x, list_top), Vec2::new(inner.width(), ROW_H));
            ui.painter().text(Pos2::new(r.min.x + tokens.space_sm, r.center().y), Align2::LEFT_CENTER, msg(&Msg::NoCommandMatches { query: state.query.trim() }, lang), FontId::proportional(16.0), tokens.text_secondary);
        }
        let start = commands::window_start(state.selected, found.len(), VISIBLE);
        for (row, idx) in found.iter().skip(start).take(VISIBLE).enumerate() {
            let item = &items[*idx];
            let r = Rect::from_min_size(Pos2::new(inner.min.x, list_top + row as f32 * ROW_H), Vec2::new(inner.width(), ROW_H));
            let resp = ui.interact(r, ui.make_persistent_id(("palette-row", *idx)), Sense::click());
            let is_selected = start + row == state.selected;
            if is_selected {
                ui.painter().rect_filled(r.shrink2(Vec2::new(0.0, 2.0)), radius, tokens.accent.gamma_multiply(0.28));
            } else if resp.hovered() {
                ui.painter().rect_filled(r.shrink2(Vec2::new(0.0, 2.0)), radius, tokens.accent.gamma_multiply(0.12));
            }
            let armed = state.armed == Some(item.command);
            let title = if armed { msg(&Msg::ConfirmCommand { title: &item.title.to_lowercase() }, lang) } else { item.title.clone() };
            let color = if item.enabled() { tokens.text } else { tokens.text_secondary };
            ui.painter().text(Pos2::new(r.min.x + tokens.space_sm, r.center().y), Align2::LEFT_CENTER, title, FontId::proportional(16.0), if armed { tokens.danger } else { color });
            let right = Pos2::new(r.max.x - tokens.space_sm, r.center().y);
            match (item.disabled, item.shortcut) {
                (Some(reason), _) => {
                    ui.painter().text(right, Align2::RIGHT_CENTER, reason, FontId::proportional(14.0), tokens.text_secondary);
                }
                (None, Some(s)) => keycap(ui, tokens, right, &s.label(lang)),
                (None, None) => {}
            }
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, item.enabled(), item.title.clone()));
            if live && resp.clicked() && item.enabled() {
                state.selected = start + row;
                run = Some(item.command);
            }
        }
        let foot = Pos2::new(inner.min.x + tokens.space_sm, rect.max.y - pad * 0.5 - footer_h / 2.0);
        ui.painter().text(foot, Align2::LEFT_CENTER, text(Text::PaletteFooter, lang), FontId::proportional(13.0), tokens.text_secondary);
        if enter {
            if let Some(item) = found.get(state.selected).map(|i| &items[*i]).filter(|i| i.enabled()) {
                run = Some(item.command);
            }
        }
    });
    if let Some(command) = run.filter(|_| live) {
        if needs_confirm(command) && state.armed != Some(command) {
            state.armed = Some(command);
        } else {
            events.push(PaletteEvent::Run(command));
        }
    }
    if live && events.is_empty() && modal.should_close() {
        events.push(PaletteEvent::Close);
    }
    events
}

/// Scorciatoia a destra della riga, in una piccola targa.
fn keycap(ui: &egui::Ui, tokens: &Tokens, right_center: Pos2, text: &str) {
    let font = FontId::proportional(14.0);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, tokens.text);
    let size = galley.size() + Vec2::new(14.0, 6.0);
    let r = Rect::from_min_size(Pos2::new(right_center.x - size.x, right_center.y - size.y / 2.0), size);
    ui.painter().rect(r, CornerRadius::same(6), tokens.text_secondary.gamma_multiply(0.14), egui::Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.6)), egui::StrokeKind::Inside);
    ui.painter().galley(Pos2::new(r.min.x + 7.0, r.min.y + 3.0), galley, tokens.text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyboard_forge_presentation::commands::SHORTCUTS;

    #[test]
    fn every_shortcut_maps_to_a_real_key() {
        for (_, s) in SHORTCUTS {
            assert_ne!(egui_key(s.key), Key::Questionmark, "{}", s.label(Lang::It));
        }
        assert_eq!(egui_key(ShortKey::Letter('k')), Key::K);
        assert_eq!(egui_key(ShortKey::Digit(3)), Key::Num3);
    }

    #[test]
    fn confirm_only_for_discarding_edits() {
        assert!(needs_confirm(Command::RevertAll));
        assert!(!needs_confirm(Command::Flash));
    }
}
