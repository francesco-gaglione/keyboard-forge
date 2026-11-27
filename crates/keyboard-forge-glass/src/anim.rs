//! Apertura e chiusura animate dei pannelli: dissolvenza e leggero spostamento in
//! ~180 ms. Con «Riduci le animazioni» tutto è istantaneo.
use eframe::egui::{self, Color32};

use crate::style::{Theme, Tokens};

/// Durata di un'apertura o chiusura, in secondi.
pub const DURATION: f32 = 0.18;
/// Spostamento verticale di partenza, in punti.
const LIFT: f32 = 10.0;

/// Quanto è aperto un pannello, da 0 (chiuso) a 1 (aperto). Con `reduce` non c'è
/// transizione: vale 0 o 1.
pub fn amount(ctx: &egui::Context, id: egui::Id, open: bool, reduce: bool) -> f32 {
    if reduce {
        if open { 1.0 } else { 0.0 }
    } else {
        ctx.animate_bool_with_time(id, open, DURATION)
    }
}

/// Opacità del pannello per un'apertura `t`.
pub fn alpha(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

/// Spostamento verso il basso (in punti) per un'apertura `t`: 0 a pannello aperto.
pub fn lift(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    LIFT * (1.0 - egui::emath::easing::cubic_out(t))
}

/// Velo scuro dietro un foglio modale: più marcato del vetro, perché la tastiera
/// dietro non resti leggibile. Cresce con l'apertura.
pub fn scrim(tokens: &Tokens, t: f32) -> Color32 {
    let full: u8 = match tokens.theme {
        Theme::Light => 150,
        Theme::Dark => 185,
    };
    Color32::from_black_alpha((full as f32 * alpha(t)).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_is_invisible_and_open_is_in_place() {
        assert_eq!(alpha(0.0), 0.0);
        assert_eq!(alpha(1.0), 1.0);
        assert!(lift(0.0) > 5.0);
        assert_eq!(lift(1.0), 0.0);
        assert!(lift(0.5) < lift(0.2));
        assert_eq!(alpha(2.0), 1.0);
    }

    #[test]
    fn reduced_motion_jumps_straight_to_the_end() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("x");
        assert_eq!(amount(&ctx, id, true, true), 1.0);
        assert_eq!(amount(&ctx, id, false, true), 0.0);
    }

    #[test]
    fn scrim_is_stronger_than_the_old_default_and_fades() {
        for theme in [Theme::Light, Theme::Dark] {
            let t = Tokens::of(theme);
            assert!(scrim(&t, 1.0).a() > 100);
            assert_eq!(scrim(&t, 0.0).a(), 0);
        }
    }
}
