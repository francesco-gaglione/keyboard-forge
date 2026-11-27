//! Figura della tastiera per la sovrimpressione: stesse etichette e stessi colori della modalità
//! Live (`board::tiles`), senza egui e senza pixel. I rettangoli sono in uno spazio normalizzato:
//! larghezza totale = 1, altezza totale = `aspect`; chi disegna scala e aggiunge lo spazio tra i tasti.

use keyboard_forge_application::ports::LiveView;
use keyboard_forge_domain::geometry::{bounds, key_positions, top};
use keyboard_forge_domain::KeyKind;

use crate::board;
use crate::layer_logic::rgb_or_swatch;

/// Una tessera: rettangolo normalizzato, etichette e stato.
#[derive(Debug, Clone, PartialEq)]
pub struct PictureKey {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub main: String,
    /// Etichetta della pressione lunga (o altra azione secondaria), come in Live.
    pub hold: Option<String>,
    pub kind: KeyKind,
    /// Colore LED del tasto, altrimenti del layer; `None` se spento.
    pub tint: Option<[u8; 3]>,
    /// Senza azione o trasparente: si disegna più tenue.
    pub faded: bool,
    pub pressed: bool,
}

/// Tutta la tastiera del layer attivo.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyboardPicture {
    /// Nome del layer («Layer N» se il titolo è vuoto).
    pub title: String,
    pub layer_color: [u8; 3],
    /// Altezza / larghezza.
    pub aspect: f32,
    pub keys: Vec<PictureKey>,
}

/// Costruisce la figura. `None` se il layout manca o il modello non ha tasti.
pub fn build(view: &LiveView) -> Option<KeyboardPicture> {
    let layout = view.layout.as_deref()?;
    let rects = key_positions(view.model);
    if rects.is_empty() {
        return None;
    }
    let layer = layout.layer(view.layer);
    let tiles = board::tiles(layer, rects.len(), &[]);
    let pressed: Vec<bool> = (0..rects.len()).map(|i| view.pressed.contains(&i)).collect();
    let tiles = board::with_pressed(tiles, &pressed, &[]);
    let (w, h) = bounds(&rects);
    let y0 = top(&rects);
    let keys = rects
        .iter()
        .zip(tiles)
        .map(|(r, t)| PictureKey {
            x: r.x / w,
            y: (r.y - y0) / w,
            w: r.w / w,
            h: r.h / w,
            faded: t.faded(),
            main: t.main,
            hold: t.secondary,
            kind: t.kind,
            tint: t.tint,
            pressed: t.pressed,
        })
        .collect();
    let layer_color = rgb_or_swatch(layer.and_then(|l| l.color.as_deref()).and_then(board::parse_hex), view.layer);
    Some(KeyboardPicture { title: layout.layer_title(view.layer), layer_color, aspect: h / w, keys })
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyboard_forge_domain::{Key, KeyAction, KeyboardModel, Layer, Layout, Revision};
    use std::sync::Arc;

    fn act(code: &str) -> Option<KeyAction> {
        Some(KeyAction { code: code.into(), ..Default::default() })
    }

    fn layout() -> Layout {
        let mut keys = vec![Key { tap: act("KC_A"), ..Default::default() }; 52];
        keys[1] = Key { tap: act("KC_TRANSPARENT"), ..Default::default() };
        keys[2] = Key { tap: act("KC_B"), hold: act("KC_LSFT"), ..Default::default() };
        keys[3] = Key::default();
        let layer = |i: usize, title: &str, color: Option<&str>| Layer { title: title.into(), position: i, color: color.map(Into::into), keys: keys.clone() };
        Layout {
            hash_id: "h".into(),
            title: "T".into(),
            geometry: KeyboardModel::Voyager,
            private: false,
            revision: Revision {
                hash_id: "r".into(),
                title: String::new(),
                model: "voyager".into(),
                created_at: String::new(),
                layers: vec![layer(0, "Base", None), layer(1, "", Some("#ff0000"))],
                qmk_version: String::new(),
                config: Default::default(),
                combos: Vec::new(),
                swatch: Vec::new(),
            },
        }
    }

    fn view(pressed: Vec<usize>, layer: usize) -> LiveView {
        LiveView { model: KeyboardModel::Voyager, layer, pressed, layout: Some(Arc::new(layout())) }
    }

    #[test]
    fn one_tile_per_voyager_key_inside_the_unit_space() {
        let p = build(&view(vec![], 0)).unwrap();
        assert_eq!(p.keys.len(), 52);
        assert!(p.aspect > 0.0);
        for k in &p.keys {
            assert!(k.x >= 0.0 && k.x + k.w <= 1.0 + 1e-4, "x fuori: {k:?}");
            assert!(k.y >= 0.0 && k.y + k.h <= p.aspect + 1e-4, "y fuori: {k:?}");
        }
    }

    #[test]
    fn pressed_flags_follow_the_view() {
        let p = build(&view(vec![0, 5], 0)).unwrap();
        let on: Vec<usize> = p.keys.iter().enumerate().filter(|(_, k)| k.pressed).map(|(i, _)| i).collect();
        assert_eq!(on, vec![0, 5]);
    }

    #[test]
    fn labels_and_faded_keys_match_live() {
        let p = build(&view(vec![], 0)).unwrap();
        assert_eq!(p.title, "Base");
        assert_eq!(p.keys[0].main, "A");
        assert!(p.keys[2].hold.is_some());
        assert!(p.keys[1].faded, "trasparente");
        assert!(p.keys[3].faded && p.keys[3].main.is_empty(), "vuoto");
        assert!(!p.keys[0].faded);
    }

    #[test]
    fn untitled_layer_and_colour() {
        let p = build(&view(vec![], 1)).unwrap();
        assert_eq!(p.title, "Layer 1");
        assert_eq!(p.layer_color, [255, 0, 0]);
        assert_eq!(p.keys[0].tint, Some([255, 0, 0]));
    }

    #[test]
    fn no_layout_no_picture() {
        let mut v = view(vec![], 0);
        v.layout = None;
        assert!(build(&v).is_none());
    }

    #[test]
    fn layer_out_of_range_still_draws_empty_tiles() {
        let p = build(&view(vec![], 9)).unwrap();
        assert_eq!(p.keys.len(), 52);
        assert!(p.keys.iter().all(|k| k.faded));
    }
}
