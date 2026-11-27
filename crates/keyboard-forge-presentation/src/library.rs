//! Libreria (cassetto): quali tasti usano una macro o una tap dance, elenchi e
//! modifica delle macro. Senza egui. Le funzioni di modifica restituiscono la
//! macro intera ricostruita; chi le chiama la applica con `KeyEdit::SetMacro`.
use keyboard_forge_domain::editing::text_to_steps;
use keyboard_forge_domain::{Key, Layout, Macro, MacroStep, Modifier};

use crate::i18n::{msg, text, Lang, Msg, Text};
use crate::inspector::slot_text;

/// Ritardo massimo dopo un passo, in ms.
pub const MAX_DELAY_MS: u32 = 5000;

/// Un tasto: layer e posizione (da 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyRef {
    pub layer: usize,
    pub index: usize,
}

/// Una macro del layout, con i tasti che la usano.
#[derive(Debug, Clone, PartialEq)]
pub struct MacroUse {
    pub macro_: Macro,
    /// Tutti i tasti che la usano, in qualunque azione.
    pub users: Vec<KeyRef>,
    /// Quelli in cui la macro è il tocco: gli unici su cui la modifica si può applicare.
    pub editable: Vec<KeyRef>,
}

/// Le macro del layout, senza doppioni, in ordine di comparsa.
pub fn macro_uses(layout: &Layout) -> Vec<MacroUse> {
    let mut out: Vec<MacroUse> = Vec::new();
    for (l, layer) in layout.revision.layers.iter().enumerate() {
        for (i, key) in layer.keys.iter().enumerate() {
            let at = KeyRef { layer: l, index: i };
            for (slot, action) in [&key.tap, &key.hold, &key.double_tap, &key.tap_hold].into_iter().enumerate() {
                let Some(m) = action.as_ref().and_then(|a| a.macro_.as_ref()) else { continue };
                let entry = match out.iter().position(|e| &e.macro_ == m) {
                    Some(p) => &mut out[p],
                    None => {
                        out.push(MacroUse { macro_: m.clone(), users: Vec::new(), editable: Vec::new() });
                        out.last_mut().expect("appena aggiunta")
                    }
                };
                if !entry.users.contains(&at) {
                    entry.users.push(at);
                }
                if slot == 0 && !entry.editable.contains(&at) {
                    entry.editable.push(at);
                }
            }
        }
    }
    out
}

/// Nome in elenco: il nome della macro o «Macro N» (N da 1).
pub fn macro_name(m: &Macro, position: usize) -> String {
    match m.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) => name.to_owned(),
        None => format!("Macro {}", position + 1),
    }
}

/// Un tasto con tap dance (doppio tocco o tocco e tieni) e il suo riassunto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DanceUse {
    pub key: KeyRef,
    pub summary: String,
}

/// Riassunto delle azioni di una tap dance: «Tocco A · Doppio Esc».
pub fn dance_summary(key: &Key, lang: Lang) -> String {
    let mut parts = vec![format!("{} {}", text(Text::DanceTap, lang), slot_text(key.tap.as_ref(), lang))];
    if key.hold.is_some() {
        parts.push(format!("{} {}", text(Text::DanceHold, lang), slot_text(key.hold.as_ref(), lang)));
    }
    if key.double_tap.is_some() {
        parts.push(format!("{} {}", text(Text::DanceDouble, lang), slot_text(key.double_tap.as_ref(), lang)));
    }
    if key.tap_hold.is_some() {
        parts.push(format!("{} {}", text(Text::DanceTapHold, lang), slot_text(key.tap_hold.as_ref(), lang)));
    }
    parts.join(" · ")
}

/// I tasti con tap dance, in ordine di layer e posizione.
pub fn dance_keys(layout: &Layout, lang: Lang) -> Vec<DanceUse> {
    let mut out = Vec::new();
    for (l, layer) in layout.revision.layers.iter().enumerate() {
        for (i, key) in layer.keys.iter().enumerate() {
            if key.double_tap.is_some() || key.tap_hold.is_some() {
                out.push(DanceUse { key: KeyRef { layer: l, index: i }, summary: dance_summary(key, lang) });
            }
        }
    }
    out
}

/// Tasti con un colore proprio (`glow_color`), in ordine di layer e posizione.
/// Con `layer` solo quelli di quel layer.
pub fn own_color_keys(layout: &Layout, layer: Option<usize>) -> Vec<KeyRef> {
    let mut out = Vec::new();
    for (l, lay) in layout.revision.layers.iter().enumerate().filter(|(l, _)| layer.is_none_or(|x| x == *l)) {
        for (i, key) in lay.keys.iter().enumerate() {
            if key.glow_color.is_some() {
                out.push(KeyRef { layer: l, index: i });
            }
        }
    }
    out
}

/// Frase di una riga dei colori: «#0075ff · 3 tasti con colore proprio».
pub fn layer_color_summary(color: Option<&str>, own_keys: usize, lang: Lang) -> String {
    let c = color.map(str::to_lowercase).unwrap_or_else(|| text(Text::NoColor, lang).to_owned());
    match own_keys {
        0 => c,
        n => msg(&Msg::OwnColorKeys { color: &c, count: n }, lang),
    }
}

/// Posizioni, in `layer`, dei tasti elencati (per evidenziarli sulla tastiera).
pub fn indices_in_layer(refs: &[KeyRef], layer: usize) -> Vec<usize> {
    refs.iter().filter(|r| r.layer == layer).map(|r| r.index).collect()
}

/// «Base, tasto 12».
pub fn key_ref_text(layout: &Layout, r: &KeyRef, lang: Lang) -> String {
    msg(&Msg::LayerKey { layer: &layout.layer_title(r.layer), number: r.index }, lang)
}

/// Macro nuova: un solo passo `KC_A`, ritardo 100 ms.
pub fn new_macro() -> Macro {
    Macro { steps: vec![MacroStep { code: "KC_A".into(), modifiers: vec![], delay_ms: 100 }], ..Default::default() }
}

/// Sposta il passo `i` di una posizione in su (`up`) o in giù; ai bordi non cambia nulla.
pub fn move_step(m: &Macro, i: usize, up: bool) -> Macro {
    let mut out = m.clone();
    let j = if up { i.checked_sub(1) } else { Some(i + 1) };
    if let Some(j) = j.filter(|j| *j < out.steps.len() && i < out.steps.len()) {
        out.steps.swap(i, j);
    }
    out
}

/// Toglie il passo `i`; l'ultimo rimasto non si toglie.
pub fn remove_step(m: &Macro, i: usize) -> Macro {
    let mut out = m.clone();
    if out.steps.len() > 1 && i < out.steps.len() {
        out.steps.remove(i);
    }
    out
}

/// Aggiunge o toglie il modificatore `md` al passo `i`.
pub fn toggle_step_modifier(m: &Macro, i: usize, md: Modifier) -> Macro {
    let mut out = m.clone();
    if let Some(s) = out.steps.get_mut(i) {
        let kept: Vec<Modifier> = s.modifiers.iter().copied().filter(|x| *x != md).collect();
        s.modifiers = if kept.len() == s.modifiers.len() { [kept, vec![md]].concat() } else { kept };
    }
    out
}

/// Cambia il codice del passo `i`.
pub fn set_step_code(m: &Macro, i: usize, code: &str) -> Macro {
    let mut out = m.clone();
    if let Some(s) = out.steps.get_mut(i) {
        s.code = code.to_owned();
    }
    out
}

/// Cambia il ritardo del passo `i` (al massimo `MAX_DELAY_MS`).
pub fn set_step_delay(m: &Macro, i: usize, ms: u32) -> Macro {
    let mut out = m.clone();
    if let Some(s) = out.steps.get_mut(i) {
        s.delay_ms = ms.min(MAX_DELAY_MS);
    }
    out
}

/// Aggiunge in coda un passo `KC_A`.
pub fn append_step(m: &Macro) -> Macro {
    let mut out = m.clone();
    out.steps.push(MacroStep { code: "KC_A".into(), modifiers: vec![], delay_ms: 100 });
    out
}

/// Accoda i passi che scrivono `text`; se un carattere non ha tasto, `Err`.
pub fn append_text(m: &Macro, text: &str) -> Result<Macro, char> {
    let steps = text_to_steps(text)?;
    let mut out = m.clone();
    out.steps.extend(steps);
    Ok(out)
}

/// Cambia il nome; un nome vuoto lo toglie.
pub fn rename_macro(m: &Macro, name: &str) -> Macro {
    let mut out = m.clone();
    let name = name.trim();
    out.name = (!name.is_empty()).then(|| name.to_owned());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyboard_forge_domain::{FirmwareConfig, KeyAction, KeyboardModel, Layer, Revision};

    fn blank_layout() -> Layout {
        let layer = |title: &str| Layer { title: title.into(), position: 0, color: None, keys: vec![Key::default(); 12] };
        Layout {
            hash_id: "x".into(),
            title: "t".into(),
            geometry: KeyboardModel::Voyager,
            revision: Revision {
                hash_id: "r".into(),
                title: String::new(),
                model: String::new(),
                created_at: String::new(),
                layers: vec![layer("Base"), layer("Sym")],
                qmk_version: String::new(),
                config: FirmwareConfig::default(),
                combos: vec![],
                swatch: vec![],
            },
            private: false,
        }
    }

    fn three() -> Macro {
        let s = |c: &str| MacroStep { code: c.into(), modifiers: vec![], delay_ms: 10 };
        Macro { steps: vec![s("KC_A"), s("KC_B"), s("KC_C")], ..Default::default() }
    }
    fn codes(m: &Macro) -> Vec<&str> {
        m.steps.iter().map(|s| s.code.as_str()).collect()
    }
    fn code_action(code: &str) -> KeyAction {
        KeyAction { code: code.into(), ..Default::default() }
    }
    fn macro_key(m: &Macro) -> Key {
        Key { tap: Some(KeyAction { code: "KC_TRANSPARENT".into(), macro_: Some(m.clone()), ..Default::default() }), ..Default::default() }
    }
    fn layout() -> Layout {
        let mut l = blank_layout();
        let m = three();
        l.revision.layers[0].keys[2] = macro_key(&m);
        l.revision.layers[0].keys[5] = Key { hold: Some(KeyAction { macro_: Some(m.clone()), ..code_action("KC_A") }), ..Default::default() };
        l.revision.layers[0].keys[7] = Key { tap: Some(code_action("KC_A")), double_tap: Some(code_action("KC_ESCAPE")), ..Default::default() };
        if let Some(layer) = l.revision.layers.get_mut(1) {
            layer.keys[3] = macro_key(&m);
            layer.keys[4] = macro_key(&Macro { name: Some("Altra".into()), ..new_macro() });
        }
        l
    }

    #[test]
    fn moving_swaps_and_stops_at_edges() {
        assert_eq!(codes(&move_step(&three(), 1, true)), ["KC_B", "KC_A", "KC_C"]);
        assert_eq!(codes(&move_step(&three(), 1, false)), ["KC_A", "KC_C", "KC_B"]);
        assert_eq!(move_step(&three(), 0, true), three());
        assert_eq!(move_step(&three(), 2, false), three());
    }

    #[test]
    fn last_step_is_never_removed() {
        let m = remove_step(&three(), 1);
        assert_eq!(codes(&m), ["KC_A", "KC_C"]);
        assert_eq!(codes(&remove_step(&remove_step(&m, 0), 0)), ["KC_C"]);
    }

    #[test]
    fn step_changes_touch_one_step() {
        let m = toggle_step_modifier(&three(), 0, Modifier::LeftShift);
        assert_eq!(m.steps[0].modifiers, vec![Modifier::LeftShift]);
        assert!(toggle_step_modifier(&m, 0, Modifier::LeftShift).steps[0].modifiers.is_empty());
        assert_eq!(codes(&set_step_code(&three(), 2, "KC_Z")), ["KC_A", "KC_B", "KC_Z"]);
        assert_eq!(set_step_delay(&three(), 0, 99_999).steps[0].delay_ms, MAX_DELAY_MS);
    }

    #[test]
    fn text_is_appended_or_rejected() {
        assert_eq!(append_text(&new_macro(), "ab").unwrap().steps.len(), 3);
        assert_eq!(append_text(&new_macro(), "a€").unwrap_err(), '€');
        assert_eq!(append_step(&new_macro()).steps.len(), 2);
    }

    #[test]
    fn rename_trims_and_empty_removes() {
        assert_eq!(rename_macro(&new_macro(), "  Saluto ").name.as_deref(), Some("Saluto"));
        assert_eq!(rename_macro(&rename_macro(&new_macro(), "x"), " ").name, None);
        assert_eq!(macro_name(&new_macro(), 1), "Macro 2");
        assert_eq!(macro_name(&rename_macro(&new_macro(), "Ciao"), 1), "Ciao");
    }

    #[test]
    fn macro_users_are_found_deduplicated_and_split_by_slot() {
        let uses = macro_uses(&layout());
        assert_eq!(uses[0].macro_, three());
        assert_eq!(uses[0].users[0], KeyRef { layer: 0, index: 2 });
        assert!(uses[0].users.contains(&KeyRef { layer: 0, index: 5 }));
        assert!(!uses[0].editable.contains(&KeyRef { layer: 0, index: 5 }), "la macro in hold non si modifica da qui");
        assert!(uses[0].editable.contains(&KeyRef { layer: 0, index: 2 }));
        assert_eq!(uses.iter().filter(|u| u.macro_ == three()).count(), 1);
    }

    #[test]
    fn dance_keys_are_listed_with_summary() {
        let dances = dance_keys(&layout(), Lang::It);
        assert_eq!(dances.len(), 1);
        assert_eq!(dances[0].key, KeyRef { layer: 0, index: 7 });
        assert!(dances[0].summary.contains("Doppio"), "{}", dances[0].summary);
        assert!(dance_keys(&blank_layout(), Lang::It).is_empty());
    }

    #[test]
    fn own_color_keys_are_found_per_layer() {
        let mut l = layout();
        l.revision.layers[0].keys[1].glow_color = Some("#ff0000".into());
        let all = own_color_keys(&l, None);
        assert_eq!(all, vec![KeyRef { layer: 0, index: 1 }]);
        assert!(own_color_keys(&l, Some(1)).is_empty());
        assert_eq!(own_color_keys(&l, Some(0)).len(), 1);
    }

    #[test]
    fn color_summary_counts_keys() {
        assert_eq!(layer_color_summary(Some("#00AAFF"), 0, Lang::It), "#00aaff");
        assert_eq!(layer_color_summary(None, 1, Lang::It), "nessun colore · 1 tasto con colore proprio");
        assert_eq!(layer_color_summary(None, 1, Lang::En), "no color · 1 key with its own color");
        assert!(layer_color_summary(Some("#000000"), 3, Lang::It).ends_with("3 tasti con colore proprio"));
    }

    #[test]
    fn highlight_keeps_only_the_shown_layer() {
        let refs = [KeyRef { layer: 0, index: 2 }, KeyRef { layer: 1, index: 3 }, KeyRef { layer: 0, index: 9 }];
        assert_eq!(indices_in_layer(&refs, 0), vec![2, 9]);
        assert_eq!(indices_in_layer(&refs, 1), vec![3]);
        assert!(indices_in_layer(&refs, 2).is_empty());
    }
}
