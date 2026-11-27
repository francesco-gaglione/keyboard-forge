//! Logica del dock in basso e del foglio del flash, senza disegno: testi e
//! stato dell'anello di avanzamento.

use keyboard_forge_application::state::BuildStatus;
use keyboard_forge_domain::layers::{LayerError, MAX_LAYERS};
use keyboard_forge_domain::{FlashStep, KeyboardModel};

use crate::i18n::{msg, text, CountKind, Lang, Msg, Text};

pub fn step_labels(lang: Lang) -> [&'static str; 4] {
    [text(Text::StepCompile, lang), "Reset", text(Text::StepWrite, lang), text(Text::StepDone, lang)]
}

/// Avviso prima del reset.
pub fn reset_warning(lang: Lang) -> &'static str {
    text(Text::ResetWarning, lang)
}

/// Dov'è il tasto di reset, da mostrare prima del flash.
pub fn reset_hint(model: KeyboardModel, lang: Lang) -> &'static str {
    use KeyboardModel as M;
    let key = match model {
        M::Voyager | M::IgnitionVoyagerStm32 | M::IgnitionVoyagerGd32 => Text::ResetHintVoyager,
        M::PlanckEz => Text::ResetHintPlanck,
        M::ErgodoxEz | M::ErgodoxEzSt | M::IgnitionErgodoxStm32 => Text::ResetHintErgodox,
        M::Moonlander | M::Halfmoon | M::IgnitionMoonlander => Text::ResetHintMoonlander,
        _ => Text::ResetHintOther,
    };
    text(key, lang)
}

/// Perché un'operazione sui layer è stata rifiutata (senza l'elenco dei punti d'uso di `InUse`).
pub fn layer_error_text(error: &LayerError, title: &str, lang: Lang) -> String {
    match error {
        LayerError::TooMany => msg(&Msg::LayerLimit { max: MAX_LAYERS }, lang),
        LayerError::Missing => text(Text::LayerMissing, lang).to_string(),
        LayerError::Last => text(Text::LayerLast, lang).to_string(),
        LayerError::InUse(uses) => msg(&Msg::LayerStillUsed { title, count: uses.len() }, lang),
    }
}

/// Anello di avanzamento sul pulsante «Flasha».
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ring {
    /// Niente in corso.
    Off,
    /// In corso, senza una percentuale (compilazione, attesa del reset).
    Spinning,
    /// Scrittura: da 0 a 1.
    Fraction(f32),
}

pub fn ring(build: &BuildStatus, step: Option<&FlashStep>) -> Ring {
    match step {
        Some(step @ FlashStep::Flashing { .. }) => Ring::Fraction(step.fraction()),
        Some(FlashStep::WaitingForBootloader | FlashStep::SelectFirmware) => Ring::Spinning,
        Some(FlashStep::Complete | FlashStep::Failed(_)) => Ring::Off,
        None if matches!(build, BuildStatus::Building(_)) => Ring::Spinning,
        None => Ring::Off,
    }
}

/// «Nessuna modifica», «1 modifica», «N modifiche».
pub fn changes_text(count: usize, lang: Lang) -> String {
    match count {
        0 => text(Text::NoChanges, lang).to_owned(),
        n => msg(&Msg::Changes { count: n }, lang),
    }
}

/// Suggerimento sul numero di modifiche: «6 tasti, 2 combo, 1 layer, 2 impostazioni»
/// (le voci a zero si omettono). `None` se non c'è nulla da dire.
pub fn changes_detail(keys: usize, combos: usize, layers: usize, settings: usize, lang: Lang) -> Option<String> {
    let parts: Vec<String> = [
        (keys, CountKind::Keys),
        (combos, CountKind::Combos),
        (layers, CountKind::Layers),
        (settings, CountKind::Settings),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(count, kind)| msg(&Msg::Count { kind, count }, lang))
    .collect();
    if parts.is_empty() { None } else { Some(parts.join(", ")) }
}

pub fn keyboard_text(name: Option<&str>, lang: Lang) -> String {
    name.filter(|n| !n.is_empty()).map_or_else(|| text(Text::NoKeyboardName, lang).to_owned(), str::to_owned)
}

/// Testo del pulsante principale del dock.
pub fn flash_button_text(ring: Ring, busy: bool, lang: Lang) -> &'static str {
    match (ring, busy) {
        (Ring::Off, _) => text(Text::FlashButton, lang),
        (Ring::Spinning, _) => text(Text::FlashInProgress, lang),
        (Ring::Fraction(_), _) => text(Text::FlashWriting, lang),
    }
}

/// Perché «Flasha» non si può premere, se non si può.
pub fn flash_blocked_reason(connected: bool, can_export: bool, busy: bool, lang: Lang) -> Option<&'static str> {
    if busy {
        Some(text(Text::FlashRunning, lang))
    } else if !connected {
        Some(text(Text::NoKeyboard, lang))
    } else if !can_export {
        Some(text(Text::CannotBuild, lang))
    } else {
        None
    }
}

/// Titolo del foglio per lo stato corrente.
pub fn sheet_title(build: &BuildStatus, step: Option<&FlashStep>, lang: Lang) -> &'static str {
    let t = match step {
        None => match build {
            BuildStatus::Building(_) => Text::SheetBuilding,
            BuildStatus::Failed(_) => Text::SheetBuildFailed,
            BuildStatus::Idle => Text::SheetIdle,
        },
        Some(FlashStep::WaitingForBootloader) => Text::SheetPressReset,
        Some(FlashStep::SelectFirmware) => Text::SheetChooseFirmware,
        Some(FlashStep::Flashing { .. }) => Text::SheetWriting,
        Some(FlashStep::Complete) => Text::SheetDone,
        Some(FlashStep::Failed(_)) => Text::SheetWrong,
    };
    text(t, lang)
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyboard_forge_domain::FlashPhase;

    #[test]
    fn changes_are_counted_in_italian() {
        let it = Lang::It;
        assert_eq!(changes_text(0, it), "Nessuna modifica");
        assert_eq!(changes_text(1, it), "1 modifica");
        assert_eq!(changes_text(7, it), "7 modifiche");
        assert_eq!(changes_text(7, Lang::En), "7 changes");
    }

    #[test]
    fn changes_detail_skips_zeros_and_pluralises() {
        assert_eq!(changes_detail(6, 2, 1, 2, Lang::It).as_deref(), Some("6 tasti, 2 combo, 1 layer, 2 impostazioni"));
        assert_eq!(changes_detail(1, 0, 0, 1, Lang::It).as_deref(), Some("1 tasto, 1 impostazione"));
        assert_eq!(changes_detail(0, 0, 3, 0, Lang::It).as_deref(), Some("3 layer"));
        assert_eq!(changes_detail(0, 0, 0, 0, Lang::It), None);
        assert_eq!(changes_detail(6, 1, 0, 0, Lang::En).as_deref(), Some("6 keys, 1 combo"));
    }

    #[test]
    fn keyboard_text_falls_back() {
        assert_eq!(keyboard_text(None, Lang::It), "Nessuna tastiera");
        assert_eq!(keyboard_text(Some(""), Lang::It), "Nessuna tastiera");
        assert_eq!(keyboard_text(Some("Voyager"), Lang::It), "Voyager");
        assert_eq!(keyboard_text(None, Lang::En), "No keyboard");
    }

    #[test]
    fn ring_follows_build_and_flash() {
        let building = BuildStatus::Building("x".into());
        assert_eq!(ring(&building, None), Ring::Spinning);
        assert_eq!(ring(&BuildStatus::Idle, None), Ring::Off);
        assert_eq!(ring(&BuildStatus::Idle, Some(&FlashStep::WaitingForBootloader)), Ring::Spinning);
        let writing = FlashStep::Flashing { done: 5, total: 20, phase: FlashPhase::Preparing };
        assert_eq!(ring(&BuildStatus::Idle, Some(&writing)), Ring::Fraction(0.25));
        assert_eq!(ring(&BuildStatus::Idle, Some(&FlashStep::Complete)), Ring::Off);
    }

    #[test]
    fn flash_is_blocked_with_a_reason() {
        assert!(flash_blocked_reason(true, true, false, Lang::It).is_none());
        assert!(flash_blocked_reason(false, true, false, Lang::It).is_some());
        assert!(flash_blocked_reason(true, false, false, Lang::En).is_some());
        assert!(flash_blocked_reason(true, true, true, Lang::It).is_some());
    }

    #[test]
    fn every_state_has_a_title() {
        assert_eq!(sheet_title(&BuildStatus::Idle, Some(&FlashStep::Complete), Lang::It), "Fatto!");
        assert_eq!(sheet_title(&BuildStatus::Building(String::new()), None, Lang::It), "Compilo il firmware");
        assert_eq!(sheet_title(&BuildStatus::Idle, Some(&FlashStep::Complete), Lang::En), "Done!");
    }
}

#[cfg(test)]
mod hint_tests {
    use super::*;

    #[test]
    fn hints_and_layer_errors_are_localized() {
        for lang in Lang::ALL {
            assert!(!reset_hint(KeyboardModel::Voyager, lang).is_empty());
            for e in [LayerError::TooMany, LayerError::Missing, LayerError::Last, LayerError::InUse(Vec::new())] {
                assert!(!layer_error_text(&e, "x", lang).is_empty());
            }
        }
        assert!(reset_hint(KeyboardModel::Voyager, Lang::It).starts_with("Non serve"));
        assert!(reset_hint(KeyboardModel::PlanckEz, Lang::En).contains("paperclip"));
    }
}
