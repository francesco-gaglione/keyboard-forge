//! Adding, renaming, moving and removing layers. Layers are referenced by
//! index (layer keys, combos), so every move or removal renumbers them all.

use crate::layout::{Key, KeyAction, Layer, Layout};

/// Most layers the firmware can have: Forge's generated `config.h` sets
/// `LAYER_STATE_8BIT`, and QMK's `quantum/action_layer.h` then gives `MAX_LAYER` 8.
pub const MAX_LAYERS: usize = 8;

/// Something that points at a layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayerUse {
    /// An action of key `index` on `layer` (tap, hold, double tap or tap-hold).
    Key { layer: usize, index: usize },
    /// The combo at this position (it lives on the layer or switches to it).
    Combo(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayerError {
    /// Already at [`MAX_LAYERS`].
    TooMany,
    /// The layer doesn't exist.
    Missing,
    /// The last layer can't go.
    Last,
    /// Something still points at the layer.
    InUse(Vec<LayerUse>),
}

impl std::fmt::Display for LayerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LayerError::TooMany => write!(f, "Il firmware non supporta più di {MAX_LAYERS} layer"),
            LayerError::Missing => write!(f, "Il layer non esiste"),
            LayerError::Last => write!(f, "Deve restare almeno un layer"),
            LayerError::InUse(uses) => write!(f, "Il layer è usato in {} punti", uses.len()),
        }
    }
}

fn actions(key: &mut Key) -> impl Iterator<Item = &mut KeyAction> {
    [&mut key.tap, &mut key.hold, &mut key.double_tap, &mut key.tap_hold].into_iter().flatten()
}

fn remap(layout: &mut Layout, f: impl Fn(usize) -> usize) {
    let rev = &mut layout.revision;
    for layer in &mut rev.layers {
        for key in &mut layer.keys {
            for a in actions(key) {
                a.layer = a.layer.map(&f);
            }
        }
    }
    for c in &mut rev.combos {
        c.layer = f(c.layer);
        if let Some(t) = &mut c.trigger {
            t.layer = t.layer.map(&f);
        }
    }
    for (i, l) in rev.layers.iter_mut().enumerate() {
        l.position = i;
    }
}

/// Add a layer at the end: no colour, every key transparent.
pub fn add_layer(layout: &mut Layout, title: &str) -> Result<(), LayerError> {
    let layers = &mut layout.revision.layers;
    if layers.len() >= MAX_LAYERS {
        return Err(LayerError::TooMany);
    }
    let count = layers.first().map_or(0, |l| l.keys.len());
    let key = Key {
        tap: Some(KeyAction { code: "KC_TRANSPARENT".into(), ..Default::default() }),
        ..Default::default()
    };
    layers.push(Layer { title: title.trim().to_string(), position: layers.len(), color: None, keys: vec![key; count] });
    Ok(())
}

/// Set a layer's title (trimmed; empty means the default one).
pub fn rename_layer(layout: &mut Layout, layer: usize, title: &str) -> Result<(), LayerError> {
    let l = layout.revision.layers.get_mut(layer).ok_or(LayerError::Missing)?;
    l.title = title.trim().to_string();
    Ok(())
}

/// Move layer `from` so it ends up at index `to`; references follow.
pub fn move_layer(layout: &mut Layout, from: usize, to: usize) -> Result<(), LayerError> {
    let n = layout.revision.layers.len();
    if from >= n || to >= n {
        return Err(LayerError::Missing);
    }
    if from == to {
        return Ok(());
    }
    let l = layout.revision.layers.remove(from);
    layout.revision.layers.insert(to, l);
    remap(layout, |i| {
        if i == from {
            to
        } else if from < to && i > from && i <= to {
            i - 1
        } else if from > to && i >= to && i < from {
            i + 1
        } else {
            i
        }
    });
    Ok(())
}

/// What points at `layer`, not counting the layer's own keys.
pub fn layer_uses(layout: &Layout, layer: usize) -> Vec<LayerUse> {
    let mut out = Vec::new();
    for (l, ly) in layout.revision.layers.iter().enumerate().filter(|(l, _)| *l != layer) {
        for (index, key) in ly.keys.iter().enumerate() {
            let hit = [&key.tap, &key.hold, &key.double_tap, &key.tap_hold]
                .into_iter()
                .flatten()
                .any(|a| a.layer == Some(layer));
            if hit {
                out.push(LayerUse::Key { layer: l, index });
            }
        }
    }
    for (i, c) in layout.revision.combos.iter().enumerate() {
        if c.layer == layer || c.trigger.as_ref().is_some_and(|t| t.layer == Some(layer)) {
            out.push(LayerUse::Combo(i));
        }
    }
    out
}

/// Remove a layer nothing else points at; later layers shift down.
pub fn remove_layer(layout: &mut Layout, layer: usize) -> Result<(), LayerError> {
    let n = layout.revision.layers.len();
    if layer >= n {
        return Err(LayerError::Missing);
    }
    if n == 1 {
        return Err(LayerError::Last);
    }
    let uses = layer_uses(layout, layer);
    if !uses.is_empty() {
        return Err(LayerError::InUse(uses));
    }
    layout.revision.layers.remove(layer);
    // Leftover references from the removed layer are gone; the rest shift down.
    remap(layout, |i| if i > layer { i - 1 } else { i });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Combo, Revision};
    use crate::model::KeyboardModel;

    fn act(code: &str, layer: Option<usize>) -> Option<KeyAction> {
        Some(KeyAction { code: code.into(), layer, ..Default::default() })
    }

    fn plain(n: usize) -> Layer {
        Layer { title: format!("L{n}"), position: n, color: None, keys: vec![Key { tap: act("KC_A", None), ..Default::default() }; 4] }
    }

    fn layout(n: usize) -> Layout {
        Layout {
            hash_id: String::new(),
            title: String::new(),
            geometry: KeyboardModel::Voyager,
            private: false,
            revision: Revision {
                hash_id: String::new(),
                title: String::new(),
                model: String::new(),
                created_at: String::new(),
                layers: (0..n).map(plain).collect(),
                qmk_version: String::new(),
                config: Default::default(),
                combos: Vec::new(),
                swatch: Vec::new(),
            },
        }
    }

    /// Layer 0 points at layer 2 with every kind of action, plus a combo.
    fn linked() -> Layout {
        let mut l = layout(4);
        let k = &mut l.revision.layers[0].keys;
        k[0].tap = act("MO", Some(2));
        k[1].hold = act("MO", Some(2));
        k[2].double_tap = act("TG", Some(2));
        k[3].tap_hold = act("LT", Some(2));
        l.revision.combos.push(Combo { key_indices: vec![0, 1], layer: 0, name: String::new(), trigger: act("TG", Some(2)) });
        l.revision.combos.push(Combo { key_indices: vec![0, 1], layer: 3, name: String::new(), trigger: act("KC_A", None) });
        l
    }

    fn targets(l: &Layout) -> Vec<Option<usize>> {
        let k = &l.revision.layers.iter().find(|x| x.title == "L0").unwrap().keys;
        [&k[0].tap, &k[1].hold, &k[2].double_tap, &k[3].tap_hold].into_iter().map(|a| a.as_ref().unwrap().layer).collect()
    }

    #[test]
    fn adds_a_transparent_layer_up_to_the_limit() {
        let mut l = layout(7);
        add_layer(&mut l, "  Nuovo ").unwrap();
        let n = &l.revision.layers[7];
        assert_eq!((n.title.as_str(), n.position, n.color.clone(), n.keys.len()), ("Nuovo", 7, None, 4));
        assert!(n.keys.iter().all(|k| k.tap.as_ref().unwrap().code == "KC_TRANSPARENT"));
        assert_eq!(add_layer(&mut l, "x"), Err(LayerError::TooMany));
        assert_eq!(l.revision.layers.len(), MAX_LAYERS);
    }

    #[test]
    fn renames_with_trim() {
        let mut l = layout(2);
        rename_layer(&mut l, 1, "  Num ").unwrap();
        assert_eq!(l.revision.layers[1].title, "Num");
        rename_layer(&mut l, 1, "  ").unwrap();
        assert_eq!(l.revision.layers[1].display_title(), "Layer 1");
        assert_eq!(rename_layer(&mut l, 5, "x"), Err(LayerError::Missing));
    }

    #[test]
    fn moving_remaps_every_reference() {
        let mut l = linked();
        move_layer(&mut l, 2, 0).unwrap();
        assert_eq!(targets(&l), vec![Some(0); 4]);
        assert_eq!(l.revision.combos[0].trigger.as_ref().unwrap().layer, Some(0));
        assert_eq!(l.revision.combos[0].layer, 1, "layer 0 moved up one");
        assert_eq!(l.revision.combos[1].layer, 3);
        assert_eq!(l.revision.layers.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["L2", "L0", "L1", "L3"]);
        assert_eq!(l.revision.layers.iter().map(|x| x.position).collect::<Vec<_>>(), [0, 1, 2, 3]);

        let mut l = linked();
        move_layer(&mut l, 0, 3).unwrap();
        assert_eq!(targets(&l), vec![Some(1); 4]);
        assert_eq!(l.revision.combos[0].layer, 3);
        assert_eq!(l.revision.combos[1].layer, 2);
        assert_eq!(l.revision.layers[3].title, "L0");

        let before = linked();
        let mut l = before.clone();
        move_layer(&mut l, 1, 1).unwrap();
        assert_eq!(l, before);
        assert_eq!(move_layer(&mut l, 1, 4), Err(LayerError::Missing));
    }

    #[test]
    fn used_layer_is_refused_with_its_uses() {
        let mut l = linked();
        let before = l.clone();
        let Err(LayerError::InUse(uses)) = remove_layer(&mut l, 2) else { panic!() };
        assert_eq!(
            uses,
            vec![
                LayerUse::Key { layer: 0, index: 0 },
                LayerUse::Key { layer: 0, index: 1 },
                LayerUse::Key { layer: 0, index: 2 },
                LayerUse::Key { layer: 0, index: 3 },
                LayerUse::Combo(0),
            ]
        );
        assert_eq!(l, before);
        // A combo living on the layer blocks too.
        assert_eq!(layer_uses(&before, 3), vec![LayerUse::Combo(1)]);
    }

    #[test]
    fn removing_shifts_references_and_ignores_own_uses() {
        let mut l = layout(4);
        l.revision.layers[0].keys[0].tap = act("MO", Some(3));
        l.revision.layers[0].keys[1].hold = act("LT", Some(1));
        l.revision.layers[2].keys[0].tap = act("MO", Some(2));
        l.revision.combos.push(Combo { key_indices: vec![0, 1], layer: 3, name: String::new(), trigger: act("TG", Some(3)) });
        remove_layer(&mut l, 2).unwrap();
        assert_eq!(l.revision.layers.len(), 3);
        assert_eq!(l.revision.layers[0].keys[0].tap.as_ref().unwrap().layer, Some(2));
        assert_eq!(l.revision.layers[0].keys[1].hold.as_ref().unwrap().layer, Some(1));
        assert_eq!((l.revision.combos[0].layer, l.revision.combos[0].trigger.as_ref().unwrap().layer), (2, Some(2)));
        assert_eq!(l.revision.layers.iter().map(|x| x.position).collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(l.revision.layers[2].title, "L3");
    }

    #[test]
    fn the_last_layer_stays() {
        let mut l = layout(1);
        assert_eq!(remove_layer(&mut l, 0), Err(LayerError::Last));
        assert_eq!(remove_layer(&mut l, 3), Err(LayerError::Missing));
    }
}
