//! Tastiera senza egui: geometria in pixel, dati delle tessere, scelta del layer,
//! tempi dell'animazione di cambio layer.
use keyboard_forge_domain::geometry::{bounds, key_positions, top};
use keyboard_forge_domain::heatmap::heat_color;
use keyboard_forge_domain::{Heatmap, KeyKind, KeyboardModel, Layer};

/// Rettangolo di una tessera in pixel, relativo all'angolo in alto a sinistra della tastiera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Unità di tasto (pixel) perché la tastiera stia in `max_w` x `max_h`.
pub fn fit_unit(model: KeyboardModel, max_w: f32, max_h: f32) -> f32 {
    let rects = key_positions(model);
    if rects.is_empty() {
        return 40.0;
    }
    let (w, h) = bounds(&rects);
    (max_w / w).min(max_h / h).clamp(12.0, 110.0)
}

/// Dimensione totale della tastiera e rettangoli delle tessere (con un piccolo spazio tra loro).
pub fn tile_rects(model: KeyboardModel, unit: f32) -> ((f32, f32), Vec<TileRect>) {
    let rects = key_positions(model);
    let (w, h) = bounds(&rects);
    let y0 = top(&rects);
    let gap = (unit * 0.07).max(1.0);
    let tiles = rects
        .iter()
        .map(|r| TileRect { x: r.x * unit, y: (r.y - y0) * unit, w: r.w * unit - gap, h: r.h * unit - gap })
        .collect();
    ((w * unit, h * unit), tiles)
}

/// Miniatura della tastiera (per le schede dei layer): rettangoli che stanno in
/// `max_w` x `max_h`, relativi all'angolo in alto a sinistra; dà anche la dimensione totale.
pub fn mini_rects(model: KeyboardModel, max_w: f32, max_h: f32) -> ((f32, f32), Vec<TileRect>) {
    let rects = key_positions(model);
    if rects.is_empty() {
        return ((0.0, 0.0), Vec::new());
    }
    let (w, h) = bounds(&rects);
    let unit = (max_w / w).min(max_h / h).max(0.5);
    let y0 = top(&rects);
    let gap = unit * 0.14;
    let tiles = rects
        .iter()
        .map(|r| TileRect { x: r.x * unit, y: (r.y - y0) * unit, w: r.w * unit - gap, h: r.h * unit - gap })
        .collect();
    ((w * unit, h * unit), tiles)
}

/// Che cosa disegnare su una tessera.
#[derive(Debug, Clone, PartialEq)]
pub struct TileInfo {
    pub main: String,
    pub secondary: Option<String>,
    pub kind: KeyKind,
    /// Modificato rispetto alla tastiera: pallino.
    pub marked: bool,
    /// Colore LED del tasto, altrimenti del layer; `None` se spento o assente.
    pub tint: Option<[u8; 3]>,
    /// Premuto in questo momento (Live).
    pub pressed: bool,
    /// Heatmap: colore della scala e numero di pressioni.
    pub heat: Option<HeatInfo>,
    /// Evidenziato dalla libreria: il tasto usa la macro o la tap dance in esame.
    pub highlight: bool,
}

/// Dati di una tessera in Heatmap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeatInfo {
    pub color: [u8; 3],
    pub count: u32,
}

impl TileInfo {
    /// Tasto senza azione o trasparente: si disegna più tenue.
    pub fn faded(&self) -> bool {
        matches!(self.kind, KeyKind::Disabled | KeyKind::Transparent)
    }
}

/// `#rrggbb` -> componenti.
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let h = text.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// Colore LED effettivo del tasto: il suo, altrimenti quello del layer; il nero vale spento.
pub fn tint_of(layer: Option<&Layer>, index: usize) -> Option<[u8; 3]> {
    let layer = layer?;
    let own = layer.keys.get(index).and_then(|k| k.glow_color.as_deref());
    parse_hex(own.or(layer.color.as_deref())?).filter(|c| *c != [0, 0, 0])
}

/// Segna come evidenziate le tessere di `indices`.
pub fn with_highlight(mut tiles: Vec<TileInfo>, indices: &[usize]) -> Vec<TileInfo> {
    for &i in indices {
        if let Some(t) = tiles.get_mut(i) {
            t.highlight = true;
        }
    }
    tiles
}

/// Tessere di un layer; `edited` sono gli indici modificati in questo layer.
pub fn tiles(layer: Option<&Layer>, count: usize, edited: &[usize]) -> Vec<TileInfo> {
    (0..count)
        .map(|i| {
            let (main, secondary, kind) = match layer.and_then(|l| l.keys.get(i)) {
                Some(k) => {
                    let labels = k.labels();
                    (labels.main, labels.secondary, k.kind())
                }
                None => (String::new(), None, KeyKind::Disabled),
            };
            TileInfo { main, secondary, kind, marked: edited.contains(&i), tint: tint_of(layer, i), pressed: false, heat: None, highlight: false }
        })
        .collect()
}

/// Segna come premuti i tasti indicati (Live).
pub fn with_pressed(mut tiles: Vec<TileInfo>, pressed: &[bool], extra: &[usize]) -> Vec<TileInfo> {
    for (i, t) in tiles.iter_mut().enumerate() {
        t.pressed = pressed.get(i).copied().unwrap_or(false) || extra.contains(&i);
    }
    tiles
}

/// Aggiunge a ogni tessera il colore e il conteggio della heatmap per `layer`.
pub fn with_heat(mut tiles: Vec<TileInfo>, heatmap: &Heatmap, layer: usize) -> Vec<TileInfo> {
    let max = heatmap.scale_max();
    for (i, t) in tiles.iter_mut().enumerate() {
        let count = heatmap.count(layer, i);
        let (r, g, b) = heat_color(count, max);
        t.heat = Some(HeatInfo { color: [r, g, b], count });
    }
    tiles
}

/// Colore della scala a `t` (0..=1), per la legenda.
pub fn heat_scale(t: f32) -> [u8; 3] {
    let (r, g, b) = heat_color((t.clamp(0.0, 1.0) * 1000.0).round() as u32, 1000);
    [r, g, b]
}

/// Heatmap d'esempio, deterministica, per gli screenshot dimostrativi.
pub fn demo_heatmap(layers: usize, keys: usize) -> Heatmap {
    let mut h = Heatmap::new("demo", layers, keys);
    h.enabled = true;
    for (l, layer) in h.keys.iter_mut().enumerate() {
        for (i, c) in layer.iter_mut().enumerate() {
            // Mescola gli indici: qualche tasto molto usato, molti poco.
            let x = (i * 37 + l * 11 + 5) % 23;
            *c = if x < 3 { 220 - x as u32 * 40 } else { (x as u32 * 7) % 60 };
        }
    }
    h
}

/// Layer scelto con un tasto numerico (1 = primo layer).
pub fn layer_from_digit(digit: u8, count: usize) -> Option<usize> {
    let i = usize::from(digit).checked_sub(1)?;
    (i < count).then_some(i)
}

/// Layer vicino, senza uscire dai limiti.
pub fn step_layer(current: usize, delta: isize, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    current.saturating_add_signed(delta).min(count - 1)
}

/// Durata del cambio layer.
pub const LAYER_FADE_SECS: f32 = 0.22;

/// Avanzamento 0..=1 (con uscita dolce) del cambio layer; con animazioni ridotte è subito 1.
pub fn layer_fade(elapsed_secs: f32, reduced_motion: bool) -> f32 {
    if reduced_motion || elapsed_secs >= LAYER_FADE_SECS {
        return 1.0;
    }
    let t = (elapsed_secs / LAYER_FADE_SECS).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyboard_forge_domain::Key;

    #[test]
    fn mini_board_fits_its_box() {
        let ((w, h), rects) = mini_rects(KeyboardModel::Voyager, 150.0, 60.0);
        assert!(w <= 150.001 && h <= 60.001 && w > 0.0 && h > 0.0);
        assert_eq!(rects.len(), KeyboardModel::Voyager.key_count().unwrap());
        assert!(rects.iter().all(|r| r.w > 0.0 && r.h > 0.0 && r.x >= 0.0 && r.y >= 0.0));
    }

    #[test]
    fn hex_parses_and_black_is_off() {
        assert_eq!(parse_hex("#60A53F"), Some([0x60, 0xA5, 0x3F]));
        assert_eq!(parse_hex("12345"), None);
        let mut layer = Layer { title: String::new(), position: 0, color: Some("#102030".into()), keys: vec![Key::default(), Key::default()] };
        layer.keys[1].glow_color = Some("#000000".into());
        assert_eq!(tint_of(Some(&layer), 0), Some([0x10, 0x20, 0x30]));
        assert_eq!(tint_of(Some(&layer), 1), None);
        assert_eq!(tint_of(None, 0), None);
    }

    #[test]
    fn missing_layer_gives_disabled_tiles() {
        let t = tiles(None, 3, &[1]);
        assert_eq!(t.len(), 3);
        assert!(t.iter().all(TileInfo::faded));
        assert!(t[1].marked && !t[0].marked);
    }

    #[test]
    fn pressed_and_heat_are_applied() {
        let t = with_pressed(tiles(None, 3, &[]), &[false, true], &[2]);
        assert!(!t[0].pressed && t[1].pressed && t[2].pressed);
        let mut h = Heatmap::new("r", 1, 3);
        h.enabled = true;
        h.keys[0][1] = 150;
        let t = with_heat(tiles(None, 3, &[]), &h, 0);
        assert_eq!(t[1].heat.unwrap().count, 150);
        assert_eq!(t[0].heat.unwrap().color, [44, 101, 232]);
        assert_eq!(t[1].heat.unwrap().color, heat_scale(1.0));
        assert_eq!(heat_scale(0.0), [44, 101, 232]);
    }

    #[test]
    fn highlight_marks_only_listed_tiles_and_ignores_out_of_range() {
        let t = tiles(None, 4, &[]);
        let h = with_highlight(t, &[1, 9]);
        assert_eq!(h.iter().map(|t| t.highlight).collect::<Vec<_>>(), [false, true, false, false]);
    }

    #[test]
    fn demo_heatmap_has_hot_and_cold_keys() {
        let h = demo_heatmap(2, 52);
        assert!(h.enabled && h.scale_max() >= 100);
        assert!(h.keys[0].iter().any(|&c| c >= 100) && h.keys[0].iter().any(|&c| c < 20));
    }

    #[test]
    fn tiles_fit_in_board() {
        let unit = fit_unit(KeyboardModel::Voyager, 900.0, 400.0);
        let ((w, h), rects) = tile_rects(KeyboardModel::Voyager, unit);
        assert!(w <= 900.5 && h <= 400.5);
        assert_eq!(rects.len(), KeyboardModel::Voyager.key_count().unwrap());
        assert!(rects.iter().all(|r| r.x >= 0.0 && r.y >= -0.001 && r.x + r.w <= w + 0.01 && r.y + r.h <= h + 0.01));
    }

    #[test]
    fn layer_keys_and_steps_stay_in_range() {
        assert_eq!(layer_from_digit(1, 3), Some(0));
        assert_eq!(layer_from_digit(3, 3), Some(2));
        assert_eq!(layer_from_digit(4, 3), None);
        assert_eq!(layer_from_digit(0, 3), None);
        assert_eq!(step_layer(0, -1, 3), 0);
        assert_eq!(step_layer(2, 1, 3), 2);
        assert_eq!(step_layer(1, 1, 3), 2);
        assert_eq!(step_layer(0, 1, 0), 0);
    }

    #[test]
    fn fade_runs_then_stops_and_respects_reduced_motion() {
        assert_eq!(layer_fade(0.0, false), 0.0);
        assert!(layer_fade(0.1, false) > 0.0 && layer_fade(0.1, false) < 1.0);
        assert_eq!(layer_fade(1.0, false), 1.0);
        assert_eq!(layer_fade(0.0, true), 1.0);
    }
}
