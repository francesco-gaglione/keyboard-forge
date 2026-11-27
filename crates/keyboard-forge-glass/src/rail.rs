//! Binario dei layer: schede verticali di vetro con miniatura, trascinamento per
//! riordinare, «+» per aggiungere, menu per rinominare, spostare ed eliminare.
//! Disegna soltanto: restituisce gli eventi, li applica `GlassApp` tramite `Forge`.
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use keyboard_forge_domain::layers::MAX_LAYERS;
use keyboard_forge_domain::KeyboardModel;
use keyboard_forge_presentation::board::mini_rects;
use keyboard_forge_presentation::i18n::{msg, text as tr, Lang, Msg, Text};
use keyboard_forge_presentation::layer_logic::drop_index;

use crate::style::secondary_button;
use crate::{Glass, Tokens};

/// Larghezza del binario.
pub const RAIL_W: f32 = 196.0;
const GAP: f32 = 8.0;
const ADD_H: f32 = 38.0;
const PAD: f32 = 9.0;

/// Una scheda: nome, colore del layer e, in Live e Heatmap, se la tastiera è su di lui.
#[derive(Debug, Clone, PartialEq)]
pub struct RailCard {
    pub title: String,
    pub color: [u8; 3],
    pub follows: bool,
}

/// Cosa chiede il binario; lo applica l'app.
#[derive(Debug, Clone, PartialEq)]
pub enum RailEvent {
    Pick(usize),
    Add,
    Move { from: usize, to: usize },
    AskRename(usize),
    AskRemove(usize),
    Rename(usize, String),
    Remove(usize),
}

/// Stato di vista del binario.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RailState {
    /// Layer che si sta trascinando.
    pub dragging: Option<usize>,
}

/// Finestra dei layer aperta, se c'è.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum LayerDialog {
    #[default]
    Closed,
    Rename { layer: usize, text: String },
    ConfirmRemove { layer: usize },
    /// Il nucleo ha rifiutato: titolo, motivo ed eventuale elenco di cosa cambiare.
    Refused { title: String, reason: String, uses: Vec<String> },
}

/// Dati in ingresso al binario.
pub struct RailView<'a> {
    pub cards: &'a [RailCard],
    pub shown: usize,
    /// In Modifica: trascinamento, «+» e menu.
    pub editable: bool,
    pub model: KeyboardModel,
    pub lang: Lang,
}

/// Altezza di una scheda perché tutte stiano nel binario.
pub fn card_height(avail: f32, count: usize, editable: bool) -> f32 {
    let add = if editable { ADD_H + GAP } else { 0.0 };
    let n = count.max(1) as f32;
    ((avail - add - GAP * (n - 1.0)) / n).clamp(46.0, 92.0)
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn menu_items(ui: &mut egui::Ui, lang: Lang, i: usize, count: usize, events: &mut Vec<RailEvent>) {
    let mut pick = |ui: &mut egui::Ui, text: &str, enabled: bool, ev: RailEvent| {
        if ui.add_enabled(enabled, egui::Button::new(text)).clicked() {
            events.push(ev);
            ui.close();
        }
    };
    pick(ui, tr(Text::RenameEllipsis, lang), true, RailEvent::AskRename(i));
    pick(ui, tr(Text::MoveUp, lang), i > 0, RailEvent::Move { from: i, to: i.saturating_sub(1) });
    pick(ui, tr(Text::MoveDown, lang), i + 1 < count, RailEvent::Move { from: i, to: i + 1 });
    ui.separator();
    pick(ui, tr(Text::DeleteLayer, lang), count > 1, RailEvent::AskRemove(i));
}

fn draw_mini(painter: &egui::Painter, model: KeyboardModel, area: Rect, color: Color32) {
    let ((w, h), rects) = mini_rects(model, area.width(), area.height());
    let origin = area.center() - Vec2::new(w, h) / 2.0;
    for r in rects {
        let rect = Rect::from_min_size(origin + Vec2::new(r.x, r.y), Vec2::new(r.w, r.h));
        painter.rect_filled(rect, CornerRadius::same(1), color);
    }
}

fn card_text(tokens: &Tokens, index: usize, card: &RailCard) -> (String, Color32) {
    let follows = if card.follows { "● " } else { "" };
    (format!("{follows}{} {}", index + 1, card.title), tokens.text)
}

/// Disegna il binario in `rect` e restituisce gli eventi.
pub fn layer_rail(ui: &mut egui::Ui, glass: &mut Glass, tokens: &Tokens, rect: Rect, view: &RailView, state: &mut RailState) -> Vec<RailEvent> {
    let ppp = ui.ctx().pixels_per_point();
    let count = view.cards.len();
    let mut events = Vec::new();
    let h = card_height(rect.height(), count, view.editable);
    let slot = |i: usize| Rect::from_min_size(rect.min + Vec2::new(0.0, i as f32 * (h + GAP)), Vec2::new(rect.width(), h));
    let centers: Vec<f32> = (0..count).map(|i| slot(i).center().y).collect();
    let pointer = ui.ctx().pointer_interact_pos();
    let mut dragged_title: Option<(usize, Rect)> = None;

    for (i, card) in view.cards.iter().enumerate() {
        let r = slot(i);
        let active = i == view.shown;
        glass.pane(ui.painter(), r, tokens.radius_control + 4.0, None, ppp);
        let painter = ui.painter();
        let radius = CornerRadius::same((tokens.radius_control + 4.0) as u8);
        if active {
            painter.rect_filled(r, radius, tokens.accent.gamma_multiply(0.16));
            painter.rect_stroke(r, radius, Stroke::new(2.0, tokens.accent), StrokeKind::Inside);
        }
        // Colore del layer: una barretta sul bordo sinistro.
        let bar = Rect::from_min_size(r.min + Vec2::new(0.0, 10.0), Vec2::new(4.0, r.height() - 20.0));
        painter.rect_filled(bar, CornerRadius::same(2), rgb(card.color));

        let sense = if view.editable { Sense::click_and_drag() } else { Sense::click() };
        let resp = ui.interact(r, ui.make_persistent_id(("rail-card", i)), sense);
        let (label, color) = card_text(tokens, i, card);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Layer {label}")));
        if resp.hovered() && !active {
            ui.painter().rect_stroke(r, radius, Stroke::new(1.0, tokens.accent.gamma_multiply(0.6)), StrokeKind::Inside);
        }
        let inner = r.shrink2(Vec2::new(PAD + 4.0, PAD - 3.0));
        let title_h = 18.0;
        let more_w = if view.editable { 22.0 } else { 0.0 };
        let title_rect = Rect::from_min_size(inner.min, Vec2::new(inner.width() - more_w, title_h));
        ui.painter().with_clip_rect(title_rect).text(title_rect.left_center(), Align2::LEFT_CENTER, &label, FontId::proportional(14.0), color);
        let mini_area = Rect::from_min_max(egui::pos2(inner.min.x, inner.min.y + title_h + 3.0), inner.max);
        let mini_color = rgb(card.color).gamma_multiply(if active { 1.0 } else { 0.8 });
        draw_mini(ui.painter(), view.model, mini_area, mini_color);

        if view.editable {
            let more_rect = Rect::from_min_size(egui::pos2(inner.max.x - more_w + 2.0, inner.min.y - 1.0), Vec2::new(more_w - 2.0, title_h + 2.0));
            let more = ui.interact(more_rect, ui.make_persistent_id(("rail-more", i)), Sense::click());
            more.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, msg(&Msg::LayerMenu { number: i + 1 }, view.lang)));
            let hot = more.hovered() || more.is_pointer_button_down_on();
            if hot {
                ui.painter().rect_filled(more_rect, CornerRadius::same(5), tokens.text.gamma_multiply(0.14));
            }
            ui.painter().text(more_rect.center(), Align2::CENTER_CENTER, "⋯", FontId::proportional(16.0), tokens.text);
            egui::Popup::menu(&more).show(|ui| menu_items(ui, view.lang, i, count, &mut events));
            resp.context_menu(|ui| menu_items(ui, view.lang, i, count, &mut events));
            if resp.drag_started() {
                state.dragging = Some(i);
            }
            if state.dragging == Some(i) {
                if let Some(p) = pointer {
                    dragged_title = Some((i, Rect::from_center_size(egui::pos2(r.center().x, p.y.clamp(rect.min.y + h / 2.0, rect.max.y - h / 2.0)), r.size())));
                }
                ui.painter().rect_filled(r, radius, tokens.solid_panel.gamma_multiply(0.55));
                if resp.drag_stopped() {
                    if let Some(p) = pointer {
                        let to = drop_index(i, &centers, p.y);
                        if to != i {
                            events.push(RailEvent::Move { from: i, to });
                        }
                    }
                    state.dragging = None;
                }
            }
        }
        if resp.clicked() {
            events.push(RailEvent::Pick(i));
        }
    }

    // Segno di inserimento e scheda fantasma durante il trascinamento.
    if let (Some(from), Some(p)) = (state.dragging, pointer) {
        let to = drop_index(from, &centers, p.y);
        if to != from {
            let y = if to < from { slot(to).min.y - GAP / 2.0 } else { slot(to).max.y + GAP / 2.0 };
            ui.painter().line_segment([egui::pos2(rect.min.x + 6.0, y), egui::pos2(rect.max.x - 6.0, y)], Stroke::new(3.0, tokens.accent));
        }
    }
    if let Some((i, ghost)) = dragged_title {
        let painter = ui.painter();
        painter.rect_filled(ghost, CornerRadius::same(12), tokens.solid_panel.gamma_multiply(0.92));
        painter.rect_stroke(ghost, CornerRadius::same(12), Stroke::new(2.0, tokens.accent), StrokeKind::Inside);
        let (label, color) = card_text(tokens, i, &view.cards[i]);
        painter.text(ghost.left_top() + Vec2::new(PAD + 4.0, PAD + 8.0), Align2::LEFT_CENTER, label, FontId::proportional(14.0), color);
        draw_mini(painter, view.model, Rect::from_min_max(ghost.min + Vec2::new(PAD + 4.0, PAD + 20.0), ghost.max - Vec2::splat(PAD)), rgb(view.cards[i].color));
    }

    if view.editable {
        let r = Rect::from_min_size(rect.min + Vec2::new(0.0, count as f32 * (h + GAP)), Vec2::new(rect.width(), ADD_H));
        let full = count >= MAX_LAYERS;
        glass.pane(ui.painter(), r, ADD_H / 2.0, None, ppp);
        let resp = ui.interact(r, ui.make_persistent_id("rail-add"), if full { Sense::hover() } else { Sense::click() });
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !full, tr(Text::CmdAddLayer, view.lang)));
        let alpha = if full { 0.5 } else { 1.0 };
        if resp.hovered() && !full {
            ui.painter().rect_stroke(r, CornerRadius::same((ADD_H / 2.0) as u8), Stroke::new(1.5, tokens.accent), StrokeKind::Inside);
        }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, tr(Text::NewLayerButton, view.lang), FontId::proportional(14.0), tokens.text.gamma_multiply(alpha));
        let resp = if full { resp.on_hover_text(msg(&Msg::LayerLimit { max: MAX_LAYERS }, view.lang)) } else { resp.on_hover_text(tr(Text::CmdAddLayer, view.lang)) };
        if resp.clicked() {
            events.push(RailEvent::Add);
        }
    }
    events
}

/// Finestre dei layer (modali): rinomina, conferma dell'eliminazione, rifiuto del nucleo.
/// Restituisce l'evento confermato, se c'è.
pub fn layer_dialog(ctx: &egui::Context, dialog: &mut LayerDialog, tokens: &Tokens, lang: Lang, title_of: &dyn Fn(usize) -> String) -> Option<RailEvent> {
    let frame = egui::Frame::popup(&ctx.global_style()).fill(tokens.solid_panel).inner_margin(20.0);
    let mut event = None;
    let mut close = false;
    match dialog {
        LayerDialog::Closed => return None,
        LayerDialog::Rename { layer, text } => {
            let modal = egui::Modal::new(egui::Id::unique("glass_layer_rename")).frame(frame).show(ctx, |ui| {
                ui.set_width(340.0);
                ui.label(RichText::new(tr(Text::RenameLayer, lang)).size(22.0).color(tokens.text));
                ui.add_space(8.0);
                let label = ui.label(RichText::new(tr(Text::FieldName, lang)).size(16.0).color(tokens.text)).id;
                let field = ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY)).labelled_by(label);
                if !field.has_focus() && !field.lost_focus() {
                    field.request_focus();
                }
                let submitted = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.label(RichText::new(tr(Text::RenameHint, lang)).size(15.0).color(tokens.text_secondary));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let ok = egui::Button::new(RichText::new(tr(Text::Rename, lang)).size(15.0).color(tokens.on_accent)).fill(tokens.accent);
                    if ui.add(ok).clicked() || submitted {
                        event = Some(RailEvent::Rename(*layer, text.clone()));
                        close = true;
                    }
                    if secondary_button(ui, tokens, tr(Text::Cancel, lang)).clicked() {
                        close = true;
                    }
                });
            });
            close |= modal.should_close();
        }
        LayerDialog::ConfirmRemove { layer } => {
            let name = title_of(*layer);
            let modal = egui::Modal::new(egui::Id::unique("glass_layer_remove")).frame(frame).show(ctx, |ui| {
                ui.set_width(360.0);
                ui.label(RichText::new(tr(Text::DeleteLayerTitle, lang)).size(22.0).color(tokens.text));
                ui.add_space(8.0);
                ui.label(RichText::new(msg(&Msg::DeleteLayerAsk { name: &name }, lang)).size(16.0).color(tokens.text));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let del = egui::Button::new(RichText::new(tr(Text::Delete, lang)).size(15.0).color(Color32::WHITE)).fill(Color32::from_rgb(190, 30, 45));
                    if ui.add(del).clicked() {
                        event = Some(RailEvent::Remove(*layer));
                        close = true;
                    }
                    if secondary_button(ui, tokens, tr(Text::Cancel, lang)).clicked() {
                        close = true;
                    }
                });
            });
            close |= modal.should_close();
        }
        LayerDialog::Refused { title, reason, uses } => {
            let modal = egui::Modal::new(egui::Id::unique("glass_layer_refused")).frame(frame).show(ctx, |ui| {
                ui.set_width(360.0);
                ui.label(RichText::new(msg(&Msg::LayerNotChanged { title }, lang)).size(22.0).color(tokens.text));
                ui.add_space(8.0);
                ui.label(RichText::new(reason.as_str()).size(16.0).color(tokens.text));
                if !uses.is_empty() {
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        for u in uses.iter() {
                            ui.label(RichText::new(format!("• {u}")).size(16.0).color(tokens.text));
                        }
                    });
                }
                ui.add_space(10.0);
                let ok = egui::Button::new(RichText::new(tr(Text::Close, lang)).size(15.0).color(tokens.on_accent)).fill(tokens.accent);
                if ui.add(ok).clicked() {
                    close = true;
                }
            });
            close |= modal.should_close();
        }
    }
    if close {
        *dialog = LayerDialog::Closed;
    }
    event
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_always_fit_the_rail() {
        for count in 1..=MAX_LAYERS {
            let h = card_height(560.0, count, true);
            assert!((46.0..=92.0).contains(&h));
            let total = count as f32 * (h + GAP) + ADD_H;
            assert!(total <= 560.0 + GAP + 1.0, "{count} schede: {total}");
        }
    }
}
