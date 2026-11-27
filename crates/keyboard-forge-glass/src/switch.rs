//! Interruttore segmentato Modifica / Live / Heatmap, di vetro. Disegna soltanto:
//! restituisce la modalità scelta.
use eframe::egui::{self, Align2, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, Vec2};
use keyboard_forge_presentation::i18n::Lang;
use keyboard_forge_presentation::commands::{with_shortcut, Command};
use keyboard_forge_presentation::mode::Mode;

use crate::{Glass, Tokens};

const SEG_W: f32 = 104.0;
const HEIGHT: f32 = 38.0;
const INSET: f32 = 4.0;

/// Rettangolo dell'interruttore, centrato in alto in `area`.
pub fn switch_rect(area: Rect, top: f32) -> Rect {
    let w = SEG_W * Mode::ALL.len() as f32 + 2.0 * INSET;
    Rect::from_center_size(egui::pos2(area.center().x, area.min.y + top + HEIGHT / 2.0), Vec2::new(w, HEIGHT))
}

/// Disegna l'interruttore; la pillola della modalità attiva scorre verso la nuova.
pub fn mode_switch(ui: &mut egui::Ui, glass: &mut Glass, tokens: &Tokens, rect: Rect, current: Mode, animate: bool, lang: Lang) -> Option<Mode> {
    let ppp = ui.ctx().pixels_per_point();
    glass.pane(ui.painter(), rect, HEIGHT / 2.0, None, ppp);
    let index = Mode::ALL.iter().position(|m| *m == current).unwrap_or(0) as f32;
    let pos = ui.ctx().animate_value_with_time(ui.make_persistent_id("mode-switch-pill"), index, if animate { 0.18 } else { 0.0 });
    let inner = rect.shrink(INSET);
    let radius = CornerRadius::same(((HEIGHT - 2.0 * INSET) / 2.0) as u8);
    let pill = Rect::from_min_size(inner.min + Vec2::new(pos * SEG_W, 0.0), Vec2::new(SEG_W, inner.height()));
    ui.painter().rect_filled(pill, radius, tokens.accent);
    let mut chosen = None;
    for (i, mode) in Mode::ALL.iter().enumerate() {
        let seg = Rect::from_min_size(inner.min + Vec2::new(i as f32 * SEG_W, 0.0), Vec2::new(SEG_W, inner.height()));
        let resp = ui.interact(seg, ui.make_persistent_id(("mode-seg", i)), Sense::click());
        let resp = resp.on_hover_text(with_shortcut(mode.label(lang), Command::SetMode(*mode), lang));
        if resp.clicked() {
            chosen = Some(*mode);
        }
        if resp.hovered() && *mode != current {
            ui.painter().rect_stroke(seg, radius, Stroke::new(1.0, tokens.accent.gamma_multiply(0.6)), StrokeKind::Inside);
        }
        // Sotto la pillola il testo è quello normale; sopra, quello dell'accento.
        let color = if *mode == current { tokens.on_accent } else { tokens.text };
        ui.painter().text(seg.center(), Align2::CENTER_CENTER, mode.label(lang), FontId::proportional(15.0), color);
    }
    chosen
}
