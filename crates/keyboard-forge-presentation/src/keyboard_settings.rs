//! Impostazioni della tastiera (autoshift, luci, animazioni): testi e modifiche
//! pure su `FirmwareConfig`. Senza egui. Non sono le impostazioni dell'app.
use keyboard_forge_domain::FirmwareConfig;

use crate::i18n::{animation, msg, text, Lang, Msg, Text};

/// Copia della config con `name` tra le animazioni disattivate (`disabled`) o fuori.
pub fn with_animation(config: &FirmwareConfig, name: &str, disabled: bool) -> FirmwareConfig {
    let mut c = config.clone();
    c.disabled_animations.retain(|a| a != name);
    if disabled {
        c.disabled_animations.push(name.to_owned());
    }
    c
}

/// `CYCLE_ALL` diventa «Cycle all».
pub fn readable_name(name: &str) -> String {
    let lower = name.replace('_', " ").to_lowercase();
    let mut chars = lower.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// Nome di un'animazione RGB da mostrare: dal catalogo, o `readable_name` se il firmware ne ha una che il catalogo non conosce.
pub fn animation_label(name: &str, lang: Lang) -> String {
    animation(name, lang).map(str::to_owned).unwrap_or_else(|| readable_name(name))
}

/// Frase sotto il tempo di spegnimento delle luci.
pub fn timeout_note(minutes: u32, lang: Lang) -> String {
    match minutes {
        0 => text(Text::LightsAlwaysOn, lang).to_owned(),
        n => msg(&Msg::LightsOffAfter { minutes: n }, lang),
    }
}

/// Quante delle animazioni `all` restano scelte sulla tastiera.
pub fn animations_on(config: &FirmwareConfig, all: &[&str]) -> usize {
    all.iter().filter(|a| !config.disabled_animations.iter().any(|d| d == *a)).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> FirmwareConfig {
        FirmwareConfig { disabled_animations: vec!["CYCLE_ALL".into(), "BREATHING".into()], autoshift_timeout: 150, ..Default::default() }
    }

    #[test]
    fn animation_is_turned_off_and_on_without_duplicates() {
        let off = with_animation(&base(), "RAINDROPS", true);
        assert_eq!(off.disabled_animations, ["CYCLE_ALL", "BREATHING", "RAINDROPS"]);
        assert_eq!(with_animation(&off, "RAINDROPS", true), off);
        assert_eq!(with_animation(&off, "RAINDROPS", false), base());
        assert_eq!(with_animation(&base(), "CYCLE_ALL", false).disabled_animations, ["BREATHING"]);
        assert_eq!(with_animation(&base(), "BREATHING", true).autoshift_timeout, 150);
    }

    #[test]
    fn names_and_notes_read_plainly() {
        assert_eq!(readable_name("CYCLE_ALL"), "Cycle all");
        assert_eq!(readable_name(""), "");
        assert!(timeout_note(0, Lang::It).contains("sempre accese"));
        assert!(timeout_note(1, Lang::It).contains("1 minuto"));
        assert!(timeout_note(5, Lang::It).contains("5 minuti"));
        assert!(timeout_note(5, Lang::En).contains("5 minutes"));
    }

    #[test]
    fn every_voyager_animation_is_translated() {
        use keyboard_forge_domain::layout::VOYAGER_ANIMATIONS;
        for name in VOYAGER_ANIMATIONS {
            let (it, en) = (animation(name, Lang::It), animation(name, Lang::En));
            assert!(it.is_some_and(|t| !t.is_empty()), "{name} manca in italiano");
            assert!(en.is_some_and(|t| !t.is_empty()), "{name} manca in inglese");
            assert_ne!(it, en, "{name}: italiano uguale all'inglese");
        }
        assert_eq!(animation_label("CYCLE_ALL", Lang::It), "Ciclo di colori");
        assert_eq!(animation_label("NEW_EFFECT", Lang::It), "New effect");
    }

    #[test]
    fn counts_enabled_animations() {
        assert_eq!(animations_on(&base(), &["CYCLE_ALL", "BREATHING", "RAINDROPS"]), 1);
    }
}
