//! Comandi dell'app e scorciatoie, senza egui. La tabella `SHORTCUTS` è l'unica fonte:
//! serve a gestire i tasti, a mostrarli nella palette e nei suggerimenti.
use keyboard_forge_domain::{LanguagePreference, ThemePreference};

use crate::i18n::{self, Cmd, Lang, Text};
use crate::mode::Mode;
use crate::sheets::{Sheet, MENU};

/// Sezione della Libreria (la vista ha le sue, con lo stesso ordine).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibrarySection {
    Macros,
    Combos,
    Dances,
    Colors,
    Settings,
}

impl LibrarySection {
    pub const ALL: [LibrarySection; 5] = [LibrarySection::Macros, LibrarySection::Combos, LibrarySection::Dances, LibrarySection::Colors, LibrarySection::Settings];

    pub fn name(self, lang: Lang) -> &'static str {
        i18n::text(
            match self {
                LibrarySection::Macros => Text::LibMacros,
                LibrarySection::Combos => Text::LibCombos,
                LibrarySection::Dances => Text::LibDances,
                LibrarySection::Colors => Text::LibColors,
                LibrarySection::Settings => Text::LibSettings,
            },
            lang,
        )
    }
}

/// Un'azione dell'app raggiungibile dalla palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    OpenPalette,
    SetMode(Mode),
    GoToLayer(usize),
    AddLayer,
    ToggleLibrary,
    OpenLibrary(LibrarySection),
    Flash,
    FlashFile,
    OpenSheet(Sheet),
    SetTheme(ThemePreference),
    SetLanguage(LanguagePreference),
    SetReduceMotion(bool),
    SetSolidGlass(bool),
    Deselect,
    RevertAll,
    /// Chiude davvero il programma (anche con la sovrimpressione accesa).
    Quit,
}

/// Tasto di una scorciatoia (nomi propri, per non dipendere da egui).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Letter(char),
    Digit(u8),
    Comma,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub ctrl: bool,
    pub shift: bool,
    pub key: Key,
}

const fn plain(key: Key) -> Shortcut {
    Shortcut { ctrl: false, shift: false, key }
}
const fn ctrl(key: Key) -> Shortcut {
    Shortcut { ctrl: true, shift: false, key }
}

impl Shortcut {
    /// Testo mostrato: «Ctrl+K», «L», «Esc».
    pub fn label(&self, lang: Lang) -> String {
        let key = match self.key {
            Key::Letter(c) => c.to_ascii_uppercase().to_string(),
            Key::Digit(d) => d.to_string(),
            Key::Comma => ",".to_owned(),
            Key::Escape => "Esc".to_owned(),
        };
        format!("{}{}{key}", if self.ctrl { "Ctrl+" } else { "" }, if self.shift { format!("{}+", i18n::text(Text::ShiftKey, lang)) } else { String::new() })
    }

    /// In Live e Heatmap si scrive sulla tastiera per vederla reagire: lì i tasti
    /// singoli (lettere e cifre) non devono scattare, solo Ctrl+… ed Esc.
    pub fn active_in(&self, mode: Mode) -> bool {
        mode == Mode::Edit || self.ctrl || self.key == Key::Escape
    }
}

/// Tutte le scorciatoie dell'app. Quelle senza Ctrl non scattano mentre un campo
/// di testo ha il focus (lo decide la vista); Ctrl+K scatta sempre.
pub const SHORTCUTS: &[(Command, Shortcut)] = &[
    (Command::OpenPalette, ctrl(Key::Letter('k'))),
    (Command::GoToLayer(0), plain(Key::Digit(1))),
    (Command::GoToLayer(1), plain(Key::Digit(2))),
    (Command::GoToLayer(2), plain(Key::Digit(3))),
    (Command::GoToLayer(3), plain(Key::Digit(4))),
    (Command::GoToLayer(4), plain(Key::Digit(5))),
    (Command::GoToLayer(5), plain(Key::Digit(6))),
    (Command::GoToLayer(6), plain(Key::Digit(7))),
    (Command::GoToLayer(7), plain(Key::Digit(8))),
    (Command::GoToLayer(8), plain(Key::Digit(9))),
    (Command::ToggleLibrary, plain(Key::Letter('l'))),
    (Command::Deselect, plain(Key::Escape)),
    (Command::SetMode(Mode::Edit), plain(Key::Letter('e'))),
    (Command::SetMode(Mode::Live), plain(Key::Letter('v'))),
    (Command::SetMode(Mode::Heatmap), plain(Key::Letter('h'))),
    (Command::AddLayer, plain(Key::Letter('n'))),
    (Command::Flash, Shortcut { ctrl: true, shift: true, key: Key::Letter('f') }),
    (Command::FlashFile, ctrl(Key::Letter('o'))),
    (Command::OpenSheet(Sheet::Settings), ctrl(Key::Comma)),
    (Command::Quit, ctrl(Key::Letter('q'))),
];

pub fn shortcut_of(command: Command) -> Option<Shortcut> {
    SHORTCUTS.iter().find(|(c, _)| *c == command).map(|(_, s)| *s)
}

/// Testo di un suggerimento: «Libreria (L)», o solo il nome se non c'è scorciatoia.
pub fn with_shortcut(name: &str, command: Command, lang: Lang) -> String {
    match shortcut_of(command) {
        Some(s) => format!("{name} ({})", s.label(lang)),
        None => name.to_owned(),
    }
}

/// Ciò che serve a decidere quali comandi sono disponibili.
#[derive(Clone, Debug)]
pub struct CommandContext {
    pub connected: bool,
    /// C'è una bozza da modificare.
    pub has_draft: bool,
    pub mode: Mode,
    pub layer_titles: Vec<String>,
    pub edited: usize,
    pub has_selection: bool,
    pub library_open: bool,
    pub theme: ThemePreference,
    pub language: LanguagePreference,
    pub reduce_motion: bool,
    pub solid_glass: bool,
    /// Perché «Flasha» è spento, se lo è.
    pub flash_blocked: Option<&'static str>,
    pub can_flash_file: bool,
}

/// Una voce della palette.
#[derive(Clone, Debug, PartialEq)]
pub struct CommandItem {
    pub command: Command,
    pub title: String,
    /// Parole in più con cui si trova la voce.
    pub keywords: &'static str,
    pub shortcut: Option<Shortcut>,
    /// Perché non si può eseguire, se non si può.
    pub disabled: Option<&'static str>,
}

impl CommandItem {
    pub fn enabled(&self) -> bool {
        self.disabled.is_none()
    }
}

/// Le voci visibili nel contesto, nell'ordine di presentazione. Le voci che non hanno
/// senso (il tema già in uso, «Deseleziona» senza selezione) non compaiono; quelle che
/// servono ma non si possono usare restano, con il motivo.
pub fn all(cx: &CommandContext, lang: Lang) -> Vec<CommandItem> {
    let t = |text: Text| i18n::text(text, lang);
    let mut v: Vec<CommandItem> = Vec::new();
    let mut push = |command: Command, title: String, keywords: &'static str, disabled: Option<&'static str>| {
        v.push(CommandItem { command, title, keywords, shortcut: shortcut_of(command), disabled });
    };
    let keyboard = (!cx.connected).then(|| t(Text::NoKeyboard));
    let draft = if !cx.connected { Some(t(Text::NoKeyboard)) } else if !cx.has_draft { Some(t(Text::NoDraft)) } else { None };
    for mode in Mode::ALL {
        if mode != cx.mode {
            push(Command::SetMode(mode), i18n::command(&Cmd::SwitchMode { mode: mode.label(lang) }, lang), "modalità vista tastiera", keyboard);
        }
    }
    for (i, title) in cx.layer_titles.iter().enumerate() {
        push(Command::GoToLayer(i), i18n::command(&Cmd::GoToLayer { number: i + 1, title }, lang), "livello", None);
    }
    push(Command::AddLayer, t(Text::CmdAddLayer).to_owned(), "nuovo crea livello", draft);
    push(Command::ToggleLibrary, t(if cx.library_open { Text::CmdCloseLibrary } else { Text::CmdOpenLibrary }).to_owned(), "macro combo cassetto", draft);
    for section in LibrarySection::ALL {
        push(Command::OpenLibrary(section), i18n::command(&Cmd::Library { section: section.name(lang) }, lang), "apri", draft);
    }
    push(Command::Flash, t(Text::CmdFlash).to_owned(), "compila scrivi firmware carica", cx.flash_blocked);
    push(Command::FlashFile, t(Text::CmdFlashFile).to_owned(), "firmware bin scegli", (!cx.can_flash_file).then(|| t(Text::FlashRunning)));
    for sheet in MENU {
        push(Command::OpenSheet(sheet), i18n::command(&Cmd::OpenSheet { title: sheet.title(lang) }, lang), "foglio", None);
    }
    for (pref, name) in [(ThemePreference::Light, Text::CmdThemeLight), (ThemePreference::Dark, Text::CmdThemeDark), (ThemePreference::System, Text::CmdThemeSystem)] {
        if pref != cx.theme {
            push(Command::SetTheme(pref), t(name).to_owned(), "aspetto colori", None);
        }
    }
    for (pref, name) in [(LanguagePreference::It, Text::CmdLangIt), (LanguagePreference::En, Text::CmdLangEn), (LanguagePreference::System, Text::CmdLangSystem)] {
        if pref != cx.language {
            push(Command::SetLanguage(pref), t(name).to_owned(), "lingua language idioma", None);
        }
    }
    push(
        Command::SetReduceMotion(!cx.reduce_motion),
        t(if cx.reduce_motion { Text::CmdRestoreMotion } else { Text::CmdReduceMotion }).to_owned(),
        "movimento dissolvenza aspetto",
        None,
    );
    push(
        Command::SetSolidGlass(!cx.solid_glass),
        t(if cx.solid_glass { Text::CmdGlassOn } else { Text::CmdGlassOff }).to_owned(),
        "sfocatura trasparenza aspetto prestazioni",
        None,
    );
    if cx.has_selection {
        push(Command::Deselect, t(Text::CmdDeselect).to_owned(), "selezione", None);
    }
    if cx.edited > 0 {
        push(Command::RevertAll, i18n::command(&Cmd::RevertAll { count: cx.edited }, lang), "ripristina scarta bozza", None);
    }
    push(Command::Quit, t(Text::CmdQuit).to_owned(), "esci chiudi termina quit exit close", None);
    v
}

/// Pertinenza di una voce (più basso = meglio): titolo uguale, inizio del titolo, inizio
/// di una parola, parte del titolo, parole chiave, lettere in ordine.
fn score(item: &CommandItem, q: &str) -> Option<u8> {
    let title = item.title.to_lowercase();
    if title == q {
        Some(0)
    } else if title.starts_with(q) {
        Some(1)
    } else if title.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(q)) {
        Some(2)
    } else if title.contains(q) {
        Some(3)
    } else if item.keywords.split_whitespace().any(|w| w.starts_with(q)) {
        Some(4)
    } else if is_subsequence(q, &title) {
        Some(5)
    } else {
        None
    }
}

fn is_subsequence(q: &str, text: &str) -> bool {
    let mut chars = text.chars();
    q.chars().filter(|c| !c.is_whitespace()).all(|c| chars.any(|t| t == c))
}

/// Indici delle voci che corrispondono, dalla più pertinente. A pari pertinenza le
/// disponibili vengono prima di quelle spente, poi vale l'ordine della tabella. Senza
/// testo, tutte nell'ordine di partenza.
pub fn filter(items: &[CommandItem], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return (0..items.len()).collect();
    }
    let mut found: Vec<(u8, bool, usize)> = items.iter().enumerate().filter_map(|(i, it)| score(it, &q).map(|s| (s, !it.enabled(), i))).collect();
    found.sort();
    found.into_iter().map(|(_, _, i)| i).collect()
}

/// Prima riga visibile di una lista lunga, perché la scelta resti in vista.
pub fn window_start(selected: usize, total: usize, visible: usize) -> usize {
    if total <= visible {
        return 0;
    }
    selected.saturating_sub(visible - 1).min(total - visible)
}

/// Sposta la scelta di `delta` righe senza uscire dall'elenco (non gira).
pub fn move_selection(selected: usize, total: usize, delta: i32) -> usize {
    if total == 0 {
        return 0;
    }
    (selected as i64 + delta as i64).clamp(0, total as i64 - 1) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    const IT: Lang = Lang::It;

    fn all_it(cx: &CommandContext) -> Vec<CommandItem> {
        all(cx, IT)
    }

    fn cx() -> CommandContext {
        CommandContext {
            connected: true,
            has_draft: true,
            mode: Mode::Edit,
            layer_titles: vec!["Base".into(), "Navigazione".into()],
            edited: 0,
            has_selection: false,
            library_open: false,
            theme: ThemePreference::System,
            language: LanguagePreference::System,
            reduce_motion: false,
            solid_glass: false,
            flash_blocked: None,
            can_flash_file: true,
        }
    }

    #[test]
    fn shortcuts_do_not_collide() {
        for (i, (_, a)) in SHORTCUTS.iter().enumerate() {
            for (_, b) in &SHORTCUTS[i + 1..] {
                assert_ne!(a, b, "scorciatoia doppia: {}", a.label(IT));
            }
        }
        let commands: Vec<Command> = SHORTCUTS.iter().map(|(c, _)| *c).collect();
        for (i, c) in commands.iter().enumerate() {
            assert!(!commands[i + 1..].contains(c), "comando con due scorciatoie: {c:?}");
        }
    }

    #[test]
    fn existing_shortcuts_are_kept() {
        assert_eq!(shortcut_of(Command::ToggleLibrary).unwrap().label(IT), "L");
        assert_eq!(shortcut_of(Command::Deselect).unwrap().label(IT), "Esc");
        assert_eq!(shortcut_of(Command::GoToLayer(2)).unwrap().label(IT), "3");
        assert_eq!(shortcut_of(Command::OpenPalette).unwrap().label(IT), "Ctrl+K");
        assert_eq!(shortcut_of(Command::Flash).unwrap().label(IT), "Ctrl+Maiusc+F");
        assert_eq!(with_shortcut("Libreria", Command::ToggleLibrary, IT), "Libreria (L)");
        assert_eq!(with_shortcut("Versioni", Command::OpenSheet(Sheet::Versions), IT), "Versioni");
    }

    #[test]
    fn typing_in_live_or_heatmap_does_not_trigger_single_keys() {
        for mode in [Mode::Live, Mode::Heatmap] {
            for command in [Command::SetMode(Mode::Live), Command::SetMode(Mode::Edit), Command::ToggleLibrary, Command::AddLayer, Command::GoToLayer(0)] {
                assert!(!shortcut_of(command).unwrap().active_in(mode), "{command:?} in {mode:?}");
            }
            assert!(shortcut_of(Command::OpenPalette).unwrap().active_in(mode));
            assert!(shortcut_of(Command::Deselect).unwrap().active_in(mode));
        }
        assert!(SHORTCUTS.iter().all(|(_, s)| s.active_in(Mode::Edit)));
    }

    #[test]
    fn only_ctrl_chords_may_use_modifiers_with_letters_free_of_text() {
        // Le scorciatoie senza Ctrl sono tasti singoli: nessuna usa solo Maiusc.
        assert!(SHORTCUTS.iter().all(|(_, s)| !s.shift || s.ctrl));
    }

    #[test]
    fn items_follow_the_context() {
        let items = all(&cx(), IT);
        assert!(items.iter().all(|i| i.command != Command::SetMode(Mode::Edit)), "la modalità attuale non compare");
        assert!(items.iter().all(|i| i.command != Command::Deselect && i.command != Command::RevertAll));
        assert!(items.iter().all(|i| i.command != Command::SetTheme(ThemePreference::System)));
        assert!(items.iter().all(|i| i.command != Command::SetLanguage(LanguagePreference::System)));
        assert!(items.iter().any(|i| i.command == Command::SetLanguage(LanguagePreference::En)));
        assert!(items.iter().any(|i| i.command == Command::GoToLayer(1) && i.title.contains("Navigazione")));
        let with = all_it(&CommandContext { edited: 3, has_selection: true, ..cx() });
        assert!(with.iter().any(|i| i.command == Command::Deselect));
        assert!(with.iter().any(|i| i.command == Command::RevertAll && i.title.contains('3')));
    }

    #[test]
    fn appearance_commands_flip_the_current_value() {
        let off = all(&cx(), IT);
        assert!(off.iter().any(|i| i.command == Command::SetReduceMotion(true)));
        assert!(off.iter().any(|i| i.command == Command::SetSolidGlass(true)));
        let on = all_it(&CommandContext { reduce_motion: true, solid_glass: true, ..cx() });
        assert!(on.iter().any(|i| i.command == Command::SetReduceMotion(false) && i.title.contains("Riattiva")));
        assert!(on.iter().any(|i| i.command == Command::SetSolidGlass(false)));
    }

    #[test]
    fn unavailable_commands_say_why() {
        let items = all_it(&CommandContext { connected: false, flash_blocked: Some("Collega una tastiera"), ..cx() });
        let flash = items.iter().find(|i| i.command == Command::Flash).unwrap();
        assert_eq!(flash.disabled, Some("Collega una tastiera"));
        let add = items.iter().find(|i| i.command == Command::AddLayer).unwrap();
        assert!(!add.enabled());
        let sheet = items.iter().find(|i| i.command == Command::OpenSheet(Sheet::Logs)).unwrap();
        assert!(sheet.enabled());
        let no_draft = all_it(&CommandContext { has_draft: false, ..cx() });
        assert_eq!(no_draft.iter().find(|i| i.command == Command::AddLayer).unwrap().disabled, Some(i18n::text(Text::NoDraft, IT)));
    }

    #[test]
    fn search_ranks_by_relevance() {
        let items = all(&cx(), IT);
        let found = filter(&items, "fla");
        let titles: Vec<&str> = found.iter().map(|i| items[*i].title.as_str()).collect();
        assert_eq!(titles[..2], ["Flasha la tastiera", "Flasha un file…"]);
        // «lib» trova la Libreria prima delle voci che lo contengono solo dentro.
        let lib = filter(&items, "libreria");
        assert!(items[lib[0]].title.contains("Libreria"));
        // Parola chiave senza il nome.
        let kw = filter(&items, "firmware");
        assert!(kw.iter().any(|i| items[*i].command == Command::Flash));
        assert!(filter(&items, "zzzz").is_empty());
        assert_eq!(filter(&items, "  ").len(), items.len());
    }

    #[test]
    fn enabled_items_come_before_disabled_ones_at_equal_relevance() {
        let items = all_it(&CommandContext { flash_blocked: Some("Un flash è già in corso"), ..cx() });
        let found = filter(&items, "fla");
        assert_eq!(items[found[0]].command, Command::FlashFile);
        assert_eq!(items[found[1]].command, Command::Flash);
    }

    #[test]
    fn selection_stays_in_view() {
        assert_eq!(window_start(0, 20, 8), 0);
        assert_eq!(window_start(7, 20, 8), 0);
        assert_eq!(window_start(8, 20, 8), 1);
        assert_eq!(window_start(19, 20, 8), 12);
        assert_eq!(window_start(3, 5, 8), 0);
        assert_eq!(move_selection(0, 5, -1), 0);
        assert_eq!(move_selection(4, 5, 1), 4);
        assert_eq!(move_selection(2, 5, 1), 3);
        assert_eq!(move_selection(0, 0, 1), 0);
    }

    #[test]
    fn items_exist_in_both_languages() {
        let all_on = CommandContext { edited: 2, has_selection: true, library_open: true, theme: ThemePreference::Light, ..cx() };
        for c in [cx(), all_on, CommandContext { connected: false, can_flash_file: false, reduce_motion: true, solid_glass: true, ..cx() }] {
            let (it, en) = (all(&c, Lang::It), all(&c, Lang::En));
            assert_eq!(it.len(), en.len());
            for (a, b) in it.iter().zip(&en) {
                assert_eq!(a.command, b.command);
                assert!(!a.title.is_empty() && !b.title.is_empty());
                assert_eq!(a.disabled.is_some(), b.disabled.is_some());
                if matches!(a.command, Command::OpenSheet(Sheet::Oryx)) || a.title == b.title && matches!(a.command, Command::SetMode(Mode::Live | Mode::Heatmap)) {
                    continue;
                }
                assert_ne!(a.title, b.title, "{:?}", a.command);
            }
        }
        let shift = Shortcut { ctrl: true, shift: true, key: Key::Letter('f') };
        assert_eq!(shift.label(Lang::En), "Ctrl+Shift+F");
        assert_eq!(shift.label(Lang::It), "Ctrl+Maiusc+F");
    }
}
