//! Modalita' e stati dimostrativi (senza disegno).

use crate::i18n::{text, Lang, Text};

/// Le tre modalita' della tastiera unica al centro.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Live,
    Edit,
    Heatmap,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Edit, Mode::Live, Mode::Heatmap];

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Mode::Edit => text(Text::ModeEdit, lang),
            Mode::Live => "Live",
            Mode::Heatmap => "Heatmap",
        }
    }

    /// Nome dato a `--open`.
    pub fn from_name(name: &str) -> Option<Mode> {
        match name.to_ascii_lowercase().as_str() {
            "live" | "layout" => Some(Mode::Live),
            "edit" | "editor" | "modifica" => Some(Mode::Edit),
            "heatmap" => Some(Mode::Heatmap),
            _ => None,
        }
    }
}

/// Layer da mostrare, sempre dentro `0..count`: Modifica usa quello scelto per
/// modificare; Live e Heatmap seguono la tastiera, salvo un layer guardato a mano.
pub fn shown_layer(mode: Mode, edit_layer: usize, viewed: Option<usize>, keyboard_layer: usize, count: usize) -> usize {
    let layer = match mode {
        Mode::Edit => edit_layer,
        Mode::Live | Mode::Heatmap => viewed.unwrap_or(keyboard_layer),
    };
    layer.min(count.max(1) - 1)
}

/// Stati forzati, solo per gli screenshot dimostrativi (`--demo-state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoState {
    /// Nessuna tastiera collegata (lo decide `main`: non si collega).
    None,
    /// Finestra di accesso a Oryx aperta.
    SignIn,
    /// Errore fatale a tutta finestra.
    Fatal,
    /// Pannello «Compila e flasha» in uno stato forzato (il flusso finto e'
    /// troppo veloce per essere fotografato).
    FlashBuild,
    FlashBuildError,
    /// Errore del generatore su un tasto (riquadro con «Vai al tasto»).
    FlashSourceError,
    FlashReset,
    FlashPick,
    FlashWriting,
    FlashDone,
    FlashError,
    /// Finestra di scelta del codice aperta (con ricerca già scritta / in ascolto).
    Picker,
    PickerSearch,
    PickerListen,
    /// Macro, combo e impostazioni d'esempio nelle pagine del layout.
    SampleData,
}

impl DemoState {
    pub fn from_name(name: &str) -> Option<DemoState> {
        match name.to_ascii_lowercase().as_str() {
            "none" => Some(DemoState::None),
            "signin" => Some(DemoState::SignIn),
            "fatal" => Some(DemoState::Fatal),
            "flash-build" => Some(DemoState::FlashBuild),
            "flash-build-error" => Some(DemoState::FlashBuildError),
            "flash-source-error" => Some(DemoState::FlashSourceError),
            "flash-reset" => Some(DemoState::FlashReset),
            "flash-pick" => Some(DemoState::FlashPick),
            "flash-writing" => Some(DemoState::FlashWriting),
            "flash-done" => Some(DemoState::FlashDone),
            "flash-error" => Some(DemoState::FlashError),
            "picker" => Some(DemoState::Picker),
            "picker-search" => Some(DemoState::PickerSearch),
            "picker-listen" => Some(DemoState::PickerListen),
            "sample-data" => Some(DemoState::SampleData),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shown_layer_follows_keyboard_outside_edit() {
        assert_eq!(shown_layer(Mode::Edit, 2, None, 5, 8), 2);
        assert_eq!(shown_layer(Mode::Live, 2, None, 5, 8), 5);
        assert_eq!(shown_layer(Mode::Heatmap, 2, Some(1), 5, 8), 1);
        assert_eq!(shown_layer(Mode::Live, 0, None, 9, 3), 2);
        assert_eq!(shown_layer(Mode::Live, 0, None, 0, 0), 0);
    }

    #[test]
    fn mode_names() {
        assert_eq!(Mode::from_name("edit"), Some(Mode::Edit));
        assert_eq!(Mode::from_name("HEATMAP"), Some(Mode::Heatmap));
        assert_eq!(Mode::from_name("live"), Some(Mode::Live));
        assert_eq!(Mode::from_name("flash"), None);
    }

    #[test]
    fn labels_follow_the_language() {
        assert_eq!(Mode::Edit.label(Lang::It), "Modifica");
        assert_eq!(Mode::Edit.label(Lang::En), "Edit");
        assert_eq!(Mode::Live.label(Lang::En), "Live");
    }
}
