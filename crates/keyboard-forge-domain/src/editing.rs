//! Editing a layout inside Forge (layouts are otherwise
//! only edited on the Oryx website).
//!
//! Edits go to a *draft*: a copy of the layout the keyboard runs. The draft
//! can be turned into QMK sources (see `qmk_source::generate`) to build firmware.

use crate::layout::{FirmwareConfig, Key, KeyAction, Layout, Macro, MacroStep, Modifier};
use crate::model::KeyboardModel;

/// Something you can put on a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyChoice {
    /// A plain keycode such as `KC_A`.
    Code(String),
    /// A layer key (`MO`, `TG`, `TO`, `OSL`, `TT`, `DF`) to a layer.
    Layer { code: String, layer: usize },
    /// Falls through to the layer below.
    Transparent,
    /// Does nothing.
    None,
}

impl KeyChoice {
    pub fn to_action(&self) -> Option<KeyAction> {
        match self {
            KeyChoice::Code(c) => Some(KeyAction { code: c.clone(), ..Default::default() }),
            KeyChoice::Layer { code, layer } => {
                Some(KeyAction { code: code.clone(), layer: Some(*layer), ..Default::default() })
            }
            KeyChoice::Transparent => Some(KeyAction { code: "KC_TRANSPARENT".into(), ..Default::default() }),
            KeyChoice::None => None,
        }
    }
}

/// One change to a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyEdit {
    SetTap(KeyChoice),
    /// What the key does when held (`None` removes the hold action).
    SetHold(Option<KeyChoice>),
    /// Modifiers held with the tap code (`LCTL(KC_C)`); ignored on layer keys.
    SetTapModifiers(Vec<Modifier>),
    SetLabel(Option<String>),
    /// What a double tap does (`None` removes it). With this or `SetTapHold`
    /// the key becomes a tap dance.
    SetDoubleTap(Option<KeyChoice>),
    /// What tapping and then holding does (`None` removes it).
    SetTapHold(Option<KeyChoice>),
    /// How long, in ms, a press counts as a tap on this key (`None`: the
    /// keyboard's default). Needs the layout's per-key tapping term option.
    SetTappingTerm(Option<u32>),
    /// Make the key a macro (`None` turns a macro key back into a transparent
    /// one). A macro key has no hold action.
    SetMacro(Option<Macro>),
    /// The key's LED colour (`None`: the layer's colour). Anything that
    /// isn't `#rrggbb` or `#rgb` (see `normalize_color`) changes nothing.
    SetColor(Option<String>),
}

/// `#rrggbb` (lowercase) for `#rrggbb` or `#rgb` in any case, with spaces
/// around; `None` for anything else.
pub fn normalize_color(text: &str) -> Option<String> {
    let t = text.trim().to_ascii_lowercase();
    crate::qmk_source::hex_to_hsv(&t).ok()?;
    let d = &t[1..];
    Some(if d.len() == 3 {
        let mut out = String::from("#");
        for c in d.chars() {
            out.push(c);
            out.push(c);
        }
        out
    } else {
        t
    })
}

/// Longest RGB timeout, in minutes (0 = never).
pub const RGB_TIMEOUT_MAX: u32 = 60;
/// Range of the RGB brightness step.
pub const RGB_BRI_STEP_RANGE: (u32, u32) = (1, 255);
/// Range of the auto shift timeout, in ms.
pub const AUTOSHIFT_TIMEOUT_RANGE: (u32, u32) = (100, 500);

impl FirmwareConfig {
    /// The settings with the numeric ones brought into their limits.
    pub fn clamped(mut self) -> Self {
        self.rgb_timeout = self.rgb_timeout.min(RGB_TIMEOUT_MAX);
        self.rgb_bri_step = self.rgb_bri_step.clamp(RGB_BRI_STEP_RANGE.0, RGB_BRI_STEP_RANGE.1);
        self.autoshift_timeout = self.autoshift_timeout.clamp(AUTOSHIFT_TIMEOUT_RANGE.0, AUTOSHIFT_TIMEOUT_RANGE.1);
        self
    }
}

/// Shortest and longest per-key tapping term offered, in ms.
pub const TAPPING_TERM_RANGE: (u32, u32) = (50, 1000);

/// Pause after each step of a macro typed as text, in ms.
const TYPED_DELAY_MS: u32 = 10;

/// The macro steps that type `text` on a US layout, or the first character
/// that has no key.
pub fn text_to_steps(text: &str) -> Result<Vec<MacroStep>, char> {
    const PLAIN: &[(char, &str)] = &[
        (' ', "KC_SPACE"), ('-', "KC_MINUS"), ('=', "KC_EQUAL"), ('[', "KC_LBRC"), (']', "KC_RBRC"),
        ('\\', "KC_BSLS"), (';', "KC_SCLN"), ('\'', "KC_QUOTE"), ('`', "KC_GRAVE"), (',', "KC_COMMA"),
        ('.', "KC_DOT"), ('/', "KC_SLASH"), ('\n', "KC_ENTER"), ('\t', "KC_TAB"),
    ];
    const SHIFTED: &[(char, &str)] = &[
        ('!', "KC_1"), ('@', "KC_2"), ('#', "KC_3"), ('$', "KC_4"), ('%', "KC_5"), ('^', "KC_6"), ('&', "KC_7"),
        ('*', "KC_8"), ('(', "KC_9"), (')', "KC_0"), ('_', "KC_MINUS"), ('+', "KC_EQUAL"), ('{', "KC_LBRC"),
        ('}', "KC_RBRC"), ('|', "KC_BSLS"), (':', "KC_SCLN"), ('"', "KC_QUOTE"), ('~', "KC_GRAVE"),
        ('<', "KC_COMMA"), ('>', "KC_DOT"), ('?', "KC_SLASH"),
    ];
    let find = |table: &[(char, &'static str)], c: char| table.iter().find(|(k, _)| *k == c).map(|(_, code)| code.to_string());
    text.chars()
        .map(|c| {
            let (code, shift) = if c.is_ascii_alphanumeric() {
                (format!("KC_{}", c.to_ascii_uppercase()), c.is_ascii_uppercase())
            } else if let Some(code) = find(PLAIN, c) {
                (code, false)
            } else {
                (find(SHIFTED, c).ok_or(c)?, true)
            };
            let modifiers = if shift { vec![Modifier::LeftShift] } else { vec![] };
            Ok(MacroStep { code, modifiers, delay_ms: TYPED_DELAY_MS })
        })
        .collect()
}

/// Whether the tap action can carry modifiers: a plain code, not a layer
/// key, a macro, the overlay action, transparent or nothing.
pub fn takes_modifiers(action: &KeyAction) -> bool {
    action.layer.is_none()
        && action.macro_.is_none()
        && action.code != crate::qmk_source::OVERLAY_CODE
        && !crate::keycodes::is_transparent(&action.code)
        && !crate::keycodes::is_no_op(&action.code)
}

/// Apply an edit to one key.
pub fn apply(key: &mut Key, edit: &KeyEdit) {
    match edit {
        KeyEdit::SetTap(choice) => {
            // A new plain code keeps the modifiers of the one it replaces.
            let kept = key.tap.as_ref().filter(|a| takes_modifiers(a)).map(|a| a.modifiers.clone());
            key.tap = choice.to_action();
            if let (Some(mods), Some(tap)) = (kept, key.tap.as_mut().filter(|a| takes_modifiers(a))) {
                tap.modifiers = mods;
            }
            if matches!(choice, KeyChoice::None | KeyChoice::Transparent) {
                key.hold = None;
                key.double_tap = None;
                key.tap_hold = None;
                key.custom_label = None;
            }
        }
        KeyEdit::SetHold(choice) => key.hold = choice.as_ref().and_then(KeyChoice::to_action),
        KeyEdit::SetTapModifiers(mods) => {
            if let Some(tap) = key.tap.as_mut().filter(|a| takes_modifiers(a)) {
                tap.modifiers = Modifier::ALL.into_iter().filter(|m| mods.contains(m)).collect();
            }
        }
        KeyEdit::SetDoubleTap(choice) => key.double_tap = choice.as_ref().and_then(KeyChoice::to_action),
        KeyEdit::SetTapHold(choice) => key.tap_hold = choice.as_ref().and_then(KeyChoice::to_action),
        KeyEdit::SetTappingTerm(term) => key.tapping_term = term.map(|t| t.clamp(TAPPING_TERM_RANGE.0, TAPPING_TERM_RANGE.1)),
        KeyEdit::SetMacro(m) => {
            let macro_ = m.clone();
            *key = Key {
                tap: Some(KeyAction { code: "KC_TRANSPARENT".into(), macro_, ..Default::default() }),
                custom_label: key.custom_label.take(),
                glow_color: key.glow_color.take(),
                ..Default::default()
            };
        }
        KeyEdit::SetColor(color) => match color {
            None => key.glow_color = None,
            Some(text) => {
                if let Some(c) = normalize_color(text) {
                    key.glow_color = Some(c);
                }
            }
        },
        KeyEdit::SetLabel(label) => {
            key.custom_label = label.as_ref().map(|l| l.trim().to_string()).filter(|l| !l.is_empty())
        }
    }
}

/// Keys whose content differs between the keyboard's layout and the draft.
pub fn changed_keys(original: &Layout, draft: &Layout) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (l, layer) in draft.revision.layers.iter().enumerate() {
        // Layers the keyboard doesn't have are counted as settings, not as keys.
        if original.layer(l).is_none() {
            continue;
        }
        for (i, key) in layer.keys.iter().enumerate() {
            let before = original.layer(l).and_then(|o| o.keys.get(i));
            if before != Some(key) {
                out.push((l, i));
            }
        }
    }
    out
}

/// How many combos differ between the keyboard's layout and the draft: those at the
/// same position that changed, plus every one added or removed at the end.
pub fn changed_combos(original: &Layout, draft: &Layout) -> usize {
    let (o, d) = (&original.revision.combos, &draft.revision.combos);
    let same = o.iter().zip(d).filter(|(a, b)| a == b).count();
    o.len().max(d.len()) - same
}

/// Unflashed changes by kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChangeCounts {
    pub keys: usize,
    pub combos: usize,
    /// Layers with another colour or title, plus layers added or removed.
    pub layers: usize,
    /// One if the firmware config changed.
    pub settings: usize,
}

impl ChangeCounts {
    pub fn total(&self) -> usize {
        self.keys + self.combos + self.layers + self.settings
    }
}

/// Changes between the keyboard's layout and the draft, by kind.
pub fn change_counts(original: &Layout, draft: &Layout) -> ChangeCounts {
    let layers = draft
        .revision
        .layers
        .iter()
        .enumerate()
        .filter(|(i, l)| original.layer(*i).is_some_and(|o| o.color != l.color || o.title != l.title))
        .count()
        + original.layer_count().abs_diff(draft.layer_count());
    ChangeCounts {
        keys: changed_keys(original, draft).len(),
        combos: changed_combos(original, draft),
        layers,
        settings: usize::from(original.revision.config != draft.revision.config),
    }
}

/// Settings that differ between the keyboard's layout and the draft: every layer
/// whose colour or title changed, one per layer added or removed, plus one if the
/// firmware config changed.
pub fn changed_settings(original: &Layout, draft: &Layout) -> usize {
    let c = change_counts(original, draft);
    c.layers + c.settings
}

/// Oryx key index for each position of the QMK `LAYOUT(...)` macro, or `None`
/// when export isn't supported for this board yet.
///
/// Voyager: Oryx lists the left half (24 keys, 6 per row), the 2 left thumb
/// keys, the right half (24), then the 2 right thumb keys; QMK's `LAYOUT`
/// goes row by row across both halves and ends with the 4 thumb keys
/// (estimated from QMK's `zsa/voyager` keyboard definition).
pub fn qmk_order(model: KeyboardModel) -> Option<Vec<usize>> {
    match model {
        KeyboardModel::Voyager => {
            let mut order = Vec::with_capacity(52);
            for row in 0..4 {
                order.extend(row * 6..row * 6 + 6);
                order.extend(26 + row * 6..26 + row * 6 + 6);
            }
            order.extend([24, 25, 50, 51]);
            Some(order)
        }
        _ => None,
    }
}

/// QMK keyboard name for `qmk compile`.
pub fn qmk_keyboard(model: KeyboardModel) -> Option<&'static str> {
    match model {
        KeyboardModel::Voyager => Some("zsa/voyager"),
        KeyboardModel::Moonlander => Some("zsa/moonlander"),
        KeyboardModel::PlanckEz => Some("zsa/planck_ez/base"),
        KeyboardModel::ErgodoxEz => Some("zsa/ergodox_ez/base"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(code: &str) -> Key {
        Key { tap: Some(KeyAction { code: code.into(), ..Default::default() }), ..Default::default() }
    }

    #[test]
    fn edits_keys() {
        let mut key = k("KC_A");
        apply(&mut key, &KeyEdit::SetHold(Some(KeyChoice::Code("KC_LEFT_CTRL".into()))));
        assert_eq!(key.hold.as_ref().unwrap().code, "KC_LEFT_CTRL");
        apply(&mut key, &KeyEdit::SetHold(Some(KeyChoice::Layer { code: "MO".into(), layer: 2 })));
        assert_eq!(key.hold.as_ref().unwrap().layer, Some(2));
        apply(&mut key, &KeyEdit::SetTap(KeyChoice::Transparent));
        assert_eq!(key.tap.as_ref().unwrap().code, "KC_TRANSPARENT");
        assert!(key.hold.is_none());
        apply(&mut key, &KeyEdit::SetTap(KeyChoice::Layer { code: "TG".into(), layer: 1 }));
        let tap = key.tap.as_ref().unwrap();
        assert_eq!((tap.code.as_str(), tap.layer), ("TG", Some(1)));
    }

    #[test]
    fn tap_modifiers_are_ordered_kept_and_only_on_plain_codes() {
        let mut key = k("KC_C");
        apply(&mut key, &KeyEdit::SetTapModifiers(vec![Modifier::LeftAlt, Modifier::LeftCtrl]));
        assert_eq!(key.tap.as_ref().unwrap().modifiers, vec![Modifier::LeftCtrl, Modifier::LeftAlt]);
        apply(&mut key, &KeyEdit::SetTap(KeyChoice::Code("KC_V".into())));
        assert_eq!(key.tap.as_ref().unwrap().modifiers.len(), 2, "kept on a new code");
        apply(&mut key, &KeyEdit::SetTap(KeyChoice::Layer { code: "TG".into(), layer: 1 }));
        assert!(key.tap.as_ref().unwrap().modifiers.is_empty());
        apply(&mut key, &KeyEdit::SetTapModifiers(vec![Modifier::LeftCtrl]));
        assert!(key.tap.as_ref().unwrap().modifiers.is_empty(), "ignored on a layer key");
    }

    #[test]
    fn overlay_takes_no_modifiers() {
        let mut key = k("KC_C");
        apply(&mut key, &KeyEdit::SetTapModifiers(vec![Modifier::LeftCtrl]));
        apply(&mut key, &KeyEdit::SetTap(KeyChoice::Code("FORGE_OVERLAY".into())));
        assert!(key.tap.as_ref().unwrap().modifiers.is_empty());
        apply(&mut key, &KeyEdit::SetTapModifiers(vec![Modifier::LeftCtrl]));
        assert!(key.tap.as_ref().unwrap().modifiers.is_empty());
        assert_eq!(crate::qmk_source::key_problem(&key), None);
    }

    #[test]
    fn text_becomes_macro_steps() {
        let steps = text_to_steps("aB 1?").unwrap();
        let got: Vec<(&str, bool)> = steps.iter().map(|s| (s.code.as_str(), !s.modifiers.is_empty())).collect();
        assert_eq!(got, [("KC_A", false), ("KC_B", true), ("KC_SPACE", false), ("KC_1", false), ("KC_SLASH", true)]);
        assert_eq!(text_to_steps("caffè"), Err('è'));
        for s in text_to_steps("az09 -=[]\\;'`,./\n\t!@#$%^&*()_+{}|:\"~<>?").unwrap() {
            assert!(crate::qmk_source::is_macro_step(&s.code), "{}", s.code);
        }
    }

    #[test]
    fn a_macro_replaces_the_key_and_drops_the_hold() {
        let mut key = k("KC_A");
        apply(&mut key, &KeyEdit::SetHold(Some(KeyChoice::Code("KC_LEFT_CTRL".into()))));
        let m = Macro { steps: text_to_steps("hi").unwrap(), ..Default::default() };
        apply(&mut key, &KeyEdit::SetMacro(Some(m.clone())));
        assert_eq!(key.tap.as_ref().unwrap().macro_.as_ref(), Some(&m));
        assert!(key.hold.is_none());
        assert_eq!(crate::qmk_source::key_problem(&key), None);
        apply(&mut key, &KeyEdit::SetMacro(None));
        assert!(key.tap.as_ref().unwrap().macro_.is_none());
        assert_eq!(key.kind(), crate::layout::KeyKind::Transparent);
    }

    #[test]
    fn voyager_order_covers_all_keys() {
        let mut o = qmk_order(KeyboardModel::Voyager).unwrap();
        assert_eq!(&o[..12], &[0, 1, 2, 3, 4, 5, 26, 27, 28, 29, 30, 31]);
        o.sort();
        assert_eq!(o, (0..52).collect::<Vec<_>>());
        assert!(qmk_order(KeyboardModel::Moonlander).is_none());
    }

    #[test]
    fn colors_are_normalized_and_applied() {
        assert_eq!(normalize_color(" #FF8800 ").as_deref(), Some("#ff8800"));
        assert_eq!(normalize_color("#F0a").as_deref(), Some("#ff00aa"));
        for bad in ["", "red", "ff8800", "#ff88", "#gg0000", "#ff88001"] {
            assert_eq!(normalize_color(bad), None, "{bad}");
        }
        let mut key = k("KC_A");
        apply(&mut key, &KeyEdit::SetColor(Some("#ABC".into())));
        assert_eq!(key.glow_color.as_deref(), Some("#aabbcc"));
        apply(&mut key, &KeyEdit::SetColor(Some("nope".into())));
        assert_eq!(key.glow_color.as_deref(), Some("#aabbcc"));
        apply(&mut key, &KeyEdit::SetColor(None));
        assert_eq!(key.glow_color, None);
    }

    #[test]
    fn settings_are_clamped() {
        let c = FirmwareConfig { rgb_timeout: 500, rgb_bri_step: 0, autoshift_timeout: 5000, usint: true, ..Default::default() }.clamped();
        assert_eq!((c.rgb_timeout, c.rgb_bri_step, c.autoshift_timeout, c.usint), (60, 1, 500, true));
        let c = FirmwareConfig { rgb_timeout: 0, rgb_bri_step: 300, autoshift_timeout: 10, ..Default::default() }.clamped();
        assert_eq!((c.rgb_timeout, c.rgb_bri_step, c.autoshift_timeout), (0, 255, 100));
    }

    #[test]
    fn changed_settings_count_layer_colors_and_config() {
        use crate::layout::{Layer, Revision};
        let layer = |color: Option<&str>| Layer { title: String::new(), position: 0, color: color.map(Into::into), keys: vec![] };
        let o = Layout {
            hash_id: String::new(),
            title: String::new(),
            geometry: KeyboardModel::Voyager,
            private: false,
            revision: Revision {
                hash_id: String::new(),
                title: String::new(),
                model: String::new(),
                created_at: String::new(),
                layers: vec![layer(None), layer(Some("#ffffff"))],
                qmk_version: String::new(),
                config: Default::default(),
                combos: Vec::new(),
                swatch: Vec::new(),
            },
        };
        let mut d = o.clone();
        assert_eq!(changed_settings(&o, &d), 0);
        d.revision.layers[0].color = Some("#000000".into());
        assert_eq!(changed_settings(&o, &d), 1);
        d.revision.layers[1].color = None;
        d.revision.config.autoshift = true;
        assert_eq!(changed_settings(&o, &d), 3);
    }

    #[test]
    fn layer_titles_additions_and_removals_count_as_settings_not_keys() {
        use crate::layout::{Layer, Revision};
        let layer = |title: &str| Layer { title: title.into(), position: 0, color: None, keys: vec![k("KC_A")] };
        let o = Layout {
            hash_id: String::new(),
            title: String::new(),
            geometry: KeyboardModel::Voyager,
            private: false,
            revision: Revision {
                hash_id: String::new(),
                title: String::new(),
                model: String::new(),
                created_at: String::new(),
                layers: vec![layer("a"), layer("b")],
                qmk_version: String::new(),
                config: Default::default(),
                combos: Vec::new(),
                swatch: Vec::new(),
            },
        };
        let mut d = o.clone();
        d.revision.layers[1].title = "c".into();
        assert_eq!(changed_settings(&o, &d), 1);
        d.revision.layers.push(layer("new"));
        assert_eq!(changed_settings(&o, &d), 2);
        assert!(changed_keys(&o, &d).is_empty());
        d.revision.layers.truncate(1);
        assert_eq!(changed_settings(&o, &d), 1);
    }
}
