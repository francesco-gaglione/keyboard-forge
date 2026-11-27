//! Testi dei log (dal catalogo `i18n`) e ora dei log in ora locale, per il foglio dei log e per la copia.
use keyboard_forge_application::{LogEntry, LogEvent};
use crate::i18n::{en, it, Lang};

use crate::versions_text::local_offset;

/// La frase di un evento di log nella lingua data. Il nucleo non produce frasi: le fa il catalogo.
pub fn log_text(event: &LogEvent, lang: Lang) -> String {
    match lang {
        Lang::It => it::log(event),
        Lang::En => en::log(event),
    }
}

/// «HH:MM:SS» da secondi UTC e scarto dell'ora locale in secondi (senza scarto: UTC).
pub fn format_time_of_day(unix: u64, offset_secs: Option<i64>) -> String {
    let s = (unix as i64 + offset_secs.unwrap_or(0)).rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

/// Ora locale di una riga di log.
pub fn local_time_of_day(entry: &LogEntry) -> String {
    format_time_of_day(entry.timestamp, local_offset(entry.timestamp))
}

/// I log come testo semplice, con l'ora locale, per «Copia i log».
pub fn logs_text<'a>(logs: impl Iterator<Item = &'a LogEntry>, lang: Lang) -> String {
    logs.map(|l| format!("{} [{}] {}", local_time_of_day(l), l.level.as_str(), log_text(&l.event, lang))).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyboard_forge_application::LocalSource;

    fn en(event: &LogEvent) -> String {
        log_text(event, Lang::En)
    }

    #[test]
    fn sentences_carry_their_parameters() {
        assert_eq!(en(&LogEvent::Started { version: "1.2".into() }), "Keyboard Forge 1.2 started");
        assert_eq!(
            en(&LogEvent::NewDevice { name: "Voyager".into(), location: "1-2".into(), bootloader: false }),
            "New device detected: Voyager | 1-2 | bootloader: false"
        );
        assert_eq!(en(&LogEvent::UnknownKeyboardEvent { id: 7 }), "Unknown event 0x07 from the keyboard");
        assert_eq!(
            en(&LogEvent::LayoutLoadedLocal { source: LocalSource::SavedFromOryx }),
            "Layout loaded from the local copy (saved from Oryx)"
        );
        assert_eq!(en(&LogEvent::SmartLayersToggled { enabled: true }), "Smart layers on");
        assert_eq!(en(&LogEvent::External("raw".into())), "raw");
        assert_eq!(en(&LogEvent::InvalidPort { text: "abc".into() }), "abc is not a valid port");
        assert_eq!(
            log_text(&LogEvent::InvalidPort { text: "abc".into() }, Lang::It),
            "abc non è una porta valida"
        );
    }

    /// Un esempio per ogni variante di `LogEvent`, con parametri riconoscibili.
    /// Il `match` finale non compila se si aggiunge una variante e ci si dimentica di qui.
    fn all_events() -> Vec<LogEvent> {
        use LogEvent::*;
        let s = |t: &str| t.to_string();
        let events = vec![
            External(s("PXexternal")),
            Started { version: s("PXver") },
            ListUsbFailed { error: s("PXerr") },
            NewDevice { name: s("PXname"), location: s("PXloc"), bootloader: true },
            DeviceDisconnected { name: s("PXname") },
            AutoConnecting,
            ConnectUnknownDevice,
            DeviceOpened { name: s("PXname"), location: s("PXloc") },
            AskFirmwareVersionFailed { error: s("PXerr") },
            ConnectFailed { name: s("PXname"), error: s("PXerr") },
            DeviceClosed { name: s("PXname") },
            SendFailed { command: s("PXcmd"), error: s("PXerr") },
            FirmwareRuns { layout_id: s("PXlay"), revision_id: s("PXrev") },
            ProtocolVersion { version: s("PXver") },
            PairingStarted,
            PairingWaitingForKey,
            PairingSucceeded,
            PairingFailed,
            ConnectionClosed,
            UnknownKeyboardEvent { id: 0x5a },
            FirmwareVersionTimeout,
            DropFlashedCopyFailed { error: s("PXerr") },
            FlashedFromOutside,
            LayoutLoadedLocal { source: LocalSource::FlashedFromForge },
            LayoutLoadedLocal { source: LocalSource::SavedFromOryx },
            KeepLocalCopyFailed { error: s("PXerr") },
            LayoutPrivate,
            LayoutLoadFailed { error: s("PXerr") },
            LayoutLoaded { title: s("PXtitle"), layers: 77 },
            SaveSignInFailed { error: s("PXerr") },
            SignedIn { name: s("PXname") },
            AuthFailed { error: s("PXerr") },
            ForgetSignInFailed { error: s("PXerr") },
            EditNeedsLayout,
            RemoveDraftFailed { error: s("PXerr") },
            EditsReverted,
            SaveDraftFailed { error: s("PXerr") },
            SourcesExported { dir: s("PXdir") },
            BuildStarted { keyboard: s("PXkb") },
            FirmwareBuilt { file: s("PXfile") },
            BuildFailed { error: s("PXerr") },
            SmartLayersSaveFailed { error: s("PXerr") },
            SmartLayersToggled { enabled: true },
            SmartLayersToggled { enabled: false },
            SmartLayersNeedKeyboard,
            HeatmapNeedsLayout,
            HeatmapCleared,
            HeatmapSaveFailed { error: s("PXerr") },
            FlashPhase(keyboard_forge_domain::FlashPhase::Block { n: 9, of: 20 }),
            FlashStarting { file: s("PXfile"), device: s("PXdev") },
            HistoryAddFailed { error: s("PXerr") },
            HistoryRemoveFailed { error: s("PXerr") },
            HistoryVersionMissing,
            HistoryReopened { title: s("PXtitle") },
            RecordFlashedFailed { error: s("PXerr") },
            FlashComplete,
            SettingsSaveFailed { error: s("PXerr") },
            ApiStarted { port: 5151 },
            ApiNotRunning { error: s("PXerr") },
            AutostartFailed { error: s("PXerr") },
            ClearDataFailed { error: s("PXerr") },
            DataCleared,
            InvalidPort { text: s("PXtext") },
        ];
        // Controllo di esaustività: ogni variante deve comparire nell'elenco sopra.
        for e in &events {
            match e {
                External(_) | Started { .. } | ListUsbFailed { .. } | NewDevice { .. } | DeviceDisconnected { .. } | AutoConnecting
                | ConnectUnknownDevice | DeviceOpened { .. } | AskFirmwareVersionFailed { .. } | ConnectFailed { .. }
                | DeviceClosed { .. } | SendFailed { .. } | FirmwareRuns { .. } | ProtocolVersion { .. } | PairingStarted
                | PairingWaitingForKey | PairingSucceeded | PairingFailed | ConnectionClosed | UnknownKeyboardEvent { .. }
                | FirmwareVersionTimeout | DropFlashedCopyFailed { .. } | FlashedFromOutside | LayoutLoadedLocal { .. }
                | KeepLocalCopyFailed { .. } | LayoutPrivate | LayoutLoadFailed { .. } | LayoutLoaded { .. }
                | SaveSignInFailed { .. } | SignedIn { .. } | AuthFailed { .. } | ForgetSignInFailed { .. } | EditNeedsLayout
                | RemoveDraftFailed { .. } | EditsReverted | SaveDraftFailed { .. } | SourcesExported { .. }
                | BuildStarted { .. } | FirmwareBuilt { .. } | BuildFailed { .. } | SmartLayersSaveFailed { .. }
                | SmartLayersToggled { .. } | SmartLayersNeedKeyboard | HeatmapNeedsLayout | HeatmapCleared
                | HeatmapSaveFailed { .. } | FlashPhase(_) | FlashStarting { .. } | HistoryAddFailed { .. }
                | HistoryRemoveFailed { .. } | HistoryVersionMissing | HistoryReopened { .. } | RecordFlashedFailed { .. }
                | FlashComplete | SettingsSaveFailed { .. } | ApiStarted { .. } | ApiNotRunning { .. } | AutostartFailed { .. }
                | ClearDataFailed { .. } | DataCleared | InvalidPort { .. } => {}
            }
        }
        events
    }

    #[test]
    fn every_event_is_in_both_languages() {
        for event in all_events() {
            let it = log_text(&event, Lang::It);
            let en = log_text(&event, Lang::En);
            assert!(!it.is_empty() && !en.is_empty(), "{event:?}");
            // I parametri (riconoscibili dal prefisso PX) compaiono in tutte e due.
            for text in [&it, &en] {
                let params = format!("{event:?}");
                for word in params.split('"').filter(|w| w.starts_with("PX")) {
                    assert!(text.contains(word), "{event:?}: manca {word} in «{text}»");
                }
            }
            if !matches!(event, LogEvent::External(_)) {
                assert_ne!(it, en, "{event:?}: italiano e inglese uguali");
            } else {
                assert_eq!(it, en);
            }
        }
        // I numeri non hanno prefisso: controllo a parte.
        let numeric = [
            (LogEvent::LayoutLoaded { title: "t".into(), layers: 77 }, "77"),
            (LogEvent::ApiStarted { port: 5151 }, "5151"),
            (LogEvent::UnknownKeyboardEvent { id: 0x5a }, "0x5a"),
        ];
        for (event, needle) in numeric {
            for lang in Lang::ALL {
                assert!(log_text(&event, lang).contains(needle), "{event:?}");
            }
        }
    }

    #[test]
    fn applies_the_offset_and_wraps_the_day() {
        // 22:14:05 UTC
        let t = 1_794_867_245;
        assert_eq!(format_time_of_day(t, None), "22:14:05");
        assert_eq!(format_time_of_day(t, Some(3600)), "23:14:05");
        assert_eq!(format_time_of_day(t, Some(2 * 3600)), "00:14:05");
        assert_eq!(format_time_of_day(t, Some(-23 * 3600)), "23:14:05");
        assert_eq!(format_time_of_day(0, Some(-3600)), "23:00:00");
    }
}
