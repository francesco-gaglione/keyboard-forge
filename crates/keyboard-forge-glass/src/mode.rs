//! Scelta pura del riempimento di un pannello: con vetro spento mai sfocatura.
use eframe::egui::Color32;

use crate::style::Tokens;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GlassMode {
    /// Sfocatura GPU dello sfondo sotto un riempimento semitrasparente.
    #[default]
    Blur,
    /// Riempimento pieno, senza sfocatura e senza shader.
    Solid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaneFill {
    pub use_blur: bool,
    pub color: Color32,
}

/// Riempimento di un pannello. `tint` (se presente) sostituisce la tinta di vetro.
pub fn pane_fill(mode: GlassMode, tokens: &Tokens, tint: Option<Color32>) -> PaneFill {
    match mode {
        GlassMode::Blur => PaneFill { use_blur: true, color: tint.unwrap_or(tokens.glass_tint) },
        GlassMode::Solid => PaneFill { use_blur: false, color: tokens.solid_panel },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::Theme;

    #[test]
    fn solid_never_blurs_and_is_opaque() {
        for theme in [Theme::Light, Theme::Dark] {
            let t = Tokens::of(theme);
            for tint in [None, Some(Color32::from_rgba_unmultiplied(10, 20, 30, 40))] {
                let f = pane_fill(GlassMode::Solid, &t, tint);
                assert!(!f.use_blur);
                assert_eq!(f.color.a(), 255);
            }
        }
    }

    #[test]
    fn blur_uses_blur_and_translucent_tint() {
        let t = Tokens::of(Theme::Dark);
        let f = pane_fill(GlassMode::Blur, &t, None);
        assert!(f.use_blur);
        assert!(f.color.a() < 255);
        let custom = Color32::from_rgba_unmultiplied(1, 2, 3, 99);
        assert_eq!(pane_fill(GlassMode::Blur, &t, Some(custom)).color, custom);
    }
}
