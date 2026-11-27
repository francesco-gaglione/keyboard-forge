//! Frasi delle fasi del flasher, dal catalogo `i18n`.
use crate::i18n::{en, it, Lang};
use keyboard_forge_domain::FlashPhase;

/// La frase di una fase del flasher nella lingua data. Il nucleo non produce frasi: le fa il catalogo.
pub fn flash_phase_text(phase: &FlashPhase, lang: Lang) -> String {
    match lang {
        Lang::It => it::flash_phase(phase),
        Lang::En => en::flash_phase(phase),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_phases() -> Vec<FlashPhase> {
        let phases = vec![
            FlashPhase::Preparing,
            FlashPhase::Connecting,
            FlashPhase::DfuErasing { address: 0x800 },
            FlashPhase::DfuWriting { address: 0x8002000 },
            FlashPhase::HalfkayWriting { address: 0x40 },
            FlashPhase::Block { n: 9, of: 20 },
            FlashPhase::Rebooting,
        ];
        // Esaustività: una variante nuova non compila finché non è nell'elenco.
        for p in &phases {
            match p {
                FlashPhase::Preparing
                | FlashPhase::Connecting
                | FlashPhase::DfuErasing { .. }
                | FlashPhase::DfuWriting { .. }
                | FlashPhase::HalfkayWriting { .. }
                | FlashPhase::Block { .. }
                | FlashPhase::Rebooting => {}
            }
        }
        phases
    }

    #[test]
    fn english_phases_carry_their_parameters() {
        let cases = [
            (FlashPhase::Preparing, "Getting things ready ..."),
            (FlashPhase::Connecting, "Connecting to the keyboard ..."),
            (FlashPhase::DfuErasing { address: 0x800 }, "[DFU] erasing memory at block 0x800"),
            (FlashPhase::DfuWriting { address: 0x8002000 }, "[DFU] flashing memory at block 0x8002000"),
            (FlashPhase::HalfkayWriting { address: 0x40 }, "[HALFKAY] writing to address 0x40"),
            (FlashPhase::Block { n: 9, of: 20 }, "Writing block 9 of 20"),
            (FlashPhase::Rebooting, "Rebooting the keyboard ..."),
        ];
        for (phase, text) in cases {
            assert_eq!(flash_phase_text(&phase, Lang::En), text);
        }
    }

    #[test]
    fn every_phase_is_in_both_languages() {
        for phase in all_phases() {
            let it = flash_phase_text(&phase, Lang::It);
            let en = flash_phase_text(&phase, Lang::En);
            assert!(!it.is_empty() && !en.is_empty(), "{phase:?}");
            assert_ne!(it, en, "{phase:?}");
            let needles: &[&str] = match phase {
                FlashPhase::DfuErasing { .. } => &["0x800"],
                FlashPhase::DfuWriting { .. } => &["0x8002000"],
                FlashPhase::HalfkayWriting { .. } => &["0x40"],
                FlashPhase::Block { .. } => &["9", "20"],
                _ => &[],
            };
            for n in needles {
                assert!(it.contains(n) && en.contains(n), "{phase:?}: manca {n}");
            }
        }
    }
}
