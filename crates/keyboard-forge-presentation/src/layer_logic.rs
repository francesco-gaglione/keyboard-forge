//! Logica pura dei layer in Modifica: dove va la selezione e come si descrivono gli usi.

use keyboard_forge_domain::layers::LayerUse;
use keyboard_forge_domain::Layout;

use crate::i18n::{msg, Lang, Msg};

/// Indice che `selected` assume dopo aver spostato il layer `from` in `to`
/// (gli altri scorrono di uno): chi era selezionato resta sullo stesso layer.
pub fn after_move(selected: usize, from: usize, to: usize) -> usize {
    if selected == from {
        to
    } else if from < to && selected > from && selected <= to {
        selected - 1
    } else if to < from && selected >= to && selected < from {
        selected + 1
    } else {
        selected
    }
}

/// Indice valido dopo aver tolto il layer `removed`, con `count` layer rimasti.
/// Se era quello selezionato, resta lo stesso indice (il layer che gli e' subentrato).
pub fn after_remove(selected: usize, removed: usize, count: usize) -> usize {
    let shifted = if selected > removed { selected - 1 } else { selected };
    shifted.min(count.saturating_sub(1))
}

/// Dove finisce un layer trascinato: `from` è il layer in mano, `centers` i centri
/// verticali delle schede (nell'ordine attuale), `pointer_y` la posizione del puntatore.
/// Il risultato è l'indice che il layer avrà dopo lo spostamento (le altre schede
/// sopra il puntatore restano davanti).
pub fn drop_index(from: usize, centers: &[f32], pointer_y: f32) -> usize {
    centers.iter().enumerate().filter(|(i, c)| *i != from && **c < pointer_y).count()
}

/// Colori di ripiego per i layer senza colore proprio, scelti in base all'indice.
const SWATCHES: [[u8; 3]; 8] = [
    [99, 102, 241],
    [236, 72, 153],
    [20, 184, 166],
    [245, 158, 11],
    [59, 130, 246],
    [239, 68, 68],
    [132, 204, 22],
    [168, 85, 247],
];

/// Colore con cui una scheda rappresenta un layer: quello del layer (se valido e non
/// nero, che vale «spento») o uno di ripiego dalla tavolozza.
pub fn layer_swatch(color: Option<&str>, index: usize) -> [u8; 3] {
    rgb_or_swatch(color.and_then(crate::board::parse_hex), index)
}

/// Come `layer_swatch`, con il colore già in RGB.
pub fn rgb_or_swatch(color: Option<[u8; 3]>, index: usize) -> [u8; 3] {
    match color.filter(|c| *c != [0, 0, 0]) {
        Some(c) => c,
        None => SWATCHES[index % SWATCHES.len()],
    }
}

/// Un uso del layer in parole, per dire all'utente cosa cambiare.
pub fn use_text(u: &LayerUse, layout: &Layout, lang: Lang) -> String {
    match u {
        LayerUse::Key { layer, index } => msg(&Msg::LayerKey { layer: &layout.layer_title(*layer), number: index + 1 }, lang),
        LayerUse::Combo(i) => {
            let name = layout.revision.combos.get(*i).map(|c| c.name.trim()).unwrap_or("");
            if name.is_empty() {
                format!("Combo {}", i + 1)
            } else {
                msg(&Msg::ComboNamed { name }, lang)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyboard_forge_domain::{Combo, Layer};

    #[test]
    fn selection_follows_a_moved_layer() {
        assert_eq!(after_move(1, 1, 3), 3);
        assert_eq!(after_move(2, 1, 3), 1, "scorre a sinistra");
        assert_eq!(after_move(2, 3, 1), 3, "scorre a destra");
        assert_eq!(after_move(0, 1, 3), 0);
        assert_eq!(after_move(4, 1, 3), 4);
    }

    #[test]
    fn drop_index_counts_cards_above_the_pointer() {
        let centers = [10.0, 30.0, 50.0, 70.0];
        assert_eq!(drop_index(1, &centers, 0.0), 0);
        assert_eq!(drop_index(1, &centers, 35.0), 1, "resta dov'è");
        assert_eq!(drop_index(1, &centers, 60.0), 2);
        assert_eq!(drop_index(1, &centers, 500.0), 3);
        assert_eq!(drop_index(3, &centers, 0.0), 0);
        assert_eq!(drop_index(0, &centers, 500.0), 3);
    }

    #[test]
    fn swatch_uses_layer_color_or_falls_back() {
        assert_eq!(layer_swatch(Some("#0075ff"), 2), [0, 117, 255]);
        assert_eq!(layer_swatch(Some("#000000"), 1), SWATCHES[1]);
        assert_eq!(layer_swatch(Some("boh"), 9), SWATCHES[1]);
        assert_eq!(layer_swatch(None, 0), SWATCHES[0]);
    }

    #[test]
    fn selection_stays_valid_after_remove() {
        assert_eq!(after_remove(3, 1, 3), 2);
        assert_eq!(after_remove(1, 1, 3), 1, "subentra il layer successivo");
        assert_eq!(after_remove(2, 2, 2), 1, "tolto l'ultimo");
        assert_eq!(after_remove(0, 2, 2), 0);
        assert_eq!(after_remove(0, 0, 1), 0);
    }

    #[test]
    fn uses_read_in_italian() {
        let layer = |title: &str, position| Layer { title: title.into(), position, color: None, keys: Vec::new() };
        let mut layout = Layout {
            hash_id: String::new(),
            title: String::new(),
            geometry: keyboard_forge_domain::KeyboardModel::Voyager,
            private: false,
            revision: keyboard_forge_domain::Revision {
                hash_id: String::new(),
                title: String::new(),
                model: String::new(),
                created_at: String::new(),
                layers: vec![layer("", 0), layer("Nav", 1)],
                qmk_version: String::new(),
                config: Default::default(),
                combos: Vec::new(),
                swatch: Vec::new(),
            },
        };
        layout.revision.combos = vec![
            Combo { name: "Esci".into(), ..Default::default() },
            Combo::default(),
        ];
        assert_eq!(use_text(&LayerUse::Key { layer: 0, index: 13 }, &layout, Lang::It), "Layer 0, tasto 14");
        assert_eq!(use_text(&LayerUse::Key { layer: 1, index: 0 }, &layout, Lang::It), "Nav, tasto 1");
        assert_eq!(use_text(&LayerUse::Combo(0), &layout, Lang::It), "Combo «Esci»");
        assert_eq!(use_text(&LayerUse::Combo(1), &layout, Lang::It), "Combo 2");
        assert_eq!(use_text(&LayerUse::Combo(0), &layout, Lang::En), "Combo \"Esci\"");
        assert_eq!(use_text(&LayerUse::Key { layer: 1, index: 0 }, &layout, Lang::En), "Nav, key 1");
    }
}
