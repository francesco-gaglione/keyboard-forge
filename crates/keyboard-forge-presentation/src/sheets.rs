//! Fogli sovrapposti (Versioni, Log, Smart Layers, Impostazioni, Oryx): nomi, testi
//! e piccole regole pure, condivisi dalle interfacce.

use keyboard_forge_application::ports::WindowSource;
use crate::i18n::{msg, text, Lang, Msg, Text};
use keyboard_forge_domain::{LanguagePreference, OverlayPosition, Settings, ThemePreference};

/// Pagina di Oryx che mostra il codice di accesso.
pub const AUTH_PHRASE_URL: &str = "https://configure.zsa.io/account/auth_phrase";
pub const ORYX_URL: &str = "https://configure.zsa.io";

/// Un foglio aperto dal menu del dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Versions,
    Logs,
    SmartLayers,
    Settings,
    Oryx,
}

/// Le voci del menu, nell'ordine in cui compaiono.
pub const MENU: [Sheet; 5] = [Sheet::Versions, Sheet::Logs, Sheet::SmartLayers, Sheet::Settings, Sheet::Oryx];

impl Sheet {
    pub fn title(self, lang: Lang) -> &'static str {
        match self {
            Sheet::Versions => text(Text::SheetVersions, lang),
            Sheet::Logs => "Log",
            Sheet::SmartLayers => "Smart Layers",
            Sheet::Settings => text(Text::SheetSettings, lang),
            Sheet::Oryx => "Oryx",
        }
    }

    /// Nome dato a `--demo-state` (`sheet-versions`, …).
    pub fn from_demo_name(name: &str) -> Option<Sheet> {
        match name {
            "sheet-versions" => Some(Sheet::Versions),
            "sheet-logs" => Some(Sheet::Logs),
            "sheet-smart-layers" => Some(Sheet::SmartLayers),
            "sheet-settings" => Some(Sheet::Settings),
            "sheet-oryx" => Some(Sheet::Oryx),
            _ => None,
        }
    }
}

/// Una singola impostazione dell'app da cambiare.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingChange {
    Theme(ThemePreference),
    Language(LanguagePreference),
    StartMinimized(bool),
    AutoConnect(bool),
    UpdateCheck(bool),
    ApiEnabled(bool),
    Pinned(bool),
    ReduceMotion(bool),
    SolidGlass(bool),
}

pub fn apply_setting(s: &mut Settings, change: SettingChange) {
    match change {
        SettingChange::Theme(t) => s.theme = t,
        SettingChange::Language(l) => s.language = l,
        SettingChange::StartMinimized(v) => s.startup_minimized = v,
        SettingChange::AutoConnect(v) => s.startup_autoconnect = v,
        SettingChange::UpdateCheck(v) => s.update_check = v,
        SettingChange::ApiEnabled(v) => s.api_enabled = v,
        SettingChange::Pinned(v) => s.pinned = v,
        SettingChange::ReduceMotion(v) => s.reduce_motion = v,
        SettingChange::SolidGlass(v) => s.solid_glass = v,
    }
}

/// Layer scelto per una nuova regola, sempre dentro `0..count`.
pub fn clamp_layer(chosen: u8, count: usize) -> u8 {
    chosen.min(count.saturating_sub(1).min(u8::MAX as usize) as u8)
}

/// Esito del controllo aggiornamenti.
pub fn update_text(result: Result<Option<String>, String>, lang: Lang) -> String {
    match result {
        Ok(Some(version)) => msg(&Msg::UpdateAvailable { version: &version }, lang),
        Ok(None) => text(Text::UpdateNone, lang).to_owned(),
        Err(e) => msg(&Msg::UpdateError { error: &e }, lang),
    }
}

/// Nome a parole della posizione della sovrimpressione.
pub fn overlay_position_text(position: OverlayPosition, lang: Lang) -> &'static str {
    let key = match position {
        OverlayPosition::TopLeft => Text::PosTopLeft,
        OverlayPosition::TopCenter => Text::PosTopCenter,
        OverlayPosition::TopRight => Text::PosTopRight,
        OverlayPosition::MiddleLeft => Text::PosMiddleLeft,
        OverlayPosition::Center => Text::PosCenter,
        OverlayPosition::MiddleRight => Text::PosMiddleRight,
        OverlayPosition::BottomLeft => Text::PosBottomLeft,
        OverlayPosition::BottomCenter => Text::PosBottomCenter,
        OverlayPosition::BottomRight => Text::PosBottomRight,
    };
    text(key, lang)
}

/// Riga sotto il titolo di Smart Layers: l'app in primo piano.
pub fn foreground_text(app: &str, source: WindowSource, lang: Lang) -> String {
    if !app.is_empty() {
        msg(&Msg::ActiveApp { app }, lang)
    } else if source == WindowSource::Unsupported {
        text(Text::ForegroundUnsupported, lang).to_owned()
    } else {
        text(Text::ForegroundNone, lang).to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_names_cover_the_menu() {
        let names = ["sheet-versions", "sheet-logs", "sheet-smart-layers", "sheet-settings", "sheet-oryx"];
        let sheets: Vec<_> = names.iter().filter_map(|n| Sheet::from_demo_name(n)).collect();
        assert_eq!(sheets, MENU);
        assert_eq!(Sheet::from_demo_name("sheet-x"), None);
    }

    #[test]
    fn settings_change_one_field() {
        let mut s = Settings::default();
        apply_setting(&mut s, SettingChange::Theme(ThemePreference::Dark));
        assert_eq!(s.theme, ThemePreference::Dark);
        apply_setting(&mut s, SettingChange::Language(LanguagePreference::En));
        assert_eq!(s.language, LanguagePreference::En);
        assert_eq!(s.theme, ThemePreference::Dark);
        apply_setting(&mut s, SettingChange::Pinned(true));
        assert!(s.pinned);
        apply_setting(&mut s, SettingChange::ReduceMotion(true));
        apply_setting(&mut s, SettingChange::SolidGlass(true));
        assert!(s.reduce_motion && s.solid_glass && !s.update_check);
    }

    #[test]
    fn positions_read_the_same_in_italian() {
        for p in OverlayPosition::ALL {
            assert_eq!(overlay_position_text(p, Lang::It), p.label());
            assert_ne!(overlay_position_text(p, Lang::En), p.label());
        }
    }

    #[test]
    fn layer_stays_inside() {
        assert_eq!(clamp_layer(9, 4), 3);
        assert_eq!(clamp_layer(5, 0), 0);
    }

    #[test]
    fn update_wording() {
        let it = Lang::It;
        assert_eq!(update_text(Ok(None), it), "Nessun aggiornamento disponibile");
        assert!(update_text(Ok(Some("1.2".into())), it).contains("1.2"));
        assert!(update_text(Err("rete".into()), it).contains("rete"));
        assert_eq!(update_text(Ok(None), Lang::En), "No update available");
        assert_eq!(foreground_text("firefox", WindowSource::X11, it), "App attiva: firefox");
        assert!(foreground_text("", WindowSource::Unsupported, it).contains("Hyprland e X11"));
        assert_eq!(foreground_text("", WindowSource::Hyprland, it), "App attiva: nessuna finestra in primo piano");
    }
}
