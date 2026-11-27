//! Tastiera di vetro: tessere traslucide col colore del layer, selezione, hover e
//! dissolvenza al cambio layer. Disegna soltanto: restituisce il tasto cliccato.
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, Vec2};
use keyboard_forge_domain::{KeyKind, KeyboardModel};
use keyboard_forge_presentation::board::{tile_rects, TileInfo};

use crate::style::{Theme, Tokens};

/// Strati colorati di una tessera, dal basso verso l'alto (da comporre sul vetro).
pub fn tile_layers(tokens: &Tokens, tile: &TileInfo, selected: bool) -> Vec<Color32> {
    // Heatmap e tasto premuto: riempimento pieno, uguale su ogni sfondo e tema.
    if let Some(h) = tile.heat {
        return vec![Color32::from_rgb(h.color[0], h.color[1], h.color[2])];
    }
    if tile.pressed {
        return vec![tokens.accent];
    }
    let dark = tokens.theme == Theme::Dark;
    let faded = tile.faded();
    let base_alpha = match (dark, faded) {
        (false, false) => 90,
        (false, true) => 40,
        (true, false) => 16,
        (true, true) => 8,
    };
    let mut layers = Vec::new();
    if !dark {
        // Nel tema chiaro il vetro è quasi bianco: una velatura indaco stacca le tessere.
        layers.push(Color32::from_rgba_unmultiplied(70, 60, 150, if faded { 16 } else { 36 }));
    }
    layers.push(Color32::from_white_alpha(base_alpha));
    if matches!(tile.kind, KeyKind::Modifier | KeyKind::Magic | KeyKind::Shine | KeyKind::Macro | KeyKind::Custom) {
        layers.push(tokens.accent.gamma_multiply(0.12));
    }
    if let Some([r, g, b]) = tile.tint {
        layers.push(Color32::from_rgba_unmultiplied(r, g, b, match (dark, faded) {
            (_, true) => 28,
            (false, false) => 70,
            (true, false) => 20,
        }));
    }
    if selected {
        layers.push(tokens.accent.gamma_multiply(0.14));
    }
    // Nel tema chiaro l'evidenza tinge anche il riempimento; nello scuro un velo chiaro
    // toglierebbe contrasto al testo, e bastano contorno e alone.
    if tile.highlight && !dark {
        layers.push(tokens.highlight.gamma_multiply(0.12));
    }
    layers
}

/// Colore delle etichette di una tessera.
pub fn label_color(tokens: &Tokens, tile: &TileInfo) -> Color32 {
    if tile.heat.is_some() {
        return Color32::WHITE;
    }
    if tile.pressed {
        return tokens.on_accent;
    }
    // Anche sulle tessere tenui: il contrasto vale più della sfumatura.
    tokens.text
}

/// Bordo di una tessera a riposo: nel tema chiaro il bordo bianco sparirebbe sul pannello.
fn edge_color(tokens: &Tokens) -> Color32 {
    match tokens.theme {
        Theme::Light => Color32::from_rgba_unmultiplied(70, 60, 150, 90),
        Theme::Dark => tokens.glass_border.gamma_multiply(0.7),
    }
}

/// Disegna la tastiera a partire da `origin` (angolo in alto a sinistra).
/// `fade` (0..=1) è l'avanzamento del cambio layer. Restituisce il tasto cliccato.
#[allow(clippy::too_many_arguments)]
pub fn keyboard(
    ui: &mut egui::Ui,
    tokens: &Tokens,
    model: KeyboardModel,
    tiles: &[TileInfo],
    origin: egui::Pos2,
    unit: f32,
    selected: Option<usize>,
    fade: f32,
    hover_secs: f32,
) -> Option<usize> {
    let (_, rects) = tile_rects(model, unit);
    let radius = CornerRadius::same((unit * 0.14).clamp(4.0, 14.0) as u8);
    let main_size = (unit * 0.28).clamp(12.0, 22.0);
    let small_size = (unit * 0.2).clamp(11.0, 15.0);
    let base_id = ui.make_persistent_id("glass-keyboard");
    let slide = (1.0 - fade) * 10.0;
    let mut clicked = None;
    for (i, (r, tile)) in rects.iter().zip(tiles).enumerate() {
        let rect = Rect::from_min_size(origin + Vec2::new(r.x, r.y + slide), Vec2::new(r.w, r.h));
        let id = base_id.with(i);
        let resp = ui.interact(rect, id, Sense::click());
        if resp.clicked() {
            clicked = Some(i);
        }
        let is_selected = selected == Some(i);
        let hover = ui.ctx().animate_bool_with_time(id.with("hover"), resp.hovered(), hover_secs);
        let painter = ui.painter();
        if is_selected {
            for (grow, alpha) in [(6.0, 40u8), (3.5, 90)] {
                painter.rect_stroke(
                    rect.expand(grow),
                    CornerRadius::same(radius.nw.saturating_add(grow as u8)),
                    Stroke::new(2.0, tokens.accent.gamma_multiply(alpha as f32 / 255.0 * fade)),
                    StrokeKind::Outside,
                );
            }
        }
        if tile.highlight {
            // Evidenza: contorno pieno e alone nel colore dell'evidenza, che pulsa piano
            // (fermo con la riduzione delle animazioni), fuori dal bordo della selezione.
            let pulse = if hover_secs > 0.0 { 0.5 + 0.5 * (ui.input(|i| i.time) * 4.0).sin() as f32 } else { 1.0 };
            let out = if is_selected { 9.5 } else { 3.0 };
            painter.rect_stroke(
                rect.expand(out + 3.0),
                CornerRadius::same(radius.nw.saturating_add(out as u8 + 3)),
                Stroke::new(4.0, tokens.highlight.gamma_multiply((0.25 + 0.30 * pulse) * fade)),
                StrokeKind::Outside,
            );
            painter.rect_stroke(
                rect.expand(out),
                CornerRadius::same(radius.nw.saturating_add(out as u8)),
                Stroke::new(3.0, tokens.highlight.gamma_multiply(fade)),
                StrokeKind::Outside,
            );
            if hover_secs > 0.0 {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
        if tile.pressed {
            painter.rect_stroke(rect.expand(3.5), CornerRadius::same(radius.nw.saturating_add(3)), Stroke::new(2.0, tokens.accent.gamma_multiply(0.4 * fade)), StrokeKind::Outside);
        }
        for layer in tile_layers(tokens, tile, is_selected) {
            painter.rect_filled(rect, radius, layer.gamma_multiply(fade));
        }
        if hover > 0.0 {
            painter.rect_filled(rect, radius, Color32::from_white_alpha((hover * 34.0) as u8).gamma_multiply(fade));
        }
        let (stroke, width) = if is_selected {
            (tokens.accent, 2.5)
        } else if tile.highlight {
            (tokens.highlight, 2.5)
        } else if hover > 0.0 {
            (tokens.accent.gamma_multiply(0.35 + 0.65 * hover), 1.0 + hover)
        } else {
            (edge_color(tokens), 1.0)
        };
        painter.rect_stroke(rect, radius, Stroke::new(width, stroke.gamma_multiply(fade)), StrokeKind::Inside);
        if tile.marked {
            painter.circle_filled(rect.right_top() + Vec2::new(-7.0, 7.0), 3.5, Color32::from_rgb(249, 115, 22).gamma_multiply(fade));
        }
        let text = label_color(tokens, tile).gamma_multiply(fade);
        let clip = painter.with_clip_rect(rect.shrink(2.0));
        // Un'etichetta lunga si rimpicciolisce per stare nella tessera.
        let room = rect.width() - 8.0;
        let width = painter.layout_no_wrap(tile.main.clone(), FontId::proportional(main_size), text).size().x;
        let size = if width > room { (main_size * room / width).max(10.0) } else { main_size };
        let secondary = tile.heat.map(|h| h.count.to_string()).or_else(|| tile.secondary.clone());
        match &secondary {
            Some(s) => {
                clip.text(rect.center() - Vec2::new(0.0, small_size * 0.55), Align2::CENTER_CENTER, &tile.main, FontId::proportional(size), text);
                clip.text(rect.center() + Vec2::new(0.0, size * 0.62), Align2::CENTER_CENTER, s, FontId::proportional(small_size), text);
            }
            None => {
                if width > room {
                    if let Some((a, b)) = split_label(&tile.main) {
                        let wa = painter.layout_no_wrap(a.clone(), FontId::proportional(main_size), text).size().x;
                        let wb = painter.layout_no_wrap(b.clone(), FontId::proportional(main_size), text).size().x;
                        let two = (main_size * room / wa.max(wb)).clamp(11.0, main_size);
                        clip.text(rect.center() - Vec2::new(0.0, two * 0.58), Align2::CENTER_CENTER, a, FontId::proportional(two), text);
                        clip.text(rect.center() + Vec2::new(0.0, two * 0.58), Align2::CENTER_CENTER, b, FontId::proportional(two), text);
                        continue;
                    }
                }
                clip.text(rect.center(), Align2::CENTER_CENTER, &tile.main, FontId::proportional(size), text);
            }
        }
    }
    clicked
}

/// Divide un'etichetta lunga in due righe, dopo il `+` (o lo spazio) più vicino alla metà.
fn split_label(label: &str) -> Option<(String, String)> {
    let chars: Vec<char> = label.chars().collect();
    let mid = chars.len() as f32 / 2.0;
    let cut = chars.iter().enumerate().filter(|(i, c)| (**c == '+' || **c == ' ') && *i + 1 < chars.len()).map(|(i, _)| i + 1).min_by(|a, b| (*a as f32 - mid).abs().total_cmp(&(*b as f32 - mid).abs()))?;
    let a: String = chars[..cut].iter().collect();
    let b: String = chars[cut..].iter().collect();
    Some((a.trim_end().to_owned(), b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::composite;

    fn tile(kind: KeyKind, tint: Option<[u8; 3]>) -> TileInfo {
        TileInfo { main: "A".into(), secondary: None, kind, marked: false, tint, pressed: false, heat: None, highlight: false }
    }

    /// Tinte estreme del layer (il nero vale «spento» e non si disegna).
    const TINTS: [Option<[u8; 3]>; 9] = [
        None,
        Some([1, 1, 1]),
        Some([255, 255, 255]),
        Some([255, 0, 0]),
        Some([0, 255, 0]),
        Some([0, 0, 255]),
        Some([255, 255, 0]),
        Some([0, 255, 255]),
        Some([255, 0, 255]),
    ];
    const KINDS: [KeyKind; 8] = [
        KeyKind::Normal,
        KeyKind::Disabled,
        KeyKind::Transparent,
        KeyKind::Macro,
        KeyKind::Shine,
        KeyKind::Magic,
        KeyKind::Modifier,
        KeyKind::Custom,
    ];

    #[test]
    fn labels_are_readable_on_every_tile_and_theme() {
        for theme in [Theme::Light, Theme::Dark] {
            let t = Tokens::of(theme);
            for backdrop in t.backdrop_samples() {
                let glass = composite(t.glass_tint, backdrop);
                for kind in KINDS {
                    for tint in TINTS {
                        for (selected, highlight) in [(false, false), (true, false), (false, true), (true, true)] {
                            let mut info = tile(kind, tint);
                            info.highlight = highlight;
                            let surface = tile_layers(&t, &info, selected).into_iter().fold(glass, |under, l| composite(l, under));
                            let r = crate::style::contrast_ratio(label_color(&t, &info), surface);
                            assert!(r >= 4.5, "{theme:?} {kind:?} {tint:?} sel={selected} hl={highlight}: {r:.2} su {surface:?} vetro {glass:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn pressed_and_heat_labels_are_readable() {
        use keyboard_forge_presentation::board::{heat_scale, HeatInfo};
        for theme in [Theme::Light, Theme::Dark] {
            let t = Tokens::of(theme);
            let mut pressed = tile(KeyKind::Normal, Some([255, 255, 0]));
            pressed.pressed = true;
            for sel in [false, true] {
                let surface = tile_layers(&t, &pressed, sel).into_iter().fold(Color32::WHITE, |u, l| composite(l, u));
                assert!(crate::style::contrast_ratio(label_color(&t, &pressed), surface) >= 4.5, "{theme:?} premuto");
            }
            for step in 0..=100 {
                let mut heat = tile(KeyKind::Normal, None);
                heat.heat = Some(HeatInfo { color: heat_scale(step as f32 / 100.0), count: step });
                let surface = tile_layers(&t, &heat, false).into_iter().fold(Color32::BLACK, |u, l| composite(l, u));
                let r = crate::style::contrast_ratio(label_color(&t, &heat), surface);
                assert!(r >= 4.5, "{theme:?} heat {step}: {r:.2}");
            }
        }
    }

    #[test]
    fn light_tiles_stand_out_from_the_panel() {
        let t = Tokens::of(Theme::Light);
        let panel = composite(t.glass_tint, t.bg_top);
        let surface = tile_layers(&t, &tile(KeyKind::Normal, None), false).into_iter().fold(panel, |u, l| composite(l, u));
        assert!(crate::style::contrast_ratio(surface, panel) >= 1.12, "tessera troppo simile al pannello");
    }

    #[test]
    fn highlighted_tile_stands_out_from_a_plain_and_a_selected_one() {
        for theme in [Theme::Light, Theme::Dark] {
            let t = Tokens::of(theme);
            let base = composite(t.glass_tint, t.bg_top);
            let fold = |info: &TileInfo, sel: bool| tile_layers(&t, info, sel).into_iter().fold(base, |u, l| composite(l, u));
            let plain = tile(KeyKind::Normal, None);
            let mut lit = plain.clone();
            lit.highlight = true;
            let dist = |a: Color32, b: Color32| {
                let d = |x: u8, y: u8| (x as f64 - y as f64).powi(2);
                (d(a.r(), b.r()) + d(a.g(), b.g()) + d(a.b(), b.b())).sqrt()
            };
            if theme == Theme::Light {
                assert!(dist(fold(&lit, false), fold(&plain, false)) >= 5.0, "{theme:?}: riempimento evidenziato troppo simile");
                assert!(dist(fold(&lit, false), fold(&plain, true)) >= 4.0, "{theme:?}: evidenza uguale alla selezione");
            }
        }
    }

    #[test]
    fn selected_tile_has_an_extra_layer() {
        let t = Tokens::of(Theme::Light);
        let info = tile(KeyKind::Normal, None);
        assert!(tile_layers(&t, &info, true).len() > tile_layers(&t, &info, false).len());
    }
}
