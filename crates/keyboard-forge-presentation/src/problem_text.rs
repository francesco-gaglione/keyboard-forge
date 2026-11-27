//! Testi degli errori del generatore QMK: le frasi sono nel catalogo (`i18n`), con match
//! esaustivi: una variante nuova non compila senza il suo testo.
//! Le posizioni sono numerate da 1, come le vede chi usa l'app.

use keyboard_forge_domain::{ProblemKind, ProblemPlace, SourceProblem};

use crate::i18n::{problem_kind, problem_place, text, Lang, Text};

/// Il luogo a parole; `layer_title` e' il nome del layer di un tasto, se si conosce.
/// `None` per i luoghi senza testo (nessun luogo preciso).
pub fn place_text(place: &ProblemPlace, layer_title: Option<&str>, lang: Lang) -> Option<String> {
    problem_place(place, layer_title, lang)
}

/// Cosa non va.
pub fn kind_text(kind: &ProblemKind, lang: Lang) -> String {
    problem_kind(kind, lang)
}

/// Luogo e testo insieme: «Layer "Base", tasto 3: ...». Senza luogo, solo il testo.
pub fn problem_text(problem: &SourceProblem, layer_title: Option<&str>, lang: Lang) -> String {
    let what = kind_text(&problem.kind, lang);
    match place_text(&problem.place, layer_title, lang) {
        Some(place) => format!("{place}: {what}"),
        None => what,
    }
}

/// Dove porta il pulsante del riquadro d'errore, se c'e' un posto dove andare.
pub fn go_to_label(place: &ProblemPlace, lang: Lang) -> Option<&'static str> {
    match place {
        ProblemPlace::Key { .. } => Some(text(Text::GoToKey, lang)),
        ProblemPlace::Macro { .. } => Some(text(Text::GoToMacro, lang)),
        ProblemPlace::Combo(_) => Some(text(Text::GoToCombo, lang)),
        ProblemPlace::Settings | ProblemPlace::None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IT: Lang = Lang::It;

    #[test]
    fn places_count_from_one() {
        assert_eq!(place_text(&ProblemPlace::Key { layer: 0, index: 2 }, Some("Base"), IT).unwrap(), "Layer \"Base\", tasto 3");
        assert_eq!(place_text(&ProblemPlace::Key { layer: 1, index: 0 }, None, IT).unwrap(), "Layer \"2\", tasto 1");
        assert_eq!(place_text(&ProblemPlace::Macro { layer: 0, index: 2 }, Some("Base"), IT).unwrap(), "Macro sul layer \"Base\", tasto 3");
        assert_eq!(place_text(&ProblemPlace::Combo(4), None, IT).unwrap(), "Combo 5");
        assert_eq!(place_text(&ProblemPlace::Settings, None, IT).unwrap(), "Impostazioni");
        assert_eq!(place_text(&ProblemPlace::None, None, IT), None);
    }

    #[test]
    fn problem_joins_place_and_text() {
        let p = SourceProblem::new(ProblemPlace::Key { layer: 0, index: 4 }, ProblemKind::EmptyMacro);
        assert_eq!(problem_text(&p, Some("Base"), IT), "Layer \"Base\", tasto 5: una macro vuota non è ancora supportata");
        let p = SourceProblem::new(ProblemPlace::None, ProblemKind::WrongKeyCount);
        assert_eq!(problem_text(&p, None, IT), "ogni layer deve avere 52 tasti");
    }

    #[test]
    fn combo_keys_count_from_one() {
        assert_eq!(kind_text(&ProblemKind::ComboKeyRepeated { key: 0 }, IT), "il tasto 1 è ripetuto");
        assert_eq!(kind_text(&ProblemKind::ComboKeyMissing { key: 9, layer: 1 }, IT), "il tasto 10 non esiste sul layer 2");
    }

    #[test]
    fn kinds_have_no_english_leftovers() {
        let t = kind_text(&ProblemKind::UnsupportedCode { code: "X".into() }, IT);
        assert!(t.contains("non è ancora supportato"));
    }

    #[test]
    fn button_labels_follow_the_place() {
        assert_eq!(go_to_label(&ProblemPlace::Key { layer: 0, index: 0 }, IT), Some("Vai al tasto"));
        assert_eq!(go_to_label(&ProblemPlace::Macro { layer: 0, index: 0 }, IT), Some("Vai alla macro"));
        assert_eq!(go_to_label(&ProblemPlace::Combo(0), IT), Some("Vai alla combo"));
        assert_eq!(go_to_label(&ProblemPlace::Settings, IT), None);
    }

    fn all_kinds() -> Vec<ProblemKind> {
        use ProblemKind::*;
        let px = |s: &str| format!("PX{s}");
        vec![
            ColourMissingHash { colour: px("a") },
            ColourNotHex { colour: px("a") },
            ColourBadFormat { colour: px("a") },
            UnknownAnimation { name: px("a") },
            UnsupportedCode { code: px("a") },
            LayerCodeWithoutLayer { code: px("a") },
            ModifiersOnLayerCode { code: px("a") },
            MacroOptions,
            EmptyMacro,
            MacroStep { code: px("a") },
            MacroInTapDance,
            CodeInTapDance { code: px("a") },
            MacroWithHold,
            ModifiersOnHold,
            SecondDualFunc,
            TapWithLayerHold { tap: px("a") },
            TapWithModifierHold { tap: px("a") },
            UnsupportedHold { code: px("a") },
            TwoTappingTerms { code: px("a") },
            OnlyVoyager { geometry: px("a") },
            NoKeyOrder,
            WrongKeyCount,
            ComboMissing,
            ComboKeyCount { count: 77 },
            ComboLayerMissing { layer: 76 },
            ComboKeyRepeated { key: 76 },
            ComboKeyMissing { key: 76, layer: 87 },
            ComboKeyTapDance { key: 76 },
            ComboKeyEmpty { key: 76 },
            ComboKeyTransparent { key: 76 },
            ComboNoAction,
            ComboActionMacro,
            ComboActionNotAllowed { code: px("a") },
        ]
    }

    #[test]
    fn every_kind_is_in_both_languages() {
        for kind in all_kinds() {
            let (it, en) = (kind_text(&kind, Lang::It), kind_text(&kind, Lang::En));
            assert!(!it.is_empty() && !en.is_empty(), "{kind:?}");
            assert_ne!(it, en, "{kind:?}");
            for t in [&it, &en] {
                if format!("{kind:?}").contains("PXa") {
                    assert!(t.contains("PXa"), "{kind:?}: {t}");
                }
                if let ProblemKind::ComboKeyCount { .. } = kind {
                    assert!(t.contains("77"), "{kind:?}: {t}");
                }
            }
            if let ProblemKind::ComboKeyMissing { .. } = kind {
                for t in [&it, &en] {
                    assert!(t.contains("77") && t.contains("88"), "{t}");
                }
            }
            if let ProblemKind::ComboLayerMissing { .. } | ProblemKind::ComboKeyRepeated { .. } | ProblemKind::ComboKeyTapDance { .. } | ProblemKind::ComboKeyEmpty { .. } | ProblemKind::ComboKeyTransparent { .. } = kind {
                for t in [&it, &en] {
                    assert!(t.contains("77"), "{kind:?}: {t}");
                }
            }
        }
    }

    #[test]
    fn places_and_buttons_are_in_both_languages() {
        let places = [ProblemPlace::Key { layer: 0, index: 76 }, ProblemPlace::Macro { layer: 0, index: 76 }, ProblemPlace::Combo(76), ProblemPlace::Settings];
        for place in places {
            let (it, en) = (place_text(&place, Some("PXa"), Lang::It).unwrap(), place_text(&place, Some("PXa"), Lang::En).unwrap());
            if !matches!(place, ProblemPlace::Combo(_)) {
                assert_ne!(it, en, "{place:?}");
            }
            if !matches!(place, ProblemPlace::Combo(_) | ProblemPlace::Settings) {
                assert!(it.contains("PXa") && en.contains("PXa"));
            }
            if !matches!(place, ProblemPlace::Settings) {
                assert!(it.contains("77") && en.contains("77"));
            }
            assert_eq!(go_to_label(&place, Lang::It).is_some(), go_to_label(&place, Lang::En).is_some());
        }
        assert_eq!(place_text(&ProblemPlace::None, None, Lang::En), None);
    }
}
