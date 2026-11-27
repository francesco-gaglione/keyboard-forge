//! Adattatore egui: corrispondenza tra i tasti di egui e i codici del catalogo (ascolto del selettore).

use eframe::egui::Key;

/// Il codice del catalogo che corrisponde a un tasto di egui. `None` per i
/// tasti che il catalogo non ha o che egui non distingue (tastierino numerico,
/// Fn, tasti oltre F12, scorciatoie del browser, Copia/Taglia/Incolla...).
pub fn key_to_code(key: Key) -> Option<&'static str> {
    use Key::*;
    Some(match key {
        A => "KC_A", B => "KC_B", C => "KC_C", D => "KC_D", E => "KC_E", F => "KC_F", G => "KC_G",
        H => "KC_H", I => "KC_I", J => "KC_J", K => "KC_K", L => "KC_L", M => "KC_M", N => "KC_N",
        O => "KC_O", P => "KC_P", Q => "KC_Q", R => "KC_R", S => "KC_S", T => "KC_T", U => "KC_U",
        V => "KC_V", W => "KC_W", X => "KC_X", Y => "KC_Y", Z => "KC_Z",
        Num0 => "KC_0", Num1 => "KC_1", Num2 => "KC_2", Num3 => "KC_3", Num4 => "KC_4",
        Num5 => "KC_5", Num6 => "KC_6", Num7 => "KC_7", Num8 => "KC_8", Num9 => "KC_9",
        F1 => "KC_F1", F2 => "KC_F2", F3 => "KC_F3", F4 => "KC_F4", F5 => "KC_F5", F6 => "KC_F6",
        F7 => "KC_F7", F8 => "KC_F8", F9 => "KC_F9", F10 => "KC_F10", F11 => "KC_F11", F12 => "KC_F12",
        ArrowLeft => "KC_LEFT", ArrowDown => "KC_DOWN", ArrowUp => "KC_UP", ArrowRight => "KC_RIGHT",
        Home => "KC_HOME", End => "KC_END", PageUp => "KC_PAGE_UP", PageDown => "KC_PGDN",
        Enter => "KC_ENTER", Escape => "KC_ESCAPE", Tab => "KC_TAB", Space => "KC_SPACE",
        Backspace => "KC_BSPC", Delete => "KC_DELETE", Insert => "KC_INSERT",
        CapsLock => "KC_CAPS", PrintScreen => "KC_PSCR",
        Minus => "KC_MINUS", Equals => "KC_EQUAL", OpenBracket => "KC_LBRC",
        CloseBracket => "KC_RBRC", Backslash => "KC_BSLS", Semicolon => "KC_SCLN",
        Quote => "KC_QUOTE", Backtick => "KC_GRAVE", Comma => "KC_COMMA", Period => "KC_DOT",
        Slash => "KC_SLASH", Colon => "KC_COLN", Pipe => "KC_PIPE", Questionmark => "KC_QUES",
        Exclamationmark => "KC_EXLM", Plus => "KC_PLUS", OpenCurlyBracket => "KC_LCBR",
        CloseCurlyBracket => "KC_RCBR",
        ShiftLeft => "KC_LEFT_SHIFT", ShiftRight => "KC_RIGHT_SHIFT", ControlLeft => "KC_LEFT_CTRL",
        ControlRight => "KC_RIGHT_CTRL", AltLeft => "KC_LEFT_ALT", AltRight => "KC_RIGHT_ALT",
        SuperLeft => "KC_LEFT_GUI", SuperRight => "KC_RIGHT_GUI",
        AudioVolumeUp => "KC_AUDIO_VOL_UP", AudioVolumeDown => "KC_AUDIO_VOL_DOWN",
        AudioVolumeMute => "KC_AUDIO_MUTE", MediaPlayPause => "KC_MEDIA_PLAY_PAUSE",
        MediaTrackNext => "KC_MEDIA_NEXT_TRACK", MediaTrackPrevious => "KC_MEDIA_PREV_TRACK",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyboard_forge_presentation::picker_logic::group_of;

    #[test]
    fn mapped_keys_are_in_the_catalog() {
        let mut n = 0;
        for key in Key::ALL {
            if let Some(code) = key_to_code(*key) {
                n += 1;
                assert!(group_of(code).is_some(), "{code} manca dal catalogo");
            }
        }
        assert!(n > 80, "{n} tasti mappati");
    }

    #[test]
    fn common_keys_map_to_their_codes() {
        let expected = [
            (Key::A, "KC_A"), (Key::Z, "KC_Z"), (Key::Num0, "KC_0"), (Key::Num7, "KC_7"),
            (Key::F1, "KC_F1"), (Key::F12, "KC_F12"), (Key::ArrowUp, "KC_UP"),
            (Key::ArrowLeft, "KC_LEFT"), (Key::Enter, "KC_ENTER"), (Key::Escape, "KC_ESCAPE"),
            (Key::Tab, "KC_TAB"), (Key::Space, "KC_SPACE"), (Key::Backspace, "KC_BSPC"),
            (Key::Delete, "KC_DELETE"), (Key::ShiftLeft, "KC_LEFT_SHIFT"), (Key::SuperRight, "KC_RIGHT_GUI"),
        ];
        for (key, code) in expected {
            assert_eq!(key_to_code(key), Some(code), "{key:?}");
        }
    }

    #[test]
    fn keys_without_a_catalog_code_stay_unmapped() {
        for key in [Key::F13, Key::Copy, Key::Paste, Key::Fn, Key::NumLock, Key::BrowserBack, Key::Menu] {
            assert_eq!(key_to_code(key), None, "{key:?}");
        }
    }
}
