//! Token dei temi chiaro e scuro, contrasto WCAG e applicazione a `egui::Style`.
use eframe::egui::{self, Color32, CornerRadius, Stroke, Style, Visuals};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub theme: Theme,
    /// Estremi del gradiente di sfondo (alto, basso).
    pub bg_top: Color32,
    pub bg_bottom: Color32,
    /// Tinta semitrasparente del vetro, sopra la sfocatura.
    pub glass_tint: Color32,
    /// Riempimento opaco usato con il vetro spento.
    pub solid_panel: Color32,
    pub glass_border: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    /// Evidenza dei tasti che usano la voce scelta nella Libreria: un colore
    /// diverso dall'accento (che è la selezione), visibile su pannello e sfondo.
    pub highlight: Color32,
    /// Errori e passi falliti: leggibile come testo su vetro (>= 4.5:1).
    pub danger: Color32,
    pub radius_panel: f32,
    pub radius_key: f32,
    pub radius_control: f32,
    pub shadow_blur: u8,
    pub shadow_alpha: u8,
    pub space_xs: f32,
    pub space_sm: f32,
    pub space_md: f32,
    pub space_lg: f32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Tokens {
    pub fn of(theme: Theme) -> Self {
        let common = |theme, bg_top, bg_bottom, glass_tint, solid_panel, glass_border, text, text_secondary, accent, on_accent, highlight, danger, shadow_alpha| Tokens {
            theme,
            bg_top,
            bg_bottom,
            glass_tint,
            solid_panel,
            glass_border,
            text,
            text_secondary,
            accent,
            on_accent,
            highlight,
            danger,
            radius_panel: 18.0,
            radius_key: 10.0,
            radius_control: 8.0,
            shadow_blur: 18,
            shadow_alpha,
            space_xs: 4.0,
            space_sm: 8.0,
            space_md: 14.0,
            space_lg: 24.0,
        };
        match theme {
            Theme::Light => common(
                theme,
                rgb(237, 230, 255),
                rgb(204, 237, 255),
                Color32::from_rgba_unmultiplied(255, 255, 255, 190),
                rgb(246, 245, 252),
                Color32::from_white_alpha(230),
                rgb(24, 24, 38),
                rgb(58, 58, 82),
                rgb(64, 52, 200),
                rgb(255, 255, 255),
                rgb(214, 26, 112),
                rgb(176, 20, 36),
                45,
            ),
            Theme::Dark => common(
                theme,
                rgb(18, 15, 41),
                rgb(10, 36, 56),
                Color32::from_rgba_unmultiplied(20, 18, 40, 150),
                rgb(30, 28, 50),
                Color32::from_white_alpha(70),
                rgb(244, 244, 252),
                rgb(196, 196, 214),
                rgb(140, 160, 255),
                rgb(12, 12, 30),
                rgb(255, 190, 40),
                rgb(255, 150, 158),
                110,
            ),
        }
    }

    /// Colori che lo sfondo può avere sotto un pannello (gradiente e forme del vetro).
    pub fn backdrop_samples(&self) -> [Color32; 5] {
        let blobs = match self.theme {
            Theme::Light => [rgb(255, 140, 191), rgb(89, 217, 217), rgb(255, 204, 115)],
            Theme::Dark => [rgb(191, 38, 140), rgb(13, 140, 166), rgb(204, 115, 26)],
        };
        [self.bg_top, self.bg_bottom, blobs[0], blobs[1], blobs[2]]
    }
}

/// `over` composto sopra `under` (opaco).
pub fn composite(over: Color32, under: Color32) -> Color32 {
    // `Color32` tiene i canali premoltiplicati: per mescolare servono quelli diretti.
    let [r, g, b, alpha] = over.to_srgba_unmultiplied();
    let a = alpha as f32 / 255.0;
    let mix = |o: u8, u: u8| (o as f32 * a + u as f32 * (1.0 - a)).round() as u8;
    Color32::from_rgb(mix(r, under.r()), mix(g, under.g()), mix(b, under.b()))
}

fn channel(c: u8) -> f64 {
    let s = c as f64 / 255.0;
    if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
}

/// Luminanza relativa WCAG 2.x.
pub fn luminance(c: Color32) -> f64 {
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

/// Rapporto di contrasto WCAG tra due colori opachi (da 1 a 21).
pub fn contrast_ratio(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Applica i token a stile e colori di egui.
pub fn apply_style(ctx: &egui::Context, theme: Theme) {
    let t = Tokens::of(theme);
    let mut visuals = if theme == Theme::Dark { Visuals::dark() } else { Visuals::light() };
    visuals.override_text_color = Some(t.text);
    visuals.hyperlink_color = t.accent;
    visuals.selection.bg_fill = t.accent.gamma_multiply(0.45);
    visuals.selection.stroke = Stroke::new(1.0, t.accent);
    visuals.window_fill = t.solid_panel;
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_stroke = Stroke::new(1.0, t.glass_border);
    visuals.window_corner_radius = CornerRadius::same(t.radius_panel as u8);
    visuals.menu_corner_radius = CornerRadius::same(t.radius_control as u8);
    visuals.window_shadow.blur = t.shadow_blur;
    visuals.window_shadow.color = Color32::from_black_alpha(t.shadow_alpha);
    let radius = CornerRadius::same(t.radius_control as u8);
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.corner_radius = radius;
    }
    // Campi di testo: riempimento di vetro leggibile, non il nero pieno di egui.
    visuals.extreme_bg_color = match theme {
        Theme::Light => Color32::from_rgb(250, 249, 255),
        Theme::Dark => Color32::from_rgb(40, 38, 64),
    };
    visuals.widgets.inactive.weak_bg_fill = t.glass_tint;
    visuals.widgets.inactive.bg_fill = t.glass_tint;
    // Bordo visibile a riposo: caselle spente e campi di testo si distinguono dal vetro.
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, t.text_secondary.gamma_multiply(0.7));
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, t.accent);
    visuals.widgets.active.bg_fill = t.accent;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, t.on_accent);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, t.text_secondary);
    ctx.set_visuals_of(
        if theme == Theme::Dark { egui::Theme::Dark } else { egui::Theme::Light },
        visuals,
    );
    ctx.set_theme(if theme == Theme::Dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.all_styles_mut(|s: &mut Style| {
        s.spacing.item_spacing = egui::vec2(t.space_sm, t.space_sm);
        s.spacing.button_padding = egui::vec2(t.space_md, t.space_xs + 2.0);
        s.spacing.window_margin = egui::Margin::same(t.space_md as i8);
    });
}

/// Altezza misurata al fotogramma precedente (o `estimate` la prima volta).
pub fn remembered_height(ctx: &egui::Context, id: egui::Id, estimate: f32) -> f32 {
    ctx.data(|d| d.get_temp::<f32>(id)).unwrap_or(estimate)
}

/// Memorizza l'altezza misurata; se cambia, chiede un altro fotogramma. `grow_only`: tiene il massimo.
pub fn remember_height(ctx: &egui::Context, id: egui::Id, height: f32, grow_only: bool) {
    let old = ctx.data(|d| d.get_temp::<f32>(id));
    let new = if grow_only { height.max(old.unwrap_or(0.0)) } else { height };
    if old.is_none_or(|o| (o - new).abs() > 0.5) {
        ctx.data_mut(|d| d.insert_temp(id, new));
        ctx.request_repaint();
    }
}

/// Pulsante secondario («Annulla», «Togli»…): riempimento pieno e bordo ben visibili sul vetro.
pub fn secondary_button(ui: &mut egui::Ui, tokens: &Tokens, text: &str) -> egui::Response {
    let fill = match tokens.theme {
        Theme::Light => Color32::from_rgb(232, 230, 246),
        Theme::Dark => Color32::from_rgb(52, 50, 82),
    };
    let button = egui::Button::new(egui::RichText::new(text).size(15.0).color(tokens.text))
        .fill(fill)
        .stroke(Stroke::new(1.5, tokens.text_secondary));
    ui.add(button)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_known_values() {
        assert!((contrast_ratio(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn text_contrast_on_glass_is_at_least_4_5() {
        for theme in [Theme::Light, Theme::Dark] {
            let t = Tokens::of(theme);
            let mut surfaces: Vec<Color32> =
                t.backdrop_samples().iter().map(|&b| composite(t.glass_tint, b)).collect();
            surfaces.push(t.solid_panel);
            for s in surfaces {
                for (name, fg) in [("text", t.text), ("secondary", t.text_secondary)] {
                    let r = contrast_ratio(fg, s);
                    assert!(r >= 4.5, "{theme:?} {name} su {s:?}: {r:.2}");
                }
            }
        }
    }

    #[test]
    fn accent_button_text_is_readable() {
        for theme in [Theme::Light, Theme::Dark] {
            let t = Tokens::of(theme);
            assert!(contrast_ratio(t.on_accent, t.accent) >= 4.5, "{theme:?}");
        }
    }

    #[test]
    fn secondary_button_text_is_readable_on_its_fill() {
        for (theme, fill) in [(Theme::Light, Color32::from_rgb(232, 230, 246)), (Theme::Dark, Color32::from_rgb(52, 50, 82))] {
            let t = Tokens::of(theme);
            assert!(contrast_ratio(t.text, fill) >= 4.5, "{theme:?}");
            // Il bordo si stacca dal fondo della finestra.
            assert!(contrast_ratio(t.text_secondary, t.solid_panel) >= 3.0, "{theme:?}");
        }
    }

    #[test]
    fn highlight_is_visible_and_differs_from_the_accent() {
        for theme in [Theme::Light, Theme::Dark] {
            let t = Tokens::of(theme);
            for b in t.backdrop_samples() {
                let surface = composite(t.glass_tint, b);
                let r = contrast_ratio(t.highlight, surface);
                assert!(r >= 3.0, "{theme:?}: evidenza su {surface:?} solo {r:.2}");
            }
            let d = |a: u8, b: u8| (a as f64 - b as f64).powi(2);
            let dist = (d(t.highlight.r(), t.accent.r()) + d(t.highlight.g(), t.accent.g()) + d(t.highlight.b(), t.accent.b())).sqrt();
            assert!(dist >= 150.0, "{theme:?}: evidenza troppo simile all'accento ({dist:.0})");
        }
    }

    #[test]
    fn danger_text_is_readable_on_glass() {
        for theme in [Theme::Light, Theme::Dark] {
            let t = Tokens::of(theme);
            let mut surfaces: Vec<Color32> = t.backdrop_samples().iter().map(|&b| composite(t.glass_tint, b)).collect();
            surfaces.push(t.solid_panel);
            for s in surfaces {
                let r = contrast_ratio(t.danger, s);
                assert!(r >= 4.5, "{theme:?} danger su {s:?}: {r:.2}");
            }
        }
    }

    /// Superfici su cui sta il testo: vetro (tinta sopra ogni colore dello sfondo) e
    /// vetro spento (riempimento pieno), nei due temi, come le sceglie `pane_fill`.
    fn text_surfaces(t: &Tokens) -> Vec<(&'static str, Color32)> {
        use crate::mode::{pane_fill, GlassMode};
        let mut v: Vec<(&'static str, Color32)> = t.backdrop_samples().iter().map(|&b| ("vetro", composite(pane_fill(GlassMode::Blur, t, None).color, b))).collect();
        v.push(("vetro spento", pane_fill(GlassMode::Solid, t, None).color));
        v
    }

    #[test]
    fn every_text_color_reaches_4_5_on_real_surfaces_with_and_without_glass() {
        for theme in [Theme::Light, Theme::Dark] {
            let t = Tokens::of(theme);
            for (mode, surface) in text_surfaces(&t) {
                for (name, fg) in [("text", t.text), ("text_secondary", t.text_secondary), ("danger", t.danger)] {
                    let r = contrast_ratio(fg, surface);
                    assert!(r >= 4.5, "{theme:?} {mode}: {name} su {surface:?} solo {r:.2}");
                }
            }
            // Testo sull'accento (pulsanti pieni) e sui campi di testo scuriti.
            assert!(contrast_ratio(t.on_accent, t.accent) >= 4.5, "{theme:?} on_accent");
            let field = if theme == Theme::Dark { Color32::from_rgb(64, 62, 96) } else { t.solid_panel };
            assert!(contrast_ratio(t.text, field) >= 4.5, "{theme:?} testo nei campi");
            // Voce scelta nella palette: accento al 28% sulla superficie.
            for (mode, surface) in text_surfaces(&t) {
                let row = composite(t.accent.gamma_multiply(0.28), surface);
                assert!(contrast_ratio(t.text, row) >= 4.5, "{theme:?} {mode}: testo su riga scelta {row:?}");
            }
            // Evidenza (colore proprio) visibile su vetro e su vetro spento.
            for (mode, surface) in text_surfaces(&t) {
                assert!(contrast_ratio(t.highlight, surface) >= 3.0, "{theme:?} {mode}: evidenza");
            }
        }
    }

    #[test]
    fn solid_panel_is_opaque() {
        for theme in [Theme::Light, Theme::Dark] {
            assert_eq!(Tokens::of(theme).solid_panel.a(), 255);
        }
    }
}
