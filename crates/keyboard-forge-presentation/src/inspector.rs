//! Ispettore flottante di un tasto: posizione del pannello e testi delle azioni.
//! Logica pura, senza egui.

use keyboard_forge_domain::keycodes;
use keyboard_forge_domain::{KeyAction, Modifier};

use crate::i18n::{text, Lang, Text};

/// Rettangolo in punti: angolo in alto a sinistra e dimensioni.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl R {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn intersects(&self, o: &R) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
    fn inside(&self, bounds: &R) -> bool {
        self.x >= bounds.x && self.y >= bounds.y && self.right() <= bounds.right() && self.bottom() <= bounds.bottom()
    }
}

/// Cosa serve a `inspector_rect` per scegliere dove mettere il pannello.
pub struct Placement<'a> {
    /// Tasto selezionato.
    pub key: R,
    /// Tutte le tessere del layer (compreso il tasto selezionato).
    pub tiles: &'a [R],
    /// Riquadro di vetro della tastiera.
    pub board: R,
    /// Zone da non coprire (binario dei layer, interruttore in alto).
    pub avoid: &'a [R],
    /// Area utile della finestra.
    pub bounds: R,
    /// Distanza minima dai bordi e dal tasto.
    pub gap: f32,
}

/// Spazio libero più largo tra le tessere, in orizzontale: `(da, a)`.
/// Con due metà separate è il varco in mezzo.
pub fn middle_gap(tiles: &[R]) -> Option<(f32, f32)> {
    let mut spans: Vec<(f32, f32)> = tiles.iter().map(|t| (t.x, t.right())).collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best: Option<(f32, f32)> = None;
    let mut reach = *spans.first().map(|(_, r)| r)?;
    for (from, to) in spans.into_iter().skip(1) {
        if from > reach && best.is_none_or(|(a, b)| from - reach > b - a) {
            best = Some((reach, from));
        }
        reach = reach.max(to);
    }
    best
}

fn covered(r: &R, tiles: &[R]) -> usize {
    tiles.iter().filter(|t| r.intersects(t)).count()
}

/// Posizione del pannello `(w, h)` per il tasto `p.key`. Ordine di preferenza:
/// 1. nel varco tra le due metà della tastiera, se ci sta;
/// 2. fuori dal riquadro della tastiera (lato del tasto, poi l'altro, sotto, sopra),
///    dentro la finestra e senza coprire le zone da evitare;
/// 3. sovrapposto alla tastiera, nel punto che copre meno tessere (mai il tasto).
///
/// Con finestra più piccola del pannello, questo è comunque tenuto dentro.
pub fn inspector_rect(p: &Placement, size: (f32, f32)) -> R {
    let b = p.bounds;
    let (w, h) = (size.0.min(b.w), size.1.min(b.h));
    let clamp_x = |x: f32| x.clamp(b.x, (b.right() - w).max(b.x));
    let clamp_y = |y: f32| y.clamp(b.y, (b.bottom() - h).max(b.y));
    let key_cx = p.key.x + p.key.w / 2.0;
    let key_cy = p.key.y + p.key.h / 2.0;
    let free = |r: &R, tiles: bool| {
        r.inside(&b) && !r.intersects(&p.key) && !p.avoid.iter().any(|a| r.intersects(a)) && (!tiles || covered(r, p.tiles) == 0)
    };

    // 1. Varco in mezzo.
    if let Some((g0, g1)) = middle_gap(p.tiles) {
        if g1 - g0 >= w + 2.0 * p.gap {
            let r = R::new(clamp_x((g0 + g1 - w) / 2.0), clamp_y(key_cy - h / 2.0), w, h);
            if free(&r, true) {
                return r;
            }
        }
    }

    // 2. Fuori dal riquadro della tastiera.
    let left_half = key_cx < p.board.x + p.board.w / 2.0;
    let y = clamp_y(key_cy - h / 2.0);
    let x = clamp_x(key_cx - w / 2.0);
    let left = R::new(p.board.x - p.gap - w, y, w, h);
    let right = R::new(p.board.right() + p.gap, y, w, h);
    let below = R::new(x, p.board.bottom() + p.gap, w, h);
    let above = R::new(x, p.board.y - p.gap - h, w, h);
    let order = if left_half { [left, right, below, above] } else { [right, left, below, above] };
    if let Some(r) = order.into_iter().find(|r| free(r, false) && !r.intersects(&p.board)) {
        return r;
    }

    // 3. Sovrapposto: prima niente zone da evitare, poi meno tessere coperte, poi più vicino al tasto.
    let mut best: Option<((usize, usize, f32), R)> = None;
    let steps = |from: f32, to: f32| {
        let n = (((to - from) / 12.0).ceil() as usize).max(1);
        (0..=n).map(move |i| from + (to - from) * i as f32 / n as f32)
    };
    for ry in steps(b.y, (b.bottom() - h).max(b.y)) {
        for rx in steps(b.x, (b.right() - w).max(b.x)) {
            let r = R::new(rx, ry, w, h);
            if r.intersects(&p.key) {
                continue;
            }
            let avoided = p.avoid.iter().filter(|a| r.intersects(a)).count();
            let d = (r.x + w / 2.0 - key_cx).powi(2) + (r.y + h / 2.0 - key_cy).powi(2);
            let score = (avoided, covered(&r, p.tiles), d);
            let better = best.as_ref().is_none_or(|(s, _)| {
                (score.0, score.1).cmp(&(s.0, s.1)).then(score.2.total_cmp(&s.2)).is_lt()
            });
            if better {
                best = Some((score, r));
            }
        }
    }
    best.map_or_else(|| R::new(clamp_x(key_cx - w / 2.0), clamp_y(key_cy - h / 2.0), w, h), |(_, r)| r)
}

/// Collegamento visivo tra pannello e tasto: da un punto del pannello a uno del tasto,
/// solo se sono lontani più di `min_dist` (altrimenti il legame è già evidente).
pub fn link_points(panel: R, key: R, min_dist: f32) -> Option<((f32, f32), (f32, f32))> {
    let near = |r: &R, x: f32, y: f32| (x.clamp(r.x, r.right()), y.clamp(r.y, r.bottom()));
    let (kx, ky) = (key.x + key.w / 2.0, key.y + key.h / 2.0);
    let from = near(&panel, kx, ky);
    let to = near(&key, from.0, from.1);
    let d = ((from.0 - to.0).powi(2) + (from.1 - to.1).powi(2)).sqrt();
    (d >= min_dist && !panel.intersects(&key)).then_some((from, to))
}

/// Colori della tavolozza: quelli della revisione; se manca (layout locale),
/// i colori dei layer e una serie di base. Solo `#rrggbb` validi, senza doppioni.
pub fn palette_colors(revision: &[String], layer_colors: &[String]) -> Vec<String> {
    const BASE: [&str; 12] = [
        "#ff3b30", "#ff9500", "#ffcc00", "#34c759", "#00c7be", "#32ade6",
        "#0075ff", "#5856d6", "#af52de", "#ff2d55", "#ffffff", "#8e8e93",
    ];
    let mut out: Vec<String> = Vec::new();
    let sources: Vec<&str> = if revision.is_empty() {
        layer_colors.iter().map(String::as_str).chain(BASE).collect()
    } else {
        revision.iter().map(String::as_str).collect()
    };
    for c in sources {
        if let Some(n) = keyboard_forge_domain::editing::normalize_color(c) {
            if n != "#000000" && !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

fn modifier_name(m: Modifier, lang: Lang) -> &'static str {
    match m {
        Modifier::LeftCtrl => "Ctrl",
        Modifier::RightCtrl => text(Text::ModRightCtrl, lang),
        Modifier::LeftShift => "Shift",
        Modifier::RightShift => text(Text::ModRightShift, lang),
        Modifier::LeftAlt => "Alt",
        Modifier::RightAlt => "AltGr",
        Modifier::LeftGui => "Gui",
        Modifier::RightGui => text(Text::ModRightGui, lang),
    }
}

/// Testo di un'azione per l'ispettore («Ctrl + Shift + A», «MO layer 1», «Macro»).
pub fn action_text(a: &KeyAction, lang: Lang) -> String {
    if let Some(d) = a.description.as_deref().filter(|d| !d.is_empty()) {
        return d.to_owned();
    }
    if a.macro_.is_some() {
        return "Macro".to_owned();
    }
    if let Some(layer) = a.layer {
        return format!("{} layer {layer}", a.code);
    }
    let label = keycodes::label(&a.code);
    let key = if label.is_empty() { a.code.clone() } else { label };
    let mods: Vec<&str> = a.modifiers.iter().map(|m| modifier_name(*m, lang)).collect();
    if mods.is_empty() { key } else { format!("{} + {key}", mods.join(" + ")) }
}

/// Testo di uno slot: l'azione, o «Nessuna».
pub fn slot_text(a: Option<&KeyAction>, lang: Lang) -> String {
    a.map_or_else(|| text(Text::SlotNone, lang).to_owned(), |a| action_text(a, lang))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: R = R { x: 0.0, y: 0.0, w: 1280.0, h: 800.0 };
    const SIZE: (f32, f32) = (330.0, 300.0);

    /// Due metà da 3x3 tasti da 60, varco `gap` in mezzo, riquadro attorno.
    fn board(x0: f32, y0: f32, gap: f32) -> (Vec<R>, R) {
        let mut tiles = Vec::new();
        for half in 0..2 {
            let hx = x0 + half as f32 * (3.0 * 64.0 + gap);
            for r in 0..3 {
                for c in 0..3 {
                    tiles.push(R::new(hx + c as f32 * 64.0, y0 + r as f32 * 64.0, 60.0, 60.0));
                }
            }
        }
        let w = 6.0 * 64.0 + gap;
        (tiles, R::new(x0 - 16.0, y0 - 16.0, w + 32.0, 3.0 * 64.0 + 32.0))
    }

    fn place(tiles: &[R], board: R, key: usize, avoid: &[R], bounds: R) -> R {
        inspector_rect(&Placement { key: tiles[key], tiles, board, avoid, bounds, gap: 12.0 }, SIZE)
    }

    #[test]
    fn middle_gap_finds_the_widest_hole() {
        let (tiles, _) = board(300.0, 300.0, 400.0);
        assert_eq!(middle_gap(&tiles), Some((488.0, 892.0)));
        assert_eq!(middle_gap(&[]), None);
    }

    #[test]
    fn uses_the_hole_between_halves_when_it_fits() {
        let (tiles, board) = board(300.0, 300.0, 400.0);
        let r = place(&tiles, board, 0, &[], WIN);
        assert_eq!(covered(&r, &tiles), 0);
        let (g0, g1) = middle_gap(&tiles).unwrap();
        assert!(r.x >= g0 && r.right() <= g1, "{r:?}");
    }

    #[test]
    fn goes_outside_the_board_on_the_key_side_when_hole_is_narrow() {
        let (tiles, board) = board(470.0, 300.0, 40.0);
        let left_key = place(&tiles, board, 0, &[], WIN);
        assert!(left_key.right() <= board.x && covered(&left_key, &tiles) == 0, "{left_key:?}");
        let right_key = place(&tiles, board, 12, &[], WIN);
        assert!(right_key.x >= board.right(), "{right_key:?}");
    }

    #[test]
    fn respects_avoid_zones() {
        let (tiles, board) = board(500.0, 300.0, 40.0);
        let rail = R::new(0.0, 0.0, 120.0, 800.0);
        let r = place(&tiles, board, 0, &[rail], WIN);
        assert!(!r.intersects(&rail) && !r.intersects(&board), "{r:?}");
    }

    #[test]
    fn goes_below_or_above_when_sides_are_full() {
        let bounds = R::new(0.0, 0.0, 600.0, 900.0);
        let (tiles, board) = board(30.0, 300.0, 40.0);
        let r = place(&tiles, board, 4, &[], bounds);
        assert!(r.inside(&bounds) && !r.intersects(&board), "{r:?}");
    }

    #[test]
    fn small_window_overlaps_least_tiles_and_never_the_key() {
        let bounds = R::new(0.0, 0.0, 560.0, 700.0);
        let (tiles, board) = board(30.0, 100.0, 40.0);
        for key in 0..tiles.len() {
            let r = place(&tiles, board, key, &[], bounds);
            assert!(r.inside(&bounds), "{r:?}");
            assert!(!r.intersects(&tiles[key]), "copre il tasto {key}: {r:?}");
            assert!(covered(&r, &tiles) <= 9, "copre troppe tessere: {}", covered(&r, &tiles));
        }
    }

    #[test]
    fn screenshot_window_size_keeps_panel_inside_and_off_the_key() {
        let (tiles, board) = board(420.0, 250.0, 120.0);
        let rail = R::new(24.0, 16.0, 220.0, 760.0);
        let switch = R::new(500.0, 8.0, 280.0, 44.0);
        for key in 0..tiles.len() {
            let r = place(&tiles, board, key, &[rail, switch], WIN);
            assert!(r.inside(&WIN) && !r.intersects(&tiles[key]), "{r:?}");
            assert!(!r.intersects(&rail) && !r.intersects(&switch), "{r:?}");
        }
    }

    #[test]
    fn real_screenshot_values_never_cover_the_rail() {
        // Valori presi da una schermata vera: tastiera quasi a tutta larghezza, nessun posto libero.
        let key = R::new(396.5, 365.9, 59.8, 59.8);
        let board = R::new(244.0, 203.8, 1012.0, 476.5);
        let tiles = [R::new(268.0, 220.0, 59.8, 59.8), key, R::new(1167.7, 400.0, 59.8, 59.8), R::new(732.6, 300.0, 30.0, 59.8)];
        let avoid = [R::new(24.0, 14.0, 196.0, 762.0), R::new(590.0, 14.0, 320.0, 38.0)];
        let bounds = R::new(8.0, 8.0, 1264.0, 784.0);
        let r = inspector_rect(&Placement { key, tiles: &tiles, board, avoid: &avoid, bounds, gap: 8.0 }, (330.0, 326.0));
        assert!(!r.intersects(&avoid[0]) && !r.intersects(&avoid[1]), "{r:?}");
        assert!(!r.intersects(&key));
    }

    #[test]
    fn tiny_window_still_keeps_panel_inside() {
        let bounds = R::new(0.0, 0.0, 200.0, 300.0);
        let (tiles, board) = board(10.0, 10.0, 10.0);
        let r = place(&tiles, board, 4, &[], bounds);
        assert!(r.inside(&bounds));
    }

    #[test]
    fn link_only_when_far() {
        let key = R::new(0.0, 0.0, 60.0, 60.0);
        assert!(link_points(R::new(70.0, 0.0, 300.0, 300.0), key, 24.0).is_none());
        let ((fx, _), (tx, _)) = link_points(R::new(200.0, 0.0, 300.0, 300.0), key, 24.0).unwrap();
        assert_eq!((fx, tx), (200.0, 60.0));
    }

    #[test]
    fn palette_falls_back_when_revision_has_none() {
        let p = palette_colors(&[], &["#0075FF".to_owned(), "#000000".to_owned()]);
        assert_eq!(p[0], "#0075ff");
        assert!(p.len() >= 12 && !p.contains(&"#000000".to_owned()));
        let mut d = p.clone();
        d.dedup();
        assert_eq!(d, p);
        assert_eq!(palette_colors(&["#ff0000".to_owned(), "bah".to_owned()], &[]), vec!["#ff0000".to_owned()]);
    }

    #[test]
    fn action_texts() {
        let a = KeyAction { code: "KC_A".into(), modifiers: vec![Modifier::LeftCtrl, Modifier::LeftShift], ..Default::default() };
        assert_eq!(action_text(&a, Lang::It), "Ctrl + Shift + A");
        let l = KeyAction { code: "MO".into(), layer: Some(2), ..Default::default() };
        assert_eq!(action_text(&l, Lang::It), "MO layer 2");
        assert_eq!(slot_text(None, Lang::It), "Nessuna");
        assert_eq!(slot_text(None, Lang::En), "None");
        let r = KeyAction { code: "KC_A".into(), modifiers: vec![Modifier::RightCtrl], ..Default::default() };
        assert_eq!(action_text(&r, Lang::It), "Ctrl dx + A");
        assert_eq!(action_text(&r, Lang::En), "Right Ctrl + A");
    }
}
