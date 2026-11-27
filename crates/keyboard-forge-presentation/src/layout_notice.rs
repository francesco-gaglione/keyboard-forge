//! Segnaposto al centro quando non c'è un layout da mostrare: la scelta del
//! messaggio segue lo stato del layout (la vista disegna soltanto).
use keyboard_forge_application::state::LayoutStatus;

use crate::i18n::{text, Lang, Text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeAction {
    Retry,
    SignIn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub message: &'static str,
    /// Testo dell'errore, se c'è.
    pub detail: Option<String>,
    pub action: Option<(NoticeAction, &'static str)>,
}

/// `None`: nessuna tastiera collegata.
pub fn notice(status: Option<&LayoutStatus>, lang: Lang) -> Notice {
    let plain = |message| Notice { message: text(message, lang), detail: None, action: None };
    match status {
        None => plain(Text::NoticeNoKeyboard),
        // In attesa del firmware o layout già caricato ma non ancora disegnabile.
        Some(LayoutStatus::WaitingForFirmware | LayoutStatus::Loading | LayoutStatus::Loaded) => plain(Text::NoticeLoading),
        Some(LayoutStatus::NeedsSignIn) => Notice { message: text(Text::NoticeNeedsSignIn, lang), detail: None, action: Some((NoticeAction::SignIn, text(Text::NoticeSignIn, lang))) },
        Some(LayoutStatus::Failed(error)) => Notice {
            message: text(Text::NoticeOffline, lang),
            detail: Some(error.clone()).filter(|e| !e.is_empty()),
            action: Some((NoticeAction::Retry, text(Text::NoticeRetry, lang))),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IT: Lang = Lang::It;
    const NO_KEYBOARD: &str = "Nessuna tastiera collegata";
    const LOADING: &str = "Carico il layout…";
    const OFFLINE: &str = "Layout non disponibile senza rete";
    const SIGN_IN: &str = "Accedi";
    const RETRY: &str = "Riprova";

    #[test]
    fn message_follows_the_layout_status() {
        assert_eq!(notice(None, IT).message, NO_KEYBOARD);
        assert_eq!(notice(Some(&LayoutStatus::Loading), IT).message, LOADING);
        assert_eq!(notice(Some(&LayoutStatus::WaitingForFirmware), IT).message, LOADING);
        assert_eq!(notice(Some(&LayoutStatus::NeedsSignIn), IT).action, Some((NoticeAction::SignIn, SIGN_IN)));
        let failed = notice(Some(&LayoutStatus::Failed("timeout".into())), IT);
        assert_eq!(failed.message, OFFLINE);
        assert_eq!(failed.detail.as_deref(), Some("timeout"));
        assert_eq!(failed.action, Some((NoticeAction::Retry, RETRY)));
        assert_eq!(notice(Some(&LayoutStatus::Failed(String::new())), IT).detail, None);
    }

    #[test]
    fn no_keyboard_message_only_without_keyboard() {
        for s in [LayoutStatus::Loading, LayoutStatus::NeedsSignIn, LayoutStatus::Failed("x".into()), LayoutStatus::Loaded] {
            assert_ne!(notice(Some(&s), IT).message, NO_KEYBOARD);
        }
    }
}
