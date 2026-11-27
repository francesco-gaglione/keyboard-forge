//! A keyboard layout as Oryx describes it: layers of keys, each key with up
//! to four actions (tap, hold, double tap, tap-then-hold).

use crate::keycodes;
use crate::model::KeyboardModel;

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub hash_id: String,
    pub title: String,
    pub geometry: KeyboardModel,
    pub revision: Revision,
    pub private: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Revision {
    pub hash_id: String,
    pub title: String,
    pub model: String,
    pub created_at: String,
    pub layers: Vec<Layer>,
    /// QMK version Oryx builds this revision with (e.g. `25.0`).
    pub qmk_version: String,
    pub config: FirmwareConfig,
    pub combos: Vec<Combo>,
    /// `#rrggbb` colours saved in the layout's colour picker.
    pub swatch: Vec<String>,
}

/// The firmware options Oryx keeps in `revision.config`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FirmwareConfig {
    pub usint: bool,
    pub autoshift: bool,
    pub rgb_bri_step: u32,
    /// Minutes before the RGB lighting switches off (`config.h` gets it × 60000).
    pub rgb_timeout: u32,
    pub autoshift_timeout: u32,
    pub per_key_tapping_term: bool,
    pub autoshift_enable_tab: bool,
    pub disabled_animations: Vec<String>,
    pub autoshift_enable_numeric: bool,
    pub autoshift_enable_special: bool,
}

/// RGB animations the Voyager firmware has (`rgb_matrix.animations` in ZSA's
/// `keyboards/zsa/voyager/keyboard.json`, branch `firmware25`), as QMK names
/// without the `ENABLE_RGB_MATRIX_` prefix. `disabled_animations` holds some
/// of these; the Oryx string format is assumed to be the same (not verified).
pub const VOYAGER_ANIMATIONS: &[&str] = &[
    "ALPHAS_MODS", "GRADIENT_UP_DOWN", "GRADIENT_LEFT_RIGHT", "BREATHING", "BAND_SAT", "BAND_VAL",
    "BAND_PINWHEEL_SAT", "BAND_PINWHEEL_VAL", "BAND_SPIRAL_SAT", "BAND_SPIRAL_VAL", "CYCLE_ALL",
    "CYCLE_LEFT_RIGHT", "CYCLE_UP_DOWN", "RAINBOW_MOVING_CHEVRON", "CYCLE_OUT_IN", "CYCLE_OUT_IN_DUAL",
    "CYCLE_PINWHEEL", "CYCLE_SPIRAL", "DUAL_BEACON", "RAINBOW_BEACON", "RAINBOW_PINWHEELS",
    "FLOWER_BLOOMING", "RAINDROPS", "JELLYBEAN_RAINDROPS", "HUE_BREATHING", "HUE_PENDULUM", "HUE_WAVE",
    "PIXEL_RAIN", "PIXEL_FLOW", "PIXEL_FRACTAL", "TYPING_HEATMAP", "DIGITAL_RAIN", "SOLID_REACTIVE_SIMPLE",
    "SOLID_REACTIVE", "SOLID_REACTIVE_WIDE", "SOLID_REACTIVE_MULTIWIDE", "SOLID_REACTIVE_CROSS",
    "SOLID_REACTIVE_MULTICROSS", "SOLID_REACTIVE_NEXUS", "SOLID_REACTIVE_MULTINEXUS", "SPLASH",
    "MULTISPLASH", "SOLID_SPLASH", "SOLID_MULTISPLASH", "STARLIGHT", "STARLIGHT_DUAL_HUE",
    "STARLIGHT_DUAL_SAT", "RIVERFLOW",
];

/// A combo: several keys of one layer pressed together.
/// The Oryx layout it was checked against has `combos: null`, so the shape of `trigger` is not
/// verified against real data; it is assumed to be an action like a key's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Combo {
    pub key_indices: Vec<usize>,
    pub layer: usize,
    pub name: String,
    pub trigger: Option<KeyAction>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub title: String,
    pub position: usize,
    /// `#rrggbb` colour Oryx gives the layer, if any.
    pub color: Option<String>,
    pub keys: Vec<Key>,
}

impl Layer {
    pub fn display_title(&self) -> String {
        if self.title.trim().is_empty() {
            format!("Layer {}", self.position)
        } else {
            self.title.clone()
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Key {
    pub tap: Option<KeyAction>,
    pub hold: Option<KeyAction>,
    pub double_tap: Option<KeyAction>,
    pub tap_hold: Option<KeyAction>,
    pub custom_label: Option<String>,
    /// `#rrggbb` per-key colour (RGB boards).
    pub glow_color: Option<String>,
    /// Per-key tapping term in ms (only used when `per_key_tapping_term` is on).
    pub tapping_term: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct KeyAction {
    /// QMK keycode, e.g. `KC_A`, `MO`, `KC_TRANSPARENT`.
    pub code: String,
    /// Target layer for layer keys (MO, TG, TO, OSL, LT...).
    pub layer: Option<usize>,
    /// Modifiers held with the key, in the order of `Modifier::ALL`.
    pub modifiers: Vec<Modifier>,
    /// Set when the action is a macro.
    pub macro_: Option<Macro>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Modifier {
    LeftCtrl,
    LeftShift,
    LeftAlt,
    LeftGui,
    RightCtrl,
    RightShift,
    RightAlt,
    RightGui,
}

impl Modifier {
    pub const ALL: [Modifier; 8] = [
        Modifier::LeftCtrl,
        Modifier::LeftShift,
        Modifier::LeftAlt,
        Modifier::LeftGui,
        Modifier::RightCtrl,
        Modifier::RightShift,
        Modifier::RightAlt,
        Modifier::RightGui,
    ];

    /// The QMK wrapper name (`LCTL`, `RSFT`...).
    pub fn qmk_name(self) -> &'static str {
        match self {
            Modifier::LeftCtrl => "LCTL",
            Modifier::LeftShift => "LSFT",
            Modifier::LeftAlt => "LALT",
            Modifier::LeftGui => "LGUI",
            Modifier::RightCtrl => "RCTL",
            Modifier::RightShift => "RSFT",
            Modifier::RightAlt => "RALT",
            Modifier::RightGui => "RGUI",
        }
    }

    /// Short prefix used in key labels. Plain text: egui's font has none of
    /// the usual symbols (⌃ ⇧ ⌥ ⌘).
    pub fn symbol(self) -> &'static str {
        match self {
            Modifier::LeftCtrl | Modifier::RightCtrl => "Ctrl+",
            Modifier::LeftShift | Modifier::RightShift => "Sh+",
            Modifier::LeftAlt | Modifier::RightAlt => "Alt+",
            Modifier::LeftGui | Modifier::RightGui => "Sup+",
        }
    }
}

/// A macro: a sequence of steps. Empty steps (`KC_TRANSPARENT` in Oryx) are
/// not kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Macro {
    pub name: Option<String>,
    pub steps: Vec<MacroStep>,
    pub apply_alt: bool,
    pub end_enter: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MacroStep {
    pub code: String,
    pub modifiers: Vec<Modifier>,
    pub delay_ms: u32,
}

/// How a key is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    Normal,
    /// No action at all (striped background, faded).
    Disabled,
    /// Falls through to the layer below.
    Transparent,
    Macro,
    /// RGB / lighting keys.
    Shine,
    /// Several behaviours on one key (tap + hold/double tap...).
    Magic,
    Modifier,
    /// Has a custom label set in Oryx.
    Custom,
}

impl Key {
    pub fn actions(&self) -> impl Iterator<Item = &KeyAction> {
        [&self.tap, &self.hold, &self.double_tap, &self.tap_hold]
            .into_iter()
            .flatten()
    }

    /// The classification rule, in this order:
    /// disabled → macro → transparent → shine → magic → modifier → custom.
    pub fn kind(&self) -> KeyKind {
        let tap = self.tap.as_ref();
        let disabled = match tap {
            None => self.hold.is_none() && self.double_tap.is_none() && self.tap_hold.is_none(),
            Some(a) => keycodes::is_no_op(&a.code) && self.hold.is_none(),
        };
        if disabled {
            return KeyKind::Disabled;
        }
        if tap.map(|a| a.macro_.is_some()).unwrap_or(false) {
            return KeyKind::Macro;
        }
        if tap.map(|a| keycodes::is_transparent(&a.code)).unwrap_or(false) {
            return KeyKind::Transparent;
        }
        if tap.map(|a| keycodes::category(&a.code) == keycodes::Category::Shine).unwrap_or(false) {
            return KeyKind::Shine;
        }
        if tap.is_some() && (self.hold.is_some() || self.double_tap.is_some() || self.tap_hold.is_some()) {
            return KeyKind::Magic;
        }
        if self
            .actions()
            .any(|a| keycodes::category(&a.code) == keycodes::Category::Modifier)
        {
            return KeyKind::Modifier;
        }
        if self.custom_label.as_deref().map(|l| !l.is_empty()).unwrap_or(false) {
            return KeyKind::Custom;
        }
        KeyKind::Normal
    }

    /// Main label (big) and secondary label (small, e.g. the hold action).
    pub fn labels(&self) -> KeyLabels {
        if let Some(custom) = self.custom_label.as_ref().filter(|l| !l.is_empty()) {
            return KeyLabels { main: custom.clone(), secondary: None };
        }
        let main = self.tap.as_ref().map(keycodes::action_label).unwrap_or_default();
        let secondary = self
            .hold
            .as_ref()
            .or(self.double_tap.as_ref())
            .or(self.tap_hold.as_ref())
            .map(keycodes::action_label)
            .filter(|s| !s.is_empty());
        KeyLabels { main, secondary }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeyLabels {
    pub main: String,
    pub secondary: Option<String>,
}

impl Layout {
    pub fn layer(&self, index: usize) -> Option<&Layer> {
        self.revision.layers.get(index)
    }

    pub fn layer_count(&self) -> usize {
        self.revision.layers.len()
    }

    pub fn layer_title(&self, index: usize) -> String {
        self.layer(index).map(|l| l.display_title()).unwrap_or_else(|| "Layer".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(code: &str) -> Option<KeyAction> {
        Some(KeyAction { code: code.into(), ..Default::default() })
    }

    #[test]
    fn classifies_keys_by_kind() {
        assert_eq!(Key::default().kind(), KeyKind::Disabled);
        assert_eq!(Key { tap: act("KC_NO"), ..Default::default() }.kind(), KeyKind::Disabled);
        assert_eq!(Key { tap: act("KC_TRANSPARENT"), ..Default::default() }.kind(), KeyKind::Transparent);
        assert_eq!(Key { tap: act("KC_A"), hold: act("KC_LEFT_SHIFT"), ..Default::default() }.kind(), KeyKind::Magic);
        assert_eq!(Key { tap: act("KC_LEFT_CTRL"), ..Default::default() }.kind(), KeyKind::Modifier);
        assert_eq!(Key { tap: act("RGB_TOG"), ..Default::default() }.kind(), KeyKind::Shine);
        assert_eq!(Key { tap: act("KC_A"), ..Default::default() }.kind(), KeyKind::Normal);
    }
}
