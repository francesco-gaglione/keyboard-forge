//! Logica pura della finestra di scelta del codice: nomi dei gruppi, ricerca,
//! ricerca nel catalogo.

use keyboard_forge_domain::keycodes::{self, catalog, LAYER_CODES};
use keyboard_forge_domain::qmk_source::OVERLAY_CODE;
use keyboard_forge_domain::{Layout, Macro};

use crate::i18n::{msg, text, Lang, Msg, Text};

/// Nome di un gruppo del catalogo nella lingua data (quelli senza traduzione restano com'è).
pub fn group_name(name: &str, lang: Lang) -> &str {
    let t = match name {
        "Letters" => Text::GroupLetters,
        "Numbers" => Text::GroupNumbers,
        "Symbols" => Text::GroupSymbols,
        "Basic" => Text::GroupBasic,
        "Modifiers" => Text::GroupModifiers,
        "Navigation" => Text::GroupNavigation,
        "Function" => Text::GroupFunction,
        "Lighting" => Text::GroupLighting,
        "Overlay" => Text::GroupOverlay,
        other => return other,
    };
    text(t, lang)
}

/// Testo da mostrare per un codice: l'etichetta, o il codice se e' vuota.
pub fn display(code: &str) -> String {
    let label = keycodes::label(code);
    if label.is_empty() { code.to_owned() } else { label }
}

/// Indice del gruppo del catalogo che contiene `code`.
pub fn group_of(code: &str) -> Option<usize> {
    catalog().iter().position(|g| g.codes.contains(&code))
}

/// Codici di tutti i gruppi il cui nome (italiano o inglese), etichetta o
/// codice contiene `query`, senza distinguere maiuscole e minuscole.
/// Con il testo vuoto non restituisce nulla.
pub fn search(query: &str) -> Vec<&'static str> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for group in catalog() {
        let by_group = group.name.to_lowercase().contains(&q) || group_name(group.name, Lang::It).to_lowercase().contains(&q);
        for code in group.codes {
            if by_group || code.to_lowercase().contains(&q) || display(code).to_lowercase().contains(&q) {
                found.push(*code);
            }
        }
    }
    found
}

/// Sinonimi comuni (italiano e inglese) di un codice, in minuscolo.
pub fn synonyms(code: &str) -> &'static [&'static str] {
    match code {
        "KC_ENTER" => &["invio", "return"],
        "KC_ESCAPE" => &["esc", "escape"],
        "KC_BSPC" => &["backspace", "cancella", "indietro"],
        "KC_DELETE" => &["canc", "delete", "elimina"],
        "KC_SPACE" => &["spazio", "space", "barra spaziatrice"],
        "KC_TAB" => &["tab", "tabulazione"],
        "KC_CAPS" => &["caps", "bloc maiusc", "maiuscole"],
        "KC_LEFT_SHIFT" | "KC_RIGHT_SHIFT" => &["shift", "maiusc", "maiuscolo"],
        "KC_LEFT_CTRL" | "KC_RIGHT_CTRL" => &["ctrl", "control"],
        "KC_LEFT_ALT" | "KC_RIGHT_ALT" => &["alt", "option"],
        "KC_LEFT_GUI" | "KC_RIGHT_GUI" => &["gui", "win", "windows", "super", "cmd", "comando", "meta"],
        "KC_LEFT" => &["freccia sinistra", "sinistra"],
        "KC_RIGHT" => &["freccia destra", "destra"],
        "KC_UP" => &["freccia su", "su"],
        "KC_DOWN" => &["freccia giù", "giu"],
        "KC_PAGE_UP" => &["pagina su", "pgup"],
        "KC_PGDN" => &["pagina giù", "pagina giu", "page down"],
        "KC_PSCR" => &["stamp", "print screen", "stampa"],
        "KC_INSERT" => &["ins", "inserisci"],
        "KC_COMMA" => &["virgola"],
        "KC_DOT" => &["punto"],
        "KC_MINUS" => &["meno", "trattino"],
        "KC_EQUAL" => &["uguale"],
        "KC_SLASH" => &["barra", "slash"],
        "KC_BSLS" => &["backslash", "barra rovesciata"],
        "KC_GRAVE" => &["accento grave", "backtick"],
        "KC_AUDIO_VOL_UP" => &["volume su", "alza volume"],
        "KC_AUDIO_VOL_DOWN" => &["volume giù", "volume giu", "abbassa volume"],
        "KC_AUDIO_MUTE" => &["muto", "mute"],
        OVERLAY_CODE => &["sovrimpressione", "overlay", "mostra tastiera", "layer attivo"],
        _ => &[],
    }
}

/// Quanto un codice corrisponde a `q` (già minuscolo): 0 il migliore.
fn score(code: &str, q: &str, group_hit: bool) -> Option<u8> {
    let lc = code.to_lowercase();
    let bare = lc.strip_prefix("kc_").unwrap_or(&lc).to_owned();
    let label = display(code).to_lowercase();
    let syn = synonyms(code);
    let names = || std::iter::once(label.as_str()).chain(std::iter::once(bare.as_str())).chain(std::iter::once(lc.as_str())).chain(syn.iter().copied());
    if names().any(|n| n == q) {
        Some(0)
    } else if names().any(|n| n.starts_with(q)) {
        Some(1)
    } else if label.contains(q) {
        Some(2)
    } else if lc.contains(q) || syn.iter().any(|s| s.contains(q)) {
        Some(3)
    } else if group_hit {
        Some(4)
    } else {
        None
    }
}

/// Ricerca per pertinenza: nome, codice, sinonimi e gruppo, senza distinguere
/// maiuscole. Prima le corrispondenze esatte, poi gli inizi, poi il resto;
/// a pari pertinenza vale l'ordine del catalogo. Offre solo i codici per cui
/// `offered` è vero. Con il testo vuoto non restituisce nulla.
pub fn ranked_search(query: &str, offered: impl Fn(&str) -> bool) -> Vec<&'static str> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(u8, &'static str)> = Vec::new();
    for group in catalog() {
        let group_hit = group.name.to_lowercase().contains(&q) || group_name(group.name, Lang::It).to_lowercase().contains(&q);
        for code in group.codes {
            if !offered(code) {
                continue;
            }
            if let Some(s) = score(code, &q, group_hit) {
                found.push((s, *code));
            }
        }
    }
    found.sort_by_key(|(s, _)| *s);
    found.into_iter().map(|(_, c)| c).collect()
}

/// Dove si sta scegliendo: tocco, tenuto o doppio tocco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickSlot {
    Tap,
    /// Tenuto, su un tasto che ha anche un tocco: solo modificatori.
    Hold,
    /// Tenuto, su un tasto senza tocco: anche la sovrimpressione.
    HoldOnly,
    DoubleTap,
}

/// Il tenuto del tasto: `HoldOnly` se il tasto non ha un'azione al tocco.
pub fn hold_slot(has_tap: bool) -> PickSlot {
    if has_tap { PickSlot::Hold } else { PickSlot::HoldOnly }
}

/// Spiegazione breve di un codice per il suggerimento, se serve.
pub fn tooltip(code: &str, lang: Lang) -> Option<&'static str> {
    (code == OVERLAY_CODE).then(|| text(Text::OverlayTooltip, lang))
}

/// Perché la sovrimpressione non è offerta in questo slot, se è così.
pub fn overlay_refusal(slot: PickSlot, lang: Lang) -> Option<&'static str> {
    match slot {
        PickSlot::Hold => Some(text(Text::OverlayNotOnHold, lang)),
        PickSlot::DoubleTap => Some(text(Text::OverlayNotOnDouble, lang)),
        _ => None,
    }
}

/// Il codice si può usare in questo slot? Tenuto: solo modificatori; doppio
/// tocco: solo codici `KC_`; tocco: tutto il catalogo.
pub fn offers(slot: PickSlot, code: &str) -> bool {
    match slot {
        PickSlot::Tap => true,
        PickSlot::Hold => group_of(code).is_some_and(|g| catalog()[g].name == "Modifiers"),
        PickSlot::HoldOnly => code == OVERLAY_CODE || group_of(code).is_some_and(|g| catalog()[g].name == "Modifiers"),
        PickSlot::DoubleTap => code.starts_with("KC_"),
    }
}

/// Una voce dell'elenco dei gruppi del selettore.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// Gruppo del catalogo (indice).
    Group(usize),
    Layers,
    Macros,
}

/// Le voci offerte per lo slot: gruppi con almeno un codice utilizzabile, poi
/// i tasti di layer, poi (solo al tocco, se ce ne sono) le macro.
pub fn sections(slot: PickSlot, has_macros: bool) -> Vec<Section> {
    let mut out: Vec<Section> = catalog().iter().enumerate().filter(|(_, g)| g.codes.iter().any(|c| offers(slot, c))).map(|(i, _)| Section::Group(i)).collect();
    out.push(Section::Layers);
    if slot == PickSlot::Tap && has_macros {
        out.push(Section::Macros);
    }
    out
}

/// Nome mostrato per una voce.
pub fn section_name(s: Section, lang: Lang) -> String {
    match s {
        Section::Group(i) => group_name(catalog()[i].name, lang).to_owned(),
        Section::Layers => "Layer".to_owned(),
        Section::Macros => "Macro".to_owned(),
    }
}

/// Tipi di tasto layer offerti per lo slot: (codice, nome).
/// Tenuto vale sempre `MO`, il doppio tocco solo `TG` o `TO`.
pub fn layer_kinds(slot: PickSlot, lang: Lang) -> Vec<(&'static str, &'static str)> {
    let name = |code: &str| -> &'static str {
        let t = match code {
            "MO" => Text::LayerKindMo,
            "TG" => Text::LayerKindTg,
            "TO" => Text::LayerKindTo,
            "OSL" => Text::LayerKindOsl,
            "TT" => Text::LayerKindTt,
            _ => return "Layer",
        };
        text(t, lang)
    };
    LAYER_CODES
        .iter()
        .map(|(c, _)| *c)
        .filter(|c| match slot {
            PickSlot::Tap => true,
            PickSlot::Hold | PickSlot::HoldOnly => *c == "MO",
            PickSlot::DoubleTap => matches!(*c, "TG" | "TO"),
        })
        .map(|c| (c, name(c)))
        .collect()
}

/// Testo di una macro nell'elenco: il nome, o i primi tasti dei passi.
pub fn macro_title(m: &Macro, lang: Lang) -> String {
    if let Some(n) = m.name.as_ref().filter(|n| !n.trim().is_empty()) {
        return n.clone();
    }
    let steps: Vec<String> = m.steps.iter().take(6).map(|s| display(&s.code)).collect();
    if steps.is_empty() { text(Text::EmptyMacro, lang).to_owned() } else { format!("Macro: {}", steps.join(" ")) }
}

/// Le macro presenti nel layout (tutti i layer), senza doppioni, in ordine di comparsa.
pub fn existing_macros(layout: &Layout) -> Vec<Macro> {
    let mut out: Vec<Macro> = Vec::new();
    for layer in &layout.revision.layers {
        for key in &layer.keys {
            for action in [key.tap.as_ref(), key.hold.as_ref(), key.double_tap.as_ref()].into_iter().flatten() {
                if let Some(m) = &action.macro_ {
                    if !out.contains(m) {
                        out.push(m.clone());
                    }
                }
            }
        }
    }
    out
}

/// Macro il cui titolo contiene `query` (senza distinguere maiuscole).
pub fn macros_matching<'a>(macros: &'a [Macro], query: &str, lang: Lang) -> Vec<&'a Macro> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    macros.iter().filter(|m| macro_title(m, lang).to_lowercase().contains(&q) || "macro".contains(&q)).collect()
}

/// Esito dell'ascolto di un tasto della tastiera del computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    Chosen(&'static str),
    Cancelled,
    Refused(String),
}

/// Cosa fare del tasto sentito: `code` è il codice del catalogo se c'è,
/// `escape` se è Esc (che annulla), `key_name` il nome per il messaggio.
pub fn heard(slot: PickSlot, code: Option<&'static str>, escape: bool, key_name: &str, lang: Lang) -> Heard {
    if escape {
        return Heard::Cancelled;
    }
    match code {
        Some(c) if offers(slot, c) => Heard::Chosen(c),
        Some(_) => Heard::Refused(match slot {
            PickSlot::Hold | PickSlot::HoldOnly => text(Text::HeardHoldOnly, lang).to_owned(),
            _ => text(Text::HeardOnlyKc, lang).to_owned(),
        }),
        None => Heard::Refused(msg(&Msg::HeardNoCode { key: key_name }, lang)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_ignores_case_and_matches_code_label_and_group() {
        assert!(search("f1").contains(&"KC_F1"));
        assert!(search("F1").contains(&"KC_F12"), "contiene il testo");
        assert!(search("kc_a").contains(&"KC_A"));
        assert!(search("space").contains(&"KC_SPACE"));
        let by_group = search("lettere");
        assert_eq!(by_group.len(), 26, "il nome italiano del gruppo");
        assert!(search("NAVIGATION").contains(&"KC_HOME"), "il nome inglese, maiuscolo");
    }

    #[test]
    fn search_covers_all_groups_and_empty_text_finds_nothing() {
        assert!(search("").is_empty());
        assert!(search("   ").is_empty());
        let r = search("a");
        assert!(r.contains(&"KC_A") && r.contains(&"RGB_VAI") && r.contains(&"KC_LEFT"), "gruppi diversi");
        assert!(search("zzzz").is_empty());
    }

    #[test]
    fn every_catalog_group_has_a_translation() {
        for g in catalog() {
            assert!(g.name == "Media" || group_name(g.name, Lang::It) != g.name, "{}", g.name);
        }
    }

    #[test]
    fn ranked_search_puts_exact_before_prefix_before_contains() {
        let r = ranked_search("a", |_| true);
        assert_eq!(r[0], "KC_A");
        let r = ranked_search("f1", |_| true);
        let (p1, p12) = (r.iter().position(|c| *c == "KC_F1"), r.iter().position(|c| *c == "KC_F12"));
        assert!(p1 < p12, "F1 prima di F12");
        assert!(ranked_search("", |_| true).is_empty());
        assert!(ranked_search("zzzz", |_| true).is_empty());
    }

    #[test]
    fn ranked_search_knows_synonyms() {
        assert_eq!(ranked_search("invio", |_| true)[0], "KC_ENTER");
        assert_eq!(ranked_search("Cancella", |_| true)[0], "KC_BSPC");
        assert!(ranked_search("maiusc", |_| true).contains(&"KC_LEFT_SHIFT"));
        assert_eq!(ranked_search("spazio", |_| true)[0], "KC_SPACE");
        assert!(ranked_search("win", |_| true).contains(&"KC_LEFT_GUI"));
    }

    #[test]
    fn ranked_search_respects_the_slot() {
        let hold = ranked_search("shift", |c| offers(PickSlot::Hold, c));
        assert!(hold.contains(&"KC_LEFT_SHIFT"));
        assert!(ranked_search("a", |c| offers(PickSlot::Hold, c)).iter().all(|c| group_of(c).is_some_and(|g| catalog()[g].name == "Modifiers")));
        assert!(ranked_search("a", |c| offers(PickSlot::DoubleTap, c)).iter().all(|c| c.starts_with("KC_")));
    }

    #[test]
    fn sections_follow_the_slot() {
        let tap = sections(PickSlot::Tap, true);
        assert_eq!(tap.last(), Some(&Section::Macros));
        assert!(tap.contains(&Section::Layers));
        assert!(!sections(PickSlot::Tap, false).contains(&Section::Macros));
        let hold = sections(PickSlot::Hold, true);
        assert_eq!(hold.len(), 2, "modificatori e layer");
        assert!(!hold.contains(&Section::Macros));
        assert!(!sections(PickSlot::DoubleTap, true).iter().any(|s| matches!(s, Section::Group(i) if catalog()[*i].name == "Lighting")));
    }

    #[test]
    fn overlay_is_found_by_its_names_and_offered_where_allowed() {
        for q in ["sovrimpressione", "Overlay", "sovrimp"] {
            assert!(ranked_search(q, |c| offers(PickSlot::Tap, c)).contains(&OVERLAY_CODE), "{q}");
        }
        assert_eq!(ranked_search("overlay", |_| true)[0], OVERLAY_CODE);
        assert_eq!(display(OVERLAY_CODE), "Overlay");
        assert!(tooltip(OVERLAY_CODE, Lang::It).is_some() && tooltip("KC_A", Lang::It).is_none());
        assert!(offers(PickSlot::Tap, OVERLAY_CODE));
        assert!(offers(PickSlot::HoldOnly, OVERLAY_CODE));
        assert!(!offers(PickSlot::Hold, OVERLAY_CODE), "tenuto con un tocco");
        assert!(!offers(PickSlot::DoubleTap, OVERLAY_CODE));
        assert_eq!(hold_slot(true), PickSlot::Hold);
        assert_eq!(hold_slot(false), PickSlot::HoldOnly);
        assert!(overlay_refusal(PickSlot::Hold, Lang::It).is_some() && overlay_refusal(PickSlot::Tap, Lang::It).is_none());
        assert!(sections(PickSlot::Hold, false).iter().all(|s| !matches!(s, Section::Group(i) if catalog()[*i].name == "Overlay")));
        assert!(sections(PickSlot::HoldOnly, false).iter().any(|s| matches!(s, Section::Group(i) if catalog()[*i].name == "Overlay")));
    }

    #[test]
    fn layer_kinds_follow_the_slot() {
        assert_eq!(layer_kinds(PickSlot::Tap, Lang::It).len(), 5);
        assert_eq!(layer_kinds(PickSlot::Tap, Lang::En)[0].1, "Hold for the layer");
        assert_eq!(layer_kinds(PickSlot::Hold, Lang::It).iter().map(|k| k.0).collect::<Vec<_>>(), ["MO"]);
        assert_eq!(layer_kinds(PickSlot::DoubleTap, Lang::It).iter().map(|k| k.0).collect::<Vec<_>>(), ["TG", "TO"]);
    }

    #[test]
    fn macros_are_named_and_matched() {
        let named = Macro { name: Some("Saluto".into()), ..Default::default() };
        let typed = Macro { steps: vec![keyboard_forge_domain::MacroStep { code: "KC_H".into(), modifiers: vec![], delay_ms: 10 }], ..Default::default() };
        assert_eq!(macro_title(&named, Lang::It), "Saluto");
        assert_eq!(macro_title(&typed, Lang::It), "Macro: H");
        assert_eq!(macro_title(&Macro::default(), Lang::En), "Empty macro");
        let all = [named.clone(), typed];
        assert_eq!(macros_matching(&all, "salu", Lang::It), vec![&named]);
        assert_eq!(macros_matching(&all, "macro", Lang::It).len(), 2);
        assert!(macros_matching(&all, "", Lang::It).is_empty());
    }

    #[test]
    fn heard_decides_per_slot() {
        assert_eq!(heard(PickSlot::Tap, Some("KC_A"), false, "A", Lang::It), Heard::Chosen("KC_A"));
        assert_eq!(heard(PickSlot::Tap, Some("KC_A"), true, "Esc", Lang::It), Heard::Cancelled);
        assert!(matches!(heard(PickSlot::Hold, Some("KC_A"), false, "A", Lang::It), Heard::Refused(_)));
        assert_eq!(heard(PickSlot::Hold, Some("KC_LEFT_SHIFT"), false, "Shift", Lang::It), Heard::Chosen("KC_LEFT_SHIFT"));
        assert!(matches!(heard(PickSlot::Tap, None, false, "F13", Lang::En), Heard::Refused(m) if m.contains("F13")));
    }
}
