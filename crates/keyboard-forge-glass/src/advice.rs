//! Pannello dei consigli della heatmap: vetro a destra della tastiera. Disegna soltanto:
//! restituisce l'azione di «Applica» che applica `GlassApp`.
use eframe::egui::{self, RichText, Sense};
use keyboard_forge_presentation::advice_panel::{AdviceAction, AdviceView};
use keyboard_forge_presentation::i18n::{text, Lang, Text};

use crate::style::secondary_button;
use crate::{Glass, Tokens};

/// Larghezza del pannello.
pub const WIDTH: f32 = 340.0;
const PAD: f32 = 16.0;

pub fn advice_panel(ui: &mut egui::Ui, glass: &mut Glass, tokens: &Tokens, rect: egui::Rect, view: &AdviceView, lang: Lang) -> Option<AdviceAction> {
    let ppp = ui.ctx().pixels_per_point();
    glass.pane(ui.painter(), rect, tokens.radius_panel, None, ppp);
    ui.interact(rect, ui.make_persistent_id("advice-body"), Sense::click_and_drag());
    let mut chosen = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(PAD)), |ui| {
        ui.set_clip_rect(rect.shrink(4.0));
        ui.label(RichText::new(text(Text::AdviceTitle, lang)).size(17.0).strong().color(tokens.text));
        ui.add_space(6.0);
        match view {
            AdviceView::NotEnough { total } => {
                ui.label(RichText::new(text(Text::AdviceNotEnough, lang)).size(15.0).color(tokens.text));
                ui.add_space(6.0);
                ui.label(RichText::new(format!("{total} / 1000")).size(14.0).color(tokens.text_secondary));
            }
            AdviceView::Nothing => {
                ui.label(RichText::new(text(Text::AdviceNone, lang)).size(15.0).color(tokens.text));
            }
            AdviceView::Items(items) => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (i, item) in items.iter().enumerate() {
                        ui.push_id(i, |ui| {
                            ui.label(RichText::new(&item.text).size(15.0).color(tokens.text));
                            if let Some(action) = item.action {
                                let label = match action {
                                    AdviceAction::OpenKey { .. } => Text::AdviceApply,
                                    AdviceAction::ShowLayer(_) => Text::AdviceShowLayer,
                                };
                                if secondary_button(ui, tokens, text(label, lang)).clicked() {
                                    chosen = Some(action);
                                }
                            }
                        });
                        if i + 1 < items.len() {
                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(6.0);
                        }
                    }
                });
            }
        }
    });
    chosen
}
