//! QMK keycode → label and category.
//!
//! This table covers the common keycodes and falls back to a cleaned-up
//! keycode name, so new codes still show something. Labels are estimated.

use crate::layout::KeyAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Letter,
    Modifier,
    Layer,
    Shine,
    Media,
    Mouse,
    Navigation,
    Other,
}

fn strip(code: &str) -> &str {
    code.strip_prefix("KC_").unwrap_or(code)
}

pub fn is_transparent(code: &str) -> bool {
    matches!(code, "KC_TRANSPARENT" | "KC_TRNS" | "_______")
}

pub fn is_no_op(code: &str) -> bool {
    matches!(code, "KC_NO" | "XXXXXXX" | "")
}

pub fn category(code: &str) -> Category {
    let c = strip(code);
    if c.starts_with("RGB_")
        || c.starts_with("RM_")
        || c.starts_with("LED_")
        || c.starts_with("BL_")
        || matches!(c, "TOGGLE_LAYER_COLOR" | "HSV_0_255_255" | "HSV_86_255_128" | "HSV_172_255_255")
    {
        return Category::Shine;
    }
    match c {
        "LSHIFT" | "RSHIFT" | "LSFT" | "RSFT" | "LCTRL" | "RCTRL" | "LCTL" | "RCTL" | "LALT"
        | "RALT" | "LGUI" | "RGUI" | "LCMD" | "RCMD" | "LWIN" | "RWIN" | "HYPR" | "MEH"
        | "LEFT_SHIFT" | "RIGHT_SHIFT" | "LEFT_CTRL" | "RIGHT_CTRL" | "LEFT_ALT" | "RIGHT_ALT" | "LEFT_GUI" | "RIGHT_GUI"
        | "ALL_T" | "MEH_T" => return Category::Modifier,
        _ => {}
    }
    if c.starts_with("OSM") || c.ends_with("_T") && c.len() <= 6 {
        return Category::Modifier;
    }
    if matches!(code, "MO" | "TG" | "TO" | "TT" | "OSL" | "DF" | "LT" | "TO_LAYER") {
        return Category::Layer;
    }
    if c.starts_with("MEDIA_") || c.starts_with("AUDIO_") || c.starts_with("BRIGHTNESS") {
        return Category::Media;
    }
    if c.starts_with("MS_") || c.starts_with("MOUSE") || c.starts_with("WH_") || c.starts_with("BTN") {
        return Category::Mouse;
    }
    if matches!(c, "UP" | "DOWN" | "LEFT" | "RIGHT" | "HOME" | "END" | "PGUP" | "PGDOWN" | "PGDN" | "PAGE_UP" | "PAGE_DOWN") {
        return Category::Navigation;
    }
    if c.len() == 1 && c.chars().all(|ch| ch.is_ascii_alphabetic()) {
        return Category::Letter;
    }
    Category::Other
}

/// US International codes with the character each one types, from QMK's
/// `keymap_us_international.h` (dead keys show their accent).
const US_INTL: &[(&str, &str)] = &[
    ("US_DGRV", "`"),
    ("US_1", "1"),
    ("US_2", "2"),
    ("US_3", "3"),
    ("US_4", "4"),
    ("US_5", "5"),
    ("US_6", "6"),
    ("US_7", "7"),
    ("US_8", "8"),
    ("US_9", "9"),
    ("US_0", "0"),
    ("US_MINS", "-"),
    ("US_EQL", "="),
    ("US_Q", "Q"),
    ("US_W", "W"),
    ("US_E", "E"),
    ("US_R", "R"),
    ("US_T", "T"),
    ("US_Y", "Y"),
    ("US_U", "U"),
    ("US_I", "I"),
    ("US_O", "O"),
    ("US_P", "P"),
    ("US_LBRC", "["),
    ("US_RBRC", "]"),
    ("US_BSLS", "\\"),
    ("US_A", "A"),
    ("US_S", "S"),
    ("US_D", "D"),
    ("US_F", "F"),
    ("US_G", "G"),
    ("US_H", "H"),
    ("US_J", "J"),
    ("US_K", "K"),
    ("US_L", "L"),
    ("US_SCLN", ";"),
    ("US_ACUT", "´"),
    ("US_Z", "Z"),
    ("US_X", "X"),
    ("US_C", "C"),
    ("US_V", "V"),
    ("US_B", "B"),
    ("US_N", "N"),
    ("US_M", "M"),
    ("US_COMM", ","),
    ("US_DOT", "."),
    ("US_SLSH", "/"),
    ("US_DTIL", "~"),
    ("US_EXLM", "!"),
    ("US_AT", "@"),
    ("US_HASH", "#"),
    ("US_DLR", "$"),
    ("US_PERC", "%"),
    ("US_DCIR", "^"),
    ("US_AMPR", "&"),
    ("US_ASTR", "*"),
    ("US_LPRN", "("),
    ("US_RPRN", ")"),
    ("US_UNDS", "_"),
    ("US_PLUS", "+"),
    ("US_LCBR", "{"),
    ("US_RCBR", "}"),
    ("US_PIPE", "|"),
    ("US_COLN", ":"),
    ("US_DIAE", "¨"),
    ("US_LABK", "<"),
    ("US_RABK", ">"),
    ("US_QUES", "?"),
    ("US_IEXL", "¡"),
    ("US_SUP2", "²"),
    ("US_SUP3", "³"),
    ("US_CURR", "¤"),
    ("US_EURO", "€"),
    ("US_QRTR", "¼"),
    ("US_HALF", "½"),
    ("US_TQTR", "¾"),
    ("US_LSQU", "‘"),
    ("US_RSQU", "’"),
    ("US_YEN", "¥"),
    ("US_MUL", "×"),
    ("US_ADIA", "Ä"),
    ("US_ARNG", "Å"),
    ("US_EACU", "É"),
    ("US_REGD", "®"),
    ("US_THRN", "Þ"),
    ("US_UDIA", "Ü"),
    ("US_UACU", "Ú"),
    ("US_IACU", "Í"),
    ("US_OACU", "Ó"),
    ("US_ODIA", "Ö"),
    ("US_LDAQ", "«"),
    ("US_RDAQ", "»"),
    ("US_NOT", "¬"),
    ("US_AACU", "Á"),
    ("US_SS", "ß"),
    ("US_ETH", "Ð"),
    ("US_OSTR", "Ø"),
    ("US_PILC", "¶"),
    ("US_NDAC", "´"),
    ("US_AE", "Æ"),
    ("US_COPY", "©"),
    ("US_NTIL", "Ñ"),
    ("US_MICR", "µ"),
    ("US_CCED", "Ç"),
    ("US_IQUE", "¿"),
    ("US_SUP1", "¹"),
    ("US_PND", "£"),
    ("US_DIV", "÷"),
    ("US_BRKP", "¦"),
    ("US_SECT", "§"),
    ("US_DEG", "°"),
    ("US_NDDR", "¨"),
    ("US_CENT", "¢"),
];

/// Short label for one keycode.
pub fn label(code: &str) -> String {
    if is_transparent(code) || is_no_op(code) {
        return String::new();
    }
    if let Some((_, ch)) = US_INTL.iter().find(|(c, _)| *c == code) {
        return (*ch).to_string();
    }
    let c = strip(code);
    let fixed = match c {
        "SPACE" | "SPC" => "Space",
        "ENTER" | "ENT" => "Enter",
        "ESCAPE" | "ESC" => "Esc",
        "BSPACE" | "BSPC" | "BACKSPACE" => "Bksp",
        "DELETE" | "DEL" => "Del",
        "TAB" => "Tab",
        "CAPSLOCK" | "CAPS" | "CAPS_LOCK" => "Caps",
        "LSHIFT" | "RSHIFT" | "LSFT" | "RSFT" | "LEFT_SHIFT" | "RIGHT_SHIFT" => "Shift",
        "LCTRL" | "RCTRL" | "LCTL" | "RCTL" | "LEFT_CTRL" | "RIGHT_CTRL" => "Ctrl",
        "LALT" | "LEFT_ALT" => "Alt",
        "RALT" | "RIGHT_ALT" => "AltGr",
        "LGUI" | "RGUI" | "LCMD" | "RCMD" | "LWIN" | "RWIN" | "LEFT_GUI" | "RIGHT_GUI" => "Cmd",
        "HYPR" => "Hyper",
        "MEH" => "Meh",
        "UP" => "↑",
        "DOWN" => "↓",
        "LEFT" => "←",
        "RIGHT" => "→",
        "HOME" => "Home",
        "END" => "End",
        "PGUP" | "PAGE_UP" => "PgUp",
        "PGDOWN" | "PGDN" | "PAGE_DOWN" => "PgDn",
        "INSERT" | "INS" => "Ins",
        "PSCREEN" | "PSCR" | "PRINT_SCREEN" => "PrtSc",
        "MINUS" | "MINS" => "-",
        "EQUAL" | "EQL" => "=",
        "LBRACKET" | "LBRC" | "LEFT_BRACKET" => "[",
        "RBRACKET" | "RBRC" | "RIGHT_BRACKET" => "]",
        "BSLASH" | "BSLS" | "BACKSLASH" => "\\",
        "SCOLON" | "SCLN" | "SEMICOLON" => ";",
        "QUOTE" | "QUOT" => "'",
        "GRAVE" | "GRV" => "`",
        "COMMA" | "COMM" => ",",
        "DOT" => ".",
        "SLASH" | "SLSH" => "/",
        "EXLM" => "!",
        "AT" => "@",
        "HASH" => "#",
        "DLR" => "$",
        "PERC" => "%",
        "CIRC" => "^",
        "AMPR" => "&",
        "ASTR" => "*",
        "LPRN" => "(",
        "RPRN" => ")",
        "UNDS" => "_",
        "PLUS" => "+",
        "LCBR" => "{",
        "RCBR" => "}",
        "PIPE" => "|",
        "COLN" => ":",
        "DQUO" | "DQT" => "\"",
        "TILD" => "~",
        "LABK" | "LT" => "<",
        "RABK" | "GT" => ">",
        "QUES" => "?",
        "ASTERISK" => "*",
        "AUDIO_VOL_UP" | "VOLU" => "Vol+",
        "AUDIO_VOL_DOWN" | "VOLD" => "Vol-",
        "AUDIO_MUTE" | "MUTE" => "Mute",
        "MEDIA_PLAY_PAUSE" | "MPLY" => "Play",
        "MEDIA_NEXT_TRACK" | "MNXT" => "Next",
        "MEDIA_PREV_TRACK" | "MPRV" => "Prev",
        "MEDIA_STOP" | "MSTP" => "Stop",
        "BRIGHTNESS_UP" => "Bri+",
        "BRIGHTNESS_DOWN" => "Bri-",
        "MS_UP" | "MS_U" => "Ms↑",
        "MS_DOWN" | "MS_D" => "Ms↓",
        "MS_LEFT" | "MS_L" => "Ms←",
        "MS_RIGHT" | "MS_R" => "Ms→",
        "MS_BTN1" | "BTN1" => "Click",
        "MS_BTN2" | "BTN2" => "RClick",
        "MS_BTN3" | "BTN3" => "MClick",
        "MS_WH_UP" | "WH_U" => "Wh↑",
        "MS_WH_DOWN" | "WH_D" => "Wh↓",
        "RGB_TOG" => "RGB",
        "RGB_MOD" => "Anim",
        "RGB_VAI" => "Bri+",
        "RGB_VAD" => "Bri-",
        "RGB_HUI" => "Hue+",
        "RGB_HUD" => "Hue-",
        "RGB_SAI" => "Sat+",
        "RGB_SAD" => "Sat-",
        "RGB_SPI" => "Spd+",
        "RGB_SPD" => "Spd-",
        "TOGGLE_LAYER_COLOR" => "Colors",
        "QK_BOOT" | "RESET" => "Reset",
        "LED_LEVEL" => "LED",
        "FORGE_OVERLAY" => "Overlay",
        "RETURN" => "Enter",
        "NONUS_BACKSLASH" | "NUBS" => "\\",
        "NONUS_HASH" | "NUHS" => "#",
        "PAUSE" | "PAUS" | "BRK" => "Pause",
        "NUM_LOCK" | "NUM" | "NUMLOCK" => "NumLk",
        "SCROLL_LOCK" | "SCRL" => "ScrLk",
        "APPLICATION" | "APP" | "MENU" => "Menu",
        "UNDO" => "Undo",
        "CUT" => "Cut",
        "COPY" => "Copy",
        "PASTE" | "PSTE" => "Paste",
        "FIND" => "Find",
        "AGAIN" | "AGIN" => "Redo",
        "HELP" => "Help",
        "SELECT" | "SLCT" => "Select",
        "STOP" => "Stop",
        "EXECUTE" | "EXEC" => "Exec",
        "CANCEL" | "CNCL" => "Cancel",
        "CLEAR" | "CLR" => "Clear",
        "SYSTEM_SLEEP" | "SLEP" => "Sleep",
        "SYSTEM_POWER" | "PWR" | "KB_POWER" => "Power",
        "SYSTEM_WAKE" | "WAKE" => "Wake",
        "SYSTEM_REQUEST" | "SYRQ" => "SysRq",
        "KB_MUTE" => "Mute",
        "KB_VOLUME_UP" => "Vol+",
        "KB_VOLUME_DOWN" => "Vol-",
        "MEDIA_EJECT" | "EJCT" => "Eject",
        "MEDIA_FAST_FORWARD" | "MFFD" => "FFwd",
        "MEDIA_REWIND" | "MRWD" => "Rew",
        "MEDIA_SELECT" | "MSEL" => "Player",
        "CALCULATOR" | "CALC" => "Calc",
        "MAIL" => "Mail",
        "MY_COMPUTER" | "MYCM" => "Files",
        "CONTROL_PANEL" | "CPNL" => "Settings",
        "ASSISTANT" | "ASST" => "Assist",
        "MISSION_CONTROL" | "MCTL" => "Mission",
        "LAUNCHPAD" | "LPAD" => "Launchpad",
        "WWW_SEARCH" | "WSCH" => "Search",
        "WWW_HOME" | "WHOM" => "Web Home",
        "WWW_BACK" | "WBAK" => "Web ←",
        "WWW_FORWARD" | "WFWD" => "Web →",
        "WWW_STOP" | "WSTP" => "Web Stop",
        "WWW_REFRESH" | "WREF" => "Reload",
        "WWW_FAVORITES" | "WFAV" => "Favorites",
        "LOCKING_CAPS_LOCK" | "LCAP" => "Caps",
        "LOCKING_NUM_LOCK" | "LNUM" => "NumLk",
        "LOCKING_SCROLL_LOCK" | "LSCR" => "ScrLk",
        "MS_BTN4" | "BTN4" | "QK_MOUSE_BUTTON_4" => "Btn4",
        "MS_BTN5" | "BTN5" | "QK_MOUSE_BUTTON_5" => "Btn5",
        "MS_BTN6" | "BTN6" | "QK_MOUSE_BUTTON_6" => "Btn6",
        "MS_BTN7" | "BTN7" | "QK_MOUSE_BUTTON_7" => "Btn7",
        "MS_BTN8" | "BTN8" | "QK_MOUSE_BUTTON_8" => "Btn8",
        "QK_MOUSE_BUTTON_1" => "Click",
        "QK_MOUSE_BUTTON_2" => "RClick",
        "QK_MOUSE_BUTTON_3" => "MClick",
        "QK_MOUSE_CURSOR_UP" => "Ms↑",
        "QK_MOUSE_CURSOR_DOWN" => "Ms↓",
        "QK_MOUSE_CURSOR_LEFT" => "Ms←",
        "QK_MOUSE_CURSOR_RIGHT" => "Ms→",
        "QK_MOUSE_WHEEL_UP" => "Wh↑",
        "QK_MOUSE_WHEEL_DOWN" => "Wh↓",
        "MS_WH_LEFT" | "WH_L" | "QK_MOUSE_WHEEL_LEFT" => "Wh←",
        "MS_WH_RIGHT" | "WH_R" | "QK_MOUSE_WHEEL_RIGHT" => "Wh→",
        "MS_ACCEL0" | "ACL0" | "QK_MOUSE_ACCELERATION_0" => "Acc0",
        "MS_ACCEL1" | "ACL1" | "QK_MOUSE_ACCELERATION_1" => "Acc1",
        "MS_ACCEL2" | "ACL2" | "QK_MOUSE_ACCELERATION_2" => "Acc2",
        "MS_JIGGLER_TOGGLE" => "Jiggler",
        "DRAG_SCROLL" => "Drag Scroll",
        "NAVIGATOR_TURBO" => "Turbo",
        "NAVIGATOR_AIM" => "Aim",
        "NAVIGATOR_INC_CPI" => "CPI+",
        "NAVIGATOR_DEC_CPI" => "CPI-",
        "MAC_LOCK" | "QK_LOCK" => "Lock",
        "QK_LLCK" | "QK_LAYER_LOCK" => "Layer Lock",
        "QK_BOOTLOADER" | "QK_MAKE" => "Reset",
        "QK_REBOOT" | "QK_RBT" => "Reboot",
        "QK_CLEAR_EEPROM" | "EE_CLR" => "Clear EE",
        "QK_CAPS_WORD_TOGGLE" | "CW_TOGG" => "Caps Word",
        "QK_REPEAT_KEY" | "QK_REP" => "Repeat",
        "QK_ALT_REPEAT_KEY" | "QK_AREP" => "Alt Repeat",
        "QK_LEADER" | "QK_LEAD" => "Leader",
        "QK_GRAVE_ESCAPE" | "QK_GESC" => "Esc `",
        "QK_DEBUG_TOGGLE" | "DB_TOGG" => "Debug",
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.to_string();
    }
    if let Some(n) = c.strip_prefix('F') {
        if !n.is_empty() && n.chars().all(|ch| ch.is_ascii_digit()) {
            return c.to_string();
        }
    }
    if let Some(n) = c.strip_prefix("KP_") {
        return format!("Num {}", label(n));
    }
    if c.len() == 1 {
        return c.to_uppercase();
    }
    // Fallback: a readable version of the code ("QK_AUTO_SHIFT_ON" -> "Auto Shift On").
    let c = c.strip_prefix("QK_").unwrap_or(c);
    c.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let lower = w.to_lowercase();
            let mut chars = lower.chars();
            chars.next().map(|f| f.to_uppercase().chain(chars).collect::<String>()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A group of keycodes for the key picker.
pub struct KeycodeGroup {
    pub name: &'static str,
    pub codes: &'static [&'static str],
}

/// Keycodes offered when editing a key, grouped like Oryx's picker.
/// Layer keys (MO, TG, TO, OSL, TT) are offered separately with a layer number.
pub fn catalog() -> &'static [KeycodeGroup] {
    &[
        KeycodeGroup {
            name: "Letters",
            codes: &[
                "KC_A", "KC_B", "KC_C", "KC_D", "KC_E", "KC_F", "KC_G", "KC_H", "KC_I", "KC_J", "KC_K",
                "KC_L", "KC_M", "KC_N", "KC_O", "KC_P", "KC_Q", "KC_R", "KC_S", "KC_T", "KC_U", "KC_V",
                "KC_W", "KC_X", "KC_Y", "KC_Z",
            ],
        },
        KeycodeGroup {
            name: "Numbers",
            codes: &["KC_1", "KC_2", "KC_3", "KC_4", "KC_5", "KC_6", "KC_7", "KC_8", "KC_9", "KC_0"],
        },
        KeycodeGroup {
            name: "Symbols",
            codes: &[
                "KC_MINUS", "KC_EQUAL", "KC_LBRC", "KC_RBRC", "KC_BSLS", "KC_SCLN",
                "KC_QUOTE", "KC_GRAVE", "KC_COMMA", "KC_DOT", "KC_SLASH", "KC_EXLM", "KC_AT",
                "KC_HASH", "KC_DLR", "KC_PERC", "KC_CIRC", "KC_AMPR", "KC_ASTR", "KC_LPRN", "KC_RPRN",
                "KC_UNDS", "KC_PLUS", "KC_LCBR", "KC_RCBR", "KC_PIPE", "KC_COLN", "KC_DQUO",
                "KC_TILD", "KC_LABK", "KC_RABK", "KC_QUES",
            ],
        },
        KeycodeGroup {
            name: "Basic",
            codes: &[
                "KC_SPACE", "KC_ENTER", "KC_ESCAPE", "KC_TAB", "KC_BSPC", "KC_DELETE",
                "KC_CAPS", "KC_INSERT", "KC_PSCR",
            ],
        },
        KeycodeGroup {
            name: "Modifiers",
            codes: &[
                "KC_LEFT_SHIFT", "KC_RIGHT_SHIFT", "KC_LEFT_CTRL", "KC_RIGHT_CTRL", "KC_LEFT_ALT", "KC_RIGHT_ALT", "KC_LEFT_GUI",
                "KC_RIGHT_GUI",
            ],
        },
        KeycodeGroup {
            name: "Navigation",
            codes: &[
                "KC_LEFT", "KC_DOWN", "KC_UP", "KC_RIGHT", "KC_HOME", "KC_END", "KC_PAGE_UP",
                "KC_PGDN",
            ],
        },
        KeycodeGroup {
            name: "Function",
            codes: &[
                "KC_F1", "KC_F2", "KC_F3", "KC_F4", "KC_F5", "KC_F6", "KC_F7", "KC_F8", "KC_F9",
                "KC_F10", "KC_F11", "KC_F12",
            ],
        },
        KeycodeGroup {
            name: "Media",
            codes: &[
                "KC_AUDIO_VOL_UP", "KC_AUDIO_VOL_DOWN", "KC_AUDIO_MUTE", "KC_MEDIA_PLAY_PAUSE",
                "KC_MEDIA_NEXT_TRACK", "KC_MEDIA_PREV_TRACK", "KC_BRIGHTNESS_UP", "KC_BRIGHTNESS_DOWN",
            ],
        },
        KeycodeGroup {
            name: "Lighting",
            codes: &["RGB_TOG", "RGB_MOD", "RGB_VAI", "RGB_VAD", "RGB_HUI", "RGB_HUD"],
        },
        KeycodeGroup { name: "Overlay", codes: &["FORGE_OVERLAY"] },
    ]
}

/// Layer keycodes offered with a target layer.
pub const LAYER_CODES: [(&str, &str); 5] = [
    ("MO", "Hold for layer"),
    ("TG", "Toggle layer"),
    ("TO", "Go to layer"),
    ("OSL", "One-shot layer"),
    ("TT", "Tap-toggle layer"),
];

/// Label for a whole action: layer keys, modifiers and descriptions included.
pub fn action_label(action: &KeyAction) -> String {
    if let Some(d) = action.description.as_ref().filter(|d| !d.is_empty()) {
        return d.clone();
    }
    if let Some(m) = &action.macro_ {
        let name = m.name.as_deref().map(str::trim).filter(|n| !n.is_empty());
        return name.unwrap_or("Macro").to_string();
    }
    if let Some(layer) = action.layer {
        let kind = match action.code.as_str() {
            "MO" => "MO",
            "TG" => "TG",
            "TO" => "TO",
            "TT" => "TT",
            "OSL" => "OSL",
            "DF" => "DF",
            _ => "Layer",
        };
        return format!("{kind} {layer}");
    }
    let mut out = String::new();
    for m in action.modifiers.iter() {
        out.push_str(m.symbol());
    }
    out.push_str(&label(&action.code));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_labels() {
        assert_eq!(label("KC_A"), "A");
        assert_eq!(label("KC_SPACE"), "Space");
        assert_eq!(label("KC_F12"), "F12");
        assert_eq!(label("KC_TRANSPARENT"), "");
        assert_eq!(label("KC_SCLN"), ";");
        assert_eq!(label("FORGE_OVERLAY"), "Overlay");
    }

    #[test]
    fn us_international_codes_show_their_character() {
        assert_eq!(label("US_IEXL"), "¡");
        assert_eq!(label("US_IQUE"), "¿");
        assert_eq!(label("US_LDAQ"), "«");
        assert_eq!(label("US_RDAQ"), "»");
        assert_eq!(label("US_EACU"), "É");
        assert_eq!(label("US_BSLS"), "\\");
        assert_eq!(label("US_DGRV"), "`");
        assert_eq!(label("US_HALF"), "½");
    }

    #[test]
    fn other_codes_have_readable_names() {
        assert_eq!(label("KC_SYSTEM_SLEEP"), "Sleep");
        assert_eq!(label("NAVIGATOR_INC_CPI"), "CPI+");
        assert_eq!(label("QK_LLCK"), "Layer Lock");
        assert_eq!(label("QK_AUTO_SHIFT_TOGGLE"), "Auto Shift Toggle");
    }

    #[test]
    fn layer_action_label() {
        let a = KeyAction { code: "MO".into(), layer: Some(2), ..Default::default() };
        assert_eq!(action_label(&a), "MO 2");
    }
}
