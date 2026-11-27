//! Combo (Libreria): titoli, testi e modifiche pure. Senza egui. Ogni modifica
//! restituisce la combo intera ricostruita; chi la chiama la applica con
//! `Forge::replace_combo`.
use keyboard_forge_domain::editing::{takes_modifiers, KeyChoice};
use keyboard_forge_domain::keycodes::LAYER_CODES;
use keyboard_forge_domain::{Combo, Layout, Modifier};

use crate::inspector::action_text;
use crate::i18n::{msg, text, Lang, Msg, Text};
use crate::library::KeyRef;

/// Tasti al massimo in una combo (regola di Oryx).
pub const MAX_COMBO_KEYS: usize = 6;

/// Combo nuova: sul layer dato, nessun tasto, nessuna azione.
pub fn new_combo(layer: usize) -> Combo {
    Combo { layer, ..Default::default() }
}

/// «Nome» della combo, o «Combo N» (N da 1).
pub fn combo_title(c: &Combo, position: usize) -> String {
    match c.name.trim() {
        "" => format!("Combo {}", position + 1),
        name => name.to_owned(),
    }
}

/// L'azione della combo; senza azione lo dice.
pub fn combo_action(c: &Combo, lang: Lang) -> String {
    c.trigger.as_ref().map(|a| action_text(a, lang)).filter(|t| !t.is_empty()).unwrap_or_else(|| text(Text::NoAction, lang).to_owned())
}

/// Etichette dei tasti che attivano la combo, come sono sul suo layer.
pub fn combo_keys(layout: &Layout, c: &Combo, lang: Lang) -> Vec<String> {
    c.key_indices
        .iter()
        .map(|&i| {
            let label = layout.layer(c.layer).and_then(|l| l.keys.get(i)).map(|k| k.labels().main).unwrap_or_default();
            if label.is_empty() { msg(&Msg::KeyNumber { number: i }, lang) } else { label }
        })
        .collect()
}

/// I tasti della combo come riferimenti (per evidenziarli sulla tastiera).
pub fn combo_refs(c: &Combo) -> Vec<KeyRef> {
    c.key_indices.iter().map(|&index| KeyRef { layer: c.layer, index }).collect()
}

/// Aggiunge il tasto `index` ai tasti della combo, o lo toglie se c'è già.
/// Con 6 tasti un tasto nuovo non si aggiunge; togliere si può sempre.
pub fn toggle_key(keys: &[usize], index: usize) -> Vec<usize> {
    let mut out = keys.to_vec();
    if let Some(pos) = out.iter().position(|&k| k == index) {
        out.remove(pos);
    } else if out.len() < MAX_COMBO_KEYS {
        out.push(index);
    }
    out
}

/// La combo con i tasti dopo un clic sul tasto `index` del layer `layer`.
/// Un clic su un altro layer non cambia nulla.
pub fn toggle_combo_key(c: &Combo, layer: usize, index: usize) -> Combo {
    if layer != c.layer {
        return c.clone();
    }
    Combo { key_indices: toggle_key(&c.key_indices, index), ..c.clone() }
}

/// La combo sul layer `layer`; i tasti restano per indice.
pub fn with_layer(c: &Combo, layer: usize) -> Combo {
    Combo { layer, ..c.clone() }
}

/// La combo con un altro nome (vuoto = «Combo N»).
pub fn with_name(c: &Combo, name: &str) -> Combo {
    Combo { name: name.to_owned(), ..c.clone() }
}

/// La combo con l'azione scelta (`KeyChoice::None` = nessuna azione). Cambiando
/// codice restano i modificatori, se il nuovo codice li accetta.
pub fn with_trigger(c: &Combo, choice: &KeyChoice) -> Combo {
    let old_mods = c.trigger.as_ref().map(|a| a.modifiers.clone()).unwrap_or_default();
    let trigger = choice.to_action().map(|mut a| {
        if takes_modifiers(&a) {
            a.modifiers = old_mods;
        }
        a
    });
    Combo { trigger, ..c.clone() }
}

/// La combo col modificatore `m` aggiunto o tolto all'azione. Senza azione, o
/// con un'azione che non li accetta, non cambia nulla.
pub fn with_modifier(c: &Combo, m: Modifier) -> Combo {
    let mut out = c.clone();
    if let Some(a) = out.trigger.as_mut().filter(|a| takes_modifiers(a)) {
        let kept: Vec<Modifier> = a.modifiers.iter().copied().filter(|x| *x != m).collect();
        a.modifiers = if kept.len() == a.modifiers.len() { [kept, vec![m]].concat() } else { kept };
    }
    out
}

/// Nome del tipo di tasto layer.
pub fn layer_kind_name(code: &str, lang: Lang) -> &str {
    let t = match code {
        "MO" => Text::LayerKindMo,
        "TG" => Text::LayerKindTg,
        "TO" => Text::LayerKindTo,
        "OSL" => Text::LayerKindOsl,
        "TT" => Text::LayerKindTt,
        other => return other,
    };
    text(t, lang)
}

/// Codice di layer scelto (`kind` indice di `LAYER_CODES`, sempre dentro).
pub fn layer_kind_code(kind: usize) -> &'static str {
    LAYER_CODES[kind.min(LAYER_CODES.len() - 1)].0
}

/// Indice in `LAYER_CODES` del tipo di tasto layer che la combo usa, se lo usa.
pub fn layer_kind_of(c: &Combo) -> Option<usize> {
    let a = c.trigger.as_ref().filter(|a| a.layer.is_some())?;
    LAYER_CODES.iter().position(|(code, _)| *code == a.code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyboard_forge_domain::KeyAction;

    fn code(c: &str) -> KeyAction {
        KeyAction { code: c.into(), ..Default::default() }
    }

    #[test]
    fn titles_and_actions() {
        assert_eq!(combo_title(&Combo::default(), 0), "Combo 1");
        assert_eq!(combo_title(&Combo { name: "  Esc  ".into(), ..Default::default() }, 3), "Esc");
        assert_eq!(combo_action(&Combo::default(), Lang::It), "Nessuna azione");
        assert_eq!(combo_action(&Combo::default(), Lang::En), "No action");
        let c = Combo { trigger: Some(KeyAction { modifiers: vec![Modifier::LeftCtrl], ..code("KC_A") }), ..Default::default() };
        assert!(combo_action(&c, Lang::It).starts_with("Ctrl"), "{}", combo_action(&c, Lang::It));
    }

    #[test]
    fn toggling_keys_stops_at_six() {
        assert_eq!(toggle_key(&[1, 2], 5), vec![1, 2, 5]);
        assert_eq!(toggle_key(&[1, 2, 5], 2), vec![1, 5]);
        let six = [0, 1, 2, 3, 4, 5];
        assert_eq!(toggle_key(&six, 9), six.to_vec());
        assert_eq!(toggle_key(&six, 3), vec![0, 1, 2, 4, 5]);
    }

    #[test]
    fn click_on_another_layer_changes_nothing() {
        let c = Combo { key_indices: vec![1], layer: 2, ..Default::default() };
        assert_eq!(toggle_combo_key(&c, 0, 5), c);
        assert_eq!(toggle_combo_key(&c, 2, 5).key_indices, vec![1, 5]);
    }

    #[test]
    fn refs_follow_the_combo_layer() {
        let c = Combo { key_indices: vec![3, 4], layer: 1, ..Default::default() };
        assert_eq!(combo_refs(&c), vec![KeyRef { layer: 1, index: 3 }, KeyRef { layer: 1, index: 4 }]);
    }

    #[test]
    fn new_combo_is_empty_and_layer_change_keeps_keys() {
        let n = new_combo(2);
        assert!(n.key_indices.is_empty() && n.trigger.is_none() && n.layer == 2);
        let c = Combo { key_indices: vec![3, 4], layer: 0, name: "x".into(), trigger: Some(KeyAction::default()) };
        let m = with_layer(&c, 1);
        assert_eq!((m.layer, m.key_indices.clone(), m.name.clone()), (1, vec![3, 4], "x".to_string()));
    }

    #[test]
    fn trigger_and_modifier_edits() {
        let c = Combo { key_indices: vec![1, 2], ..Default::default() };
        assert_eq!(with_name(&c, "Esc").name, "Esc");
        let a = with_trigger(&c, &KeyChoice::Code("KC_A".into()));
        assert_eq!(a.trigger.as_ref().unwrap().code, "KC_A");
        let m = with_modifier(&a, Modifier::LeftCtrl);
        assert_eq!(m.trigger.as_ref().unwrap().modifiers, vec![Modifier::LeftCtrl]);
        assert!(with_modifier(&m, Modifier::LeftCtrl).trigger.unwrap().modifiers.is_empty());
        let b = with_trigger(&m, &KeyChoice::Code("KC_B".into()));
        assert_eq!(b.trigger.as_ref().unwrap().modifiers, vec![Modifier::LeftCtrl]);
        let l = with_trigger(&m, &KeyChoice::Layer { code: "MO".into(), layer: 1 });
        let t = l.trigger.as_ref().unwrap();
        assert_eq!((t.layer, t.modifiers.is_empty()), (Some(1), true));
        assert_eq!(with_modifier(&l, Modifier::LeftAlt), l);
        assert_eq!(with_modifier(&c, Modifier::LeftAlt), c);
        assert!(with_trigger(&m, &KeyChoice::None).trigger.is_none());
    }

    #[test]
    fn layer_kinds() {
        assert_eq!(layer_kind_code(99), LAYER_CODES[LAYER_CODES.len() - 1].0);
        let l = with_trigger(&Combo::default(), &KeyChoice::Layer { code: "TG".into(), layer: 1 });
        assert_eq!(layer_kind_of(&l).map(layer_kind_code), Some("TG"));
        assert_eq!(layer_kind_of(&Combo::default()), None);
        assert_eq!(layer_kind_name("MO", Lang::It), "Tieni per il layer");
    }
}
