//! QMK source generator: from the layout model to the files Oryx would send.
//!
//! Block model: the fixed parts of `keymap.c` are copied verbatim from the
//! Oryx export, only the variable parts are computed (checked byte for byte
//! against an Oryx export while it was written).
//! Whatever has no reference output (macro options, a second
//! `DUAL_FUNC`, special codes other than `MAC_LOCK`) is an error, never
//! invented C. Autoshift (`AUTO_SHIFT_ENABLE`, `AUTO_SHIFT_TIMEOUT`,
//! `NO_AUTO_SHIFT_*`) and disabled animations (`#undef ENABLE_RGB_MATRIX_*`)
//! come from exports of other layouts: the rule is deduced, not verified on
//! Oryx for the Voyager v25. Combos have an Oryx reference (exports of other layouts):
//! `combo_block`. The one part with no reference
//! at all is tap dance, written from QMK's API (see `dance_functions`) and
//! checked by building it.

use crate::editing::qmk_order;
use crate::layout::{VOYAGER_ANIMATIONS, Key, KeyAction, Layout, Macro, Modifier};
use crate::model::KeyboardModel;
pub use crate::source_problem::{ProblemKind, ProblemPlace, SourceProblem};
use ProblemKind as K;

type Res<T> = Result<T, SourceProblem>;

fn problem(place: ProblemPlace, kind: ProblemKind) -> SourceProblem {
    SourceProblem::new(place, kind)
}

/// The generated source files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QmkSources {
    pub keymap_c: String,
    pub config_h: String,
    pub rules_mk: String,
    pub keymap_json: String,
    pub i18n_h: String,
}

/// Forge's mark of a layout: 8 hex digits (FNV-1a 32 bit over the layout's
/// `Debug` text, which is deterministic: no hash maps in the model).
/// It goes into the firmware's `SERIAL_NUMBER` as `f<mark>`, so the app can
/// tell a firmware built by Forge from one built elsewhere.
pub fn forge_mark(layout: &Layout) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for b in format!("{layout:?}").bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

/// The firmware's `SERIAL_NUMBER` text: `layoutId/revisionId/f<mark>`.
pub fn serial_number(layout: &Layout) -> String {
    format!("{}/{}/f{}", layout.hash_id, layout.revision.hash_id, forge_mark(layout))
}

/// Generate the QMK sources for a layout.
pub fn generate(layout: &Layout) -> Res<QmkSources> {
    let keymap_c = keymap_c(layout)?;
    let i18n_h = i18n_h(layout)?;
    Ok(QmkSources {
        keymap_c,
        config_h: config_h(layout)?,
        rules_mk: rules_mk(layout),
        keymap_json: KEYMAP_JSON.to_string(),
        i18n_h,
    })
}

fn rules_mk(layout: &Layout) -> String {
    let mut out = RULES_MK.to_string();
    if layout.revision.layers.iter().flat_map(|l| &l.keys).any(is_dance) {
        out.push_str("TAP_DANCE_ENABLE = yes\n");
    }
    if !layout.revision.combos.is_empty() {
        out.push_str("COMBO_ENABLE = yes\n");
    }
    if layout.revision.config.autoshift {
        out.push_str("AUTO_SHIFT_ENABLE = yes\n");
    }
    out
}

/// `#rrggbb` or `#rgb` (any case) to HSV on a 0-255 scale, as Oryx rounds it:
/// hue is 43 per 60 degrees, hue and saturation are floored.
/// (Checked on 14 colours; the 43-per-sector rule is deduced from them.)
pub fn hex_to_hsv(hex: &str) -> Result<(u8, u8, u8), ProblemKind> {
    let colour = || hex.to_string();
    let digits = hex.strip_prefix('#').ok_or_else(|| K::ColourMissingHash { colour: colour() })?;
    let parse = |s: &str| u8::from_str_radix(s, 16).map_err(|_| K::ColourNotHex { colour: colour() });
    let (r, g, b) = match digits.len() {
        6 => (parse(&digits[0..2])?, parse(&digits[2..4])?, parse(&digits[4..6])?),
        3 => {
            let d = |i: usize| parse(&digits[i..i + 1]).map(|v| v * 17);
            (d(0)?, d(1)?, d(2)?)
        }
        _ => return Err(K::ColourBadFormat { colour: colour() }),
    };
    let (r, g, b) = (r as i64, g as i64, b as i64);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    if max == 0 {
        return Ok((0, 0, 0));
    }
    let s = d * 255 / max;
    let h = if d == 0 {
        0
    } else {
        let num = if max == r {
            let n = g - b;
            if n < 0 { n + 6 * d } else { n }
        } else if max == g {
            b - r + 2 * d
        } else {
            r - g + 4 * d
        };
        43 * num / d
    };
    Ok((h as u8, s as u8, max as u8))
}

fn hsv_text(color: Option<&str>, at: ProblemPlace) -> Res<String> {
    let (h, s, v) = match color {
        Some(c) => hex_to_hsv(c).map_err(|k| problem(at, k))?,
        None => (0, 0, 0),
    };
    Ok(format!("{{{h},{s},{v}}}"))
}

fn config_h(layout: &Layout) -> Res<String> {
    let c = &layout.revision.config;
    let mut out = format!(
        "#undef RGB_MATRIX_TIMEOUT\n#define RGB_MATRIX_TIMEOUT {}\n\n#undef RGB_MATRIX_VAL_STEP\n#define RGB_MATRIX_VAL_STEP {}\n\n",
        c.rgb_timeout as u64 * 60_000,
        c.rgb_bri_step
    );
    // Fixed text: no origin in the layout data.
    out.push_str("#define USB_SUSPEND_WAKEUP_DELAY 0\n");
    out.push_str(&format!("#define SERIAL_NUMBER \"{}\"\n", serial_number(layout)));
    out.push_str("#define LAYER_STATE_8BIT\n");
    if !layout.revision.combos.is_empty() {
        out.push_str(&format!("#define COMBO_COUNT {}\n", layout.revision.combos.len()));
    }
    out.push_str("#define HCS(report) host_consumer_send(record->event.pressed ? report : 0); return false\n\n");
    if c.per_key_tapping_term {
        out.push_str("#define TAPPING_TERM_PER_KEY\n");
    }
    if c.autoshift {
        out.push_str(&format!("#define AUTO_SHIFT_TIMEOUT {}\n", c.autoshift_timeout));
        for (on, name) in [
            (c.autoshift_enable_special, "SPECIAL"),
            (c.autoshift_enable_numeric, "NUMERIC"),
            (c.autoshift_enable_tab, "TAB"),
        ] {
            if !on {
                out.push_str(&format!("#define NO_AUTO_SHIFT_{name}\n"));
            }
        }
    }
    // Fixed text: no origin in the layout data.
    out.push_str(CONFIG_FIXED_TAIL);
    if let Some(bad) = c.disabled_animations.iter().find(|a| !VOYAGER_ANIMATIONS.contains(&a.as_str())) {
        return Err(problem(ProblemPlace::Settings, K::UnknownAnimation { name: bad.clone() }));
    }
    for name in VOYAGER_ANIMATIONS.iter().filter(|n| c.disabled_animations.iter().any(|d| d == *n)) {
        out.push_str(&format!("#undef ENABLE_RGB_MATRIX_{name}\n"));
    }
    Ok(out)
}

/// `#define` for every `US_` code Oryx emits; only these are known.
const I18N_DEFINES: &[(&str, &str)] = &[
    ("US_IEXL", "ALGR(KC_1)"),
    ("US_IQUE", "ALGR(KC_SLSH)"),
    ("US_LDAQ", "ALGR(KC_LBRC)"),
    ("US_RDAQ", "ALGR(KC_RBRC)"),
    ("US_EACU", "ALGR(KC_E)"),
    ("US_REGD", "ALGR(KC_R)"),
    ("US_AACU", "ALGR(KC_A)"),
    ("US_SECT", "S(ALGR(KC_S))"),
    ("US_EURO", "ALGR(KC_5)"),
    ("US_PND", "S(ALGR(KC_4))"),
    ("US_COPY", "ALGR(KC_C)"),
    ("US_UDIA", "ALGR(KC_Y)"),
    ("US_UACU", "ALGR(KC_U)"),
    ("US_IACU", "ALGR(KC_I)"),
    ("US_OACU", "ALGR(KC_O)"),
    ("US_NTIL", "ALGR(KC_N)"),
    ("US_MICR", "ALGR(KC_M)"),
    ("US_QUES", "S(KC_SLSH)"),
];

fn i18n_h(layout: &Layout) -> Res<String> {
    let mut used: Vec<&str> = vec![];
    for (li, layer) in layout.revision.layers.iter().enumerate() {
        for (ki, key) in layer.keys.iter().enumerate() {
            for a in key.actions() {
                if a.code.starts_with("US_") {
                    if !I18N_DEFINES.iter().any(|(c, _)| *c == a.code) {
                        return Err(problem(describe(li, ki), K::UnsupportedCode { code: a.code.clone() }));
                    }
                    if !used.contains(&a.code.as_str()) {
                        used.push(a.code.as_str());
                    }
                }
            }
        }
    }
    let mut out = String::new();
    for code in used {
        let def = I18N_DEFINES.iter().find(|(c, _)| *c == code).map(|(_, d)| *d).unwrap_or_default();
        out.push_str(&format!("#define {code} {def}\n"));
    }
    Ok(out)
}

/// Shifted `KC_` codes: `LT`/`MT` cannot take them (QMK would drop the shift).
const SHIFTED: &[&str] = &[
    "KC_TILD", "KC_EXLM", "KC_AT", "KC_HASH", "KC_DLR", "KC_PERC", "KC_CIRC", "KC_AMPR", "KC_ASTR", "KC_LPRN",
    "KC_RPRN", "KC_UNDS", "KC_PLUS", "KC_LCBR", "KC_RCBR", "KC_PIPE", "KC_COLN", "KC_DQUO", "KC_LABK", "KC_RABK",
    "KC_QUES", "KC_TILDE", "KC_EXCLAIM", "KC_DOLLAR", "KC_PERCENT", "KC_CIRCUMFLEX", "KC_AMPERSAND", "KC_ASTERISK",
    "KC_LEFT_PAREN", "KC_RIGHT_PAREN", "KC_UNDERSCORE", "KC_LEFT_CURLY_BRACE", "KC_RIGHT_CURLY_BRACE", "KC_COLON",
    "KC_DOUBLE_QUOTE", "KC_LEFT_ANGLE_BRACKET", "KC_RIGHT_ANGLE_BRACKET", "KC_QUESTION",
];

/// Hold codes Oryx turns into `MT(MOD_x, ...)`.
const HOLD_MODS: &[(&str, &str)] = &[
    ("KC_LEFT_CTRL", "MOD_LCTL"),
    ("KC_LEFT_SHIFT", "MOD_LSFT"),
    ("KC_LEFT_ALT", "MOD_LALT"),
    ("KC_LEFT_GUI", "MOD_LGUI"),
    ("KC_RIGHT_CTRL", "MOD_RCTL"),
    ("KC_RIGHT_SHIFT", "MOD_RSFT"),
    ("KC_RIGHT_ALT", "MOD_RALT"),
    ("KC_RIGHT_GUI", "MOD_RGUI"),
];

const COLUMN: usize = 16;
const HALF_GAP: usize = 32;

struct Emitted {
    /// Code per layer and key index (Oryx order).
    codes: Vec<Vec<String>>,
    macros: Vec<MacroCase>,
    dual: Option<Dual>,
    mac_lock: bool,
    /// `(code, term)` in key order, deduplicated.
    terms: Vec<(String, u32)>,
    /// The three functions of each tap dance, in key order.
    dances: Vec<String>,
}

struct MacroCase {
    body: String,
}

struct Dual {
    tap: String,
    layer: usize,
}

fn describe(layer: usize, index: usize) -> ProblemPlace {
    ProblemPlace::Key { layer, index }
}

/// Forge's own action: toggles the on-screen overlay. Not an Oryx code; it becomes a custom
/// keycode that sends a raw HID event (`0xF0`) to the host and no keystroke.
pub const OVERLAY_CODE: &str = "FORGE_OVERLAY";

fn uses_overlay(layout: &Layout) -> bool {
    let is = |a: &Option<KeyAction>| a.as_ref().is_some_and(|a| a.code == OVERLAY_CODE);
    let keys = layout.revision.layers.iter().flat_map(|l| &l.keys);
    keys.clone().any(|k| is(&k.tap) || is(&k.hold)) || layout.revision.combos.iter().any(|c| is(&c.trigger))
}

fn is_basic(a: &KeyAction) -> bool {
    a.code.starts_with("KC_") && a.modifiers.is_empty() && a.macro_.is_none() && !SHIFTED.contains(&a.code.as_str())
}

/// Wrap a code in its modifier functions: `LALT(LSFT(US_QUES))`.
fn wrap_modifiers(code: &str, mods: &[Modifier]) -> String {
    let mut out = code.to_string();
    for m in Modifier::ALL {
        if mods.contains(&m) {
            out = format!("{}({})", m.qmk_name(), out);
        }
    }
    out
}

/// A tap (or lone hold) action as a plain code.
fn plain_code(a: &KeyAction, at: ProblemPlace, mac_lock: &mut bool) -> Res<String> {
    let code = a.code.as_str();
    if matches!(code, "MO" | "TG" | "TO" | "OSL" | "TT" | "DF") {
        let layer = a.layer.ok_or_else(|| problem(at, K::LayerCodeWithoutLayer { code: code.to_string() }))?;
        if !a.modifiers.is_empty() {
            return Err(problem(at, K::ModifiersOnLayerCode { code: code.to_string() }));
        }
        return Ok(format!("{code}({layer})"));
    }
    if code == "MAC_LOCK" {
        *mac_lock = true;
        return Ok(code.to_string());
    }
    if code == OVERLAY_CODE {
        if !a.modifiers.is_empty() {
            return Err(problem(at, K::UnsupportedCode { code: format!("{code} with modifiers") }));
        }
        return Ok(code.to_string());
    }
    let known = ["KC_", "US_", "RGB_", "QK_", "NAVIGATOR_"].iter().any(|p| code.starts_with(p)) || code == "DRAG_SCROLL";
    if !known {
        return Err(problem(at, K::UnsupportedCode { code: code.to_string() }));
    }
    Ok(wrap_modifiers(code, &a.modifiers))
}

/// Whether a macro step can tap this code: a catalog key that has a QMK
/// `X_` name (no shifted symbols, no modifier keys, no lighting).
pub fn is_macro_step(code: &str) -> bool {
    code.starts_with("KC_")
        && !SHIFTED.contains(&code)
        && crate::keycodes::catalog().iter().any(|g| g.name != "Modifiers" && g.codes.contains(&code))
}

fn ss_modifier(m: Modifier) -> String {
    format!("SS_{}", m.qmk_name())
}

fn send_string(m: &Macro, at: ProblemPlace) -> Res<String> {
    if m.apply_alt || m.end_enter {
        return Err(problem(at, K::MacroOptions));
    }
    if m.steps.is_empty() {
        return Err(problem(at, K::EmptyMacro));
    }
    let mut out = String::new();
    for (i, s) in m.steps.iter().enumerate() {
        if i > 0 {
            out.push_str(&format!("SS_DELAY({})  ", m.steps[i - 1].delay_ms));
        }
        if !is_macro_step(&s.code) {
            return Err(problem(at, K::MacroStep { code: s.code.clone() }));
        }
        // Several modifiers nest like on a key; Oryx's own order is not known.
        let mut tap = format!("SS_TAP(X_{})", &s.code[3..]);
        for m in Modifier::ALL {
            if s.modifiers.contains(&m) {
                tap = format!("{}({tap})", ss_modifier(m));
            }
        }
        out.push_str(&tap);
    }
    Ok(format!("SEND_STRING({out});"))
}

/// A key with a double-tap or tap-then-hold action is a QMK tap dance.
pub fn is_dance(key: &Key) -> bool {
    dance_slot(&key.double_tap).is_some() || dance_slot(&key.tap_hold).is_some()
}

/// An action of a tap dance, or `None` when the slot is empty.
fn dance_slot(a: &Option<KeyAction>) -> Option<&KeyAction> {
    a.as_ref().filter(|a| a.macro_.is_some() || !(crate::keycodes::is_transparent(&a.code) || crate::keycodes::is_no_op(&a.code)))
}

/// What one tap dance action does when it starts and when the key is released.
#[derive(Clone)]
struct DanceAction {
    press: String,
    release: String,
    /// The plain code, when the action is one (layers have none).
    code: Option<String>,
}

fn dance_action(a: &KeyAction, at: ProblemPlace) -> Res<DanceAction> {
    if a.macro_.is_some() {
        return Err(problem(at, K::MacroInTapDance));
    }
    let code = a.code.as_str();
    if matches!(code, "MO" | "TO" | "TG") {
        let l = a.layer.ok_or_else(|| problem(at, K::LayerCodeWithoutLayer { code: code.to_string() }))?;
        let (press, release) = match code {
            "MO" => (format!("layer_on({l});"), format!("layer_off({l});")),
            "TO" => (format!("layer_move({l});"), String::new()),
            _ => (format!("layer_invert({l});"), String::new()),
        };
        return Ok(DanceAction { press, release, code: None });
    }
    // `register_code16` only takes real key codes, not the firmware's own.
    if !(code.starts_with("KC_") || code.starts_with("US_")) {
        return Err(problem(at, K::CodeInTapDance { code: code.to_string() }));
    }
    let c = wrap_modifiers(code, &a.modifiers);
    Ok(DanceAction { press: format!("register_code16({c});"), release: format!("unregister_code16({c});"), code: Some(c) })
}

/// The `on_dance`, `finished` and `reset` functions of tap dance `n`.
/// Written from QMK's tap dance API in the shape Oryx uses; not compared
/// with Oryx output (the Oryx export it was checked against has no tap dance).
/// An empty slot falls back: hold to the tap, double tap to two taps,
/// tap-then-hold to the double tap.
fn dance_functions(key: &Key, n: usize, at: ProblemPlace) -> Res<String> {
    let get = |a: &Option<KeyAction>| dance_slot(a).map(|a| dance_action(a, at)).transpose();
    let (tap, hold, double, tap_hold) = (get(&key.tap)?, get(&key.hold)?, get(&key.double_tap)?, get(&key.tap_hold)?);
    let twice = tap.as_ref().and_then(|t| t.code.as_ref()).map(|c| DanceAction {
        press: format!("tap_code16({c}); register_code16({c});"),
        release: format!("unregister_code16({c});"),
        code: None,
    });
    let double = double.or_else(|| twice.clone());
    let cases = [
        ("SINGLE_TAP", tap.clone()),
        ("SINGLE_HOLD", hold.or_else(|| tap.clone())),
        ("DOUBLE_TAP", double.clone()),
        ("DOUBLE_HOLD", tap_hold.or(double)),
        ("DOUBLE_SINGLE_TAP", twice),
    ];
    let mut out = format!("void on_dance_{n}(tap_dance_state_t *state, void *user_data) {{\n");
    if let Some(c) = tap.as_ref().and_then(|t| t.code.as_ref()) {
        out.push_str(&format!(
            "    if(state->count == 3) {{\n        tap_code16({c});\n        tap_code16({c});\n        tap_code16({c});\n    }}\n    if(state->count > 3) {{\n        tap_code16({c});\n    }}\n"
        ));
    }
    out.push_str(&format!(
        "}}\n\nvoid dance_{n}_finished(tap_dance_state_t *state, void *user_data) {{\n    dance_state[{n}].step = dance_step(state);\n    switch (dance_state[{n}].step) {{\n"
    ));
    for (name, a) in &cases {
        if let Some(a) = a {
            out.push_str(&format!("        case {name}: {} break;\n", a.press));
        }
    }
    out.push_str(&format!(
        "    }}\n}}\n\nvoid dance_{n}_reset(tap_dance_state_t *state, void *user_data) {{\n    wait_ms(10);\n    switch (dance_state[{n}].step) {{\n"
    ));
    for (name, a) in &cases {
        if let Some(a) = a.as_ref().filter(|a| !a.release.is_empty()) {
            out.push_str(&format!("        case {name}: {} break;\n", a.release));
        }
    }
    out.push_str(&format!("    }}\n    dance_state[{n}].step = 0;\n}}\n\n"));
    Ok(out)
}

/// Everything the tap dances need after the keymap: shared code, the
/// functions of each dance and the table QMK reads.
fn dance_block(st: &Emitted) -> String {
    if st.dances.is_empty() {
        return String::new();
    }
    let mut out = DANCE_SHARED.replace("{COUNT}", &st.dances.len().to_string());
    for d in &st.dances {
        out.push_str(d);
    }
    out.push_str("tap_dance_action_t tap_dance_actions[] = {\n");
    for n in 0..st.dances.len() {
        out.push_str(&format!("    [DANCE_{n}] = ACTION_TAP_DANCE_FN_ADVANCED(on_dance_{n}, dance_{n}_finished, dance_{n}_reset),\n"));
    }
    out.push_str("};\n");
    out
}

const DANCE_SHARED: &str = r####"
typedef struct {
    bool is_press_action;
    uint8_t step;
} tap;

enum {
    SINGLE_TAP = 1,
    SINGLE_HOLD,
    DOUBLE_TAP,
    DOUBLE_HOLD,
    DOUBLE_SINGLE_TAP,
    MORE_TAPS
};

static tap dance_state[{COUNT}];

uint8_t dance_step(tap_dance_state_t *state) {
    if (state->count == 1) {
        if (state->interrupted || !state->pressed) return SINGLE_TAP;
        else return SINGLE_HOLD;
    } else if (state->count == 2) {
        if (state->interrupted) return DOUBLE_SINGLE_TAP;
        else if (state->pressed) return DOUBLE_HOLD;
        else return DOUBLE_TAP;
    }
    return MORE_TAPS;
}

"####;

/// The macro on the key at `at`.
fn macro_place(at: ProblemPlace) -> ProblemPlace {
    match at {
        ProblemPlace::Key { layer, index } => ProblemPlace::Macro { layer, index },
        other => other,
    }
}

fn key_code(
    key: &Key,
    at: ProblemPlace,
    st: &mut Emitted,
    macro_index: &mut usize,
) -> Res<String> {
    if is_dance(key) {
        let n = st.dances.len();
        st.dances.push(dance_functions(key, n, at)?);
        return Ok(format!("TD(DANCE_{n})"));
    }
    let mut mac_lock = false;
    let code = match (&key.tap, &key.hold) {
        (None, None) => "KC_TRANSPARENT".to_string(),
        (None, Some(h)) => plain_code(h, at, &mut mac_lock)?,
        (Some(t), None) => {
            if let Some(m) = &t.macro_ {
                let n = *macro_index;
                *macro_index += 1;
                st.macros.push(MacroCase { body: send_string(m, macro_place(at))? });
                format!("ST_MACRO_{n}")
            } else {
                plain_code(t, at, &mut mac_lock)?
            }
        }
        (Some(t), Some(h)) => {
            if t.macro_.is_some() || h.macro_.is_some() {
                return Err(problem(at, K::MacroWithHold));
            }
            if !h.modifiers.is_empty() {
                return Err(problem(at, K::ModifiersOnHold));
            }
            if h.code == "MO" {
                let layer = h.layer.ok_or_else(|| problem(at, K::LayerCodeWithoutLayer { code: "MO".into() }))?;
                if is_basic(t) {
                    format!("LT({layer}, {})", t.code)
                } else if t.modifiers.is_empty() && t.code.starts_with("KC_") {
                    if st.dual.is_some() {
                        return Err(problem(at, K::SecondDualFunc));
                    }
                    st.dual = Some(Dual { tap: t.code.clone(), layer });
                    "DUAL_FUNC_0".to_string()
                } else {
                    return Err(problem(at, K::TapWithLayerHold { tap: t.code.clone() }));
                }
            } else if let Some((_, m)) = HOLD_MODS.iter().find(|(c, _)| *c == h.code) {
                if is_basic(t) {
                    format!("MT({m}, {})", t.code)
                } else {
                    return Err(problem(at, K::TapWithModifierHold { tap: t.code.clone() }));
                }
            } else {
                return Err(problem(at, K::UnsupportedHold { code: h.code.clone() }));
            }
        }
    };
    if mac_lock {
        st.mac_lock = true;
    }
    Ok(code)
}

/// Why this key alone cannot be turned into QMK code, if it cannot.
/// (Limits that depend on other keys, like a second `DUAL_FUNC`, only show
/// up in `generate`.)
pub fn key_problem(key: &Key) -> Option<ProblemKind> {
    let mut st = Emitted { codes: vec![], macros: vec![], dual: None, mac_lock: false, terms: vec![], dances: vec![] };
    key_code(key, ProblemPlace::None, &mut st, &mut 0).err().map(|p| p.kind)
}

/// Structure of a combo, without emitting code: `Ok` is its output code.
fn check_combo(layout: &Layout, index: usize) -> Res<String> {
    let at = ProblemPlace::Combo(index);
    let err = |k: ProblemKind| problem(at, k);
    let c = layout.revision.combos.get(index).ok_or_else(|| err(K::ComboMissing))?;
    if c.key_indices.len() < 2 || c.key_indices.len() > 6 {
        return Err(err(K::ComboKeyCount { count: c.key_indices.len() }));
    }
    let layer = layout.layer(c.layer).ok_or_else(|| err(K::ComboLayerMissing { layer: c.layer }))?;
    for (n, &k) in c.key_indices.iter().enumerate() {
        if c.key_indices[..n].contains(&k) {
            return Err(err(K::ComboKeyRepeated { key: k }));
        }
        let key = layer.keys.get(k).ok_or_else(|| err(K::ComboKeyMissing { key: k, layer: c.layer }))?;
        if is_dance(key) {
            return Err(err(K::ComboKeyTapDance { key: k }));
        }
        if key.tap.is_none() && key.hold.is_none() {
            return Err(err(K::ComboKeyEmpty { key: k }));
        }
        if key.tap.as_ref().is_some_and(|t| t.code == "KC_TRANSPARENT" && t.macro_.is_none()) && key.hold.is_none() {
            return Err(err(K::ComboKeyTransparent { key: k }));
        }
    }
    let action = c.trigger.as_ref().filter(|a| !a.code.is_empty() || a.macro_.is_some());
    let action = action.ok_or_else(|| err(K::ComboNoAction))?;
    if action.macro_.is_some() {
        return Err(err(K::ComboActionMacro));
    }
    if action.code == "KC_TRANSPARENT" || action.code == "MAC_LOCK" {
        return Err(err(K::ComboActionNotAllowed { code: action.code.clone() }));
    }
    plain_code(action, at, &mut false)
}

/// Why this combo cannot be turned into QMK code, if it cannot (for the
/// interface's warning). Same problem as `generate`, without the place.
pub fn combo_problem(layout: &Layout, index: usize) -> Option<ProblemKind> {
    check_combo(layout, index).err().map(|p| p.kind)
}

/// The combo arrays and `key_combos`, as in Oryx's exports.
fn combo_block(layout: &Layout, st: &Emitted) -> Res<String> {
    let mut arrays = String::new();
    let mut table = String::from("combo_t key_combos[COMBO_COUNT] = {\n");
    for (n, c) in layout.revision.combos.iter().enumerate() {
        let output = check_combo(layout, n)?;
        let codes: Vec<&str> = c.key_indices.iter().map(|&k| st.codes[c.layer][k].as_str()).collect();
        arrays.push_str(&format!("const uint16_t PROGMEM combo{n}[] = {{ {}, COMBO_END}};\n", codes.join(", ")));
        table.push_str(&format!("    COMBO(combo{n}, {output}),\n"));
    }
    table.push_str("};\n\n\n");
    Ok(format!("{arrays}\n{table}"))
}

fn collect(layout: &Layout) -> Res<Emitted> {
    let mut st = Emitted { codes: vec![], macros: vec![], dual: None, mac_lock: false, terms: vec![], dances: vec![] };
    let mut macro_index = 0;
    for (li, layer) in layout.revision.layers.iter().enumerate() {
        let mut row = Vec::with_capacity(layer.keys.len());
        for (ki, key) in layer.keys.iter().enumerate() {
            let at = describe(li, ki);
            let code = key_code(key, at, &mut st, &mut macro_index)?;
            if let (true, Some(term)) = (layout.revision.config.per_key_tapping_term, key.tapping_term) {
                match st.terms.iter().find(|(c, _)| *c == code) {
                    Some((_, t)) if *t != term => {
                        return Err(problem(at, K::TwoTappingTerms { code }));
                    }
                    Some(_) => {}
                    None => st.terms.push((code.clone(), term)),
                }
            }
            row.push(code);
        }
        st.codes.push(row);
    }
    Ok(st)
}

fn cell(code: &str) -> String {
    format!("{:<width$}", format!("{code},"), width = COLUMN)
}

fn layer_block(index: usize, codes: &[String], order: &[usize]) -> String {
    let at = |n: usize| codes[order[n]].as_str();
    let mut out = format!("  [{index}] = LAYOUT_voyager(\n");
    for row in 0..4 {
        out.push_str("    ");
        for c in 0..6 {
            out.push_str(&cell(at(row * 12 + c)));
        }
        out.push_str(&" ".repeat(HALF_GAP));
        for c in 6..12 {
            out.push_str(&cell(at(row * 12 + c)));
        }
        out.push('\n');
    }
    out.push_str(&" ".repeat(4 + 3 * COLUMN));
    out.push_str(&cell(at(48)));
    out.push_str(&cell(at(49)));
    out.push_str(&" ".repeat(HALF_GAP));
    out.push_str(&cell(at(50)));
    out.push_str(at(51));
    out.push_str("\n  ),\n");
    out
}

fn tapping_function(st: &Emitted) -> String {
    let mut out = String::from(TAPPING_OPEN);
    for (code, term) in &st.terms {
        let delta = *term as i64 - 200;
        let value = if delta == 0 { "TAPPING_TERM".to_string() } else { format!("TAPPING_TERM {delta:+}") };
        out.push_str(&format!("        case {code}:\n            return {value};\n"));
    }
    out.push_str(TAPPING_CLOSE);
    out
}

/// Colour block: fixed code, `ledmap` per layer (key colour, else layer
/// colour, else off), and one `case` per layer.
fn colors_block(layout: &Layout) -> Res<String> {
    let layers = &layout.revision.layers;
    let mut out = String::from(COLORS_OPEN);
    for (i, layer) in layers.iter().enumerate() {
        let cells = layer
            .keys
            .iter()
            .enumerate()
            .map(|(ki, k)| hsv_text(k.glow_color.as_deref().or(layer.color.as_deref()), describe(i, ki)))
            .collect::<Result<Vec<_>, _>>()?;
        out.push_str(&format!("    [{i}] = {{ {} }},\n\n", cells.join(", ")));
    }
    out.push_str(COLORS_MID);
    for i in 0..layers.len() {
        out.push_str(&format!("      case {i}:\n        set_layer_color({i});\n        break;\n"));
    }
    out.push_str(COLORS_CLOSE);
    Ok(out)
}

fn keymap_c(layout: &Layout) -> Res<String> {
    if layout.geometry != KeyboardModel::Voyager {
        return Err(problem(
            ProblemPlace::None,
            K::OnlyVoyager { geometry: layout.geometry.display_name().to_string() },
        ));
    }
    let cfg = &layout.revision.config;
    let order = qmk_order(KeyboardModel::Voyager).ok_or_else(|| problem(ProblemPlace::None, K::NoKeyOrder))?;
    if layout.revision.layers.iter().any(|l| l.keys.len() != order.len()) {
        return Err(problem(ProblemPlace::None, K::WrongKeyCount));
    }
    let st = collect(layout)?;

    let mut out = String::from(HEADER);
    for n in 0..st.macros.len() {
        out.push_str(&format!("  ST_MACRO_{n},\n"));
    }
    if st.mac_lock {
        out.push_str("  MAC_LOCK,\n");
    }
    if uses_overlay(layout) {
        out.push_str("  FORGE_OVERLAY,\n");
    }
    out.push_str("};\n\n\n\n");
    if !st.dances.is_empty() {
        out.push_str("enum tap_dance_codes {\n");
        for n in 0..st.dances.len() {
            out.push_str(&format!("  DANCE_{n},\n"));
        }
        out.push_str("};\n\n");
    }
    if st.dual.is_some() {
        out.push_str("#define DUAL_FUNC_0 LT(1, KC_F8)\n");
    }
    out.push_str("\nconst uint16_t PROGMEM keymaps[][MATRIX_ROWS][MATRIX_COLS] = {\n");
    for (i, codes) in st.codes.iter().enumerate() {
        out.push_str(&layer_block(i, codes, &order));
    }
    if layout.revision.combos.is_empty() {
        out.push_str("};\n\n\n\n");
    } else {
        out.push_str("};\n\n");
        out.push_str(&combo_block(layout, &st)?);
    }
    if cfg.per_key_tapping_term {
        out.push_str(&tapping_function(&st));
    }
    out.push_str(&colors_block(layout)?);
    out.push_str(&process_record_user(&st, uses_overlay(layout)));
    out.push_str(&dance_block(&st));
    Ok(out)
}

fn process_record_user(st: &Emitted, overlay: bool) -> String {
    // `oryx.h` does not declare it (it is defined in `oryx.c`).
    let mut out = String::from(if overlay { "void raw_hid_send_oryx(uint8_t *data, uint8_t length);\n\n" } else { "" });
    out.push_str(PROCESS_FIXED);
    for (n, m) in st.macros.iter().enumerate() {
        out.push_str(&format!(
            "    case ST_MACRO_{n}:\n    if (record->event.pressed) {{\n      {}\n    }}\n    break;\n",
            m.body
        ));
    }
    if st.mac_lock {
        out.push_str("    case MAC_LOCK:\n      HCS(0x19E);\n\n");
    }
    if let Some(d) = &st.dual {
        out.push_str(&DUAL_CASE.replace("{TAP}", &d.tap).replace("{LAYER}", &d.layer.to_string()));
    }
    if overlay {
        out.push_str(OVERLAY_CASE);
    }
    out.push_str(PROCESS_END);
    out
}



const HEADER: &str = r####"#include QMK_KEYBOARD_H
#include "version.h"
#include "i18n.h"
#define MOON_LED_LEVEL LED_LEVEL
#ifndef ZSA_SAFE_RANGE
#define ZSA_SAFE_RANGE SAFE_RANGE
#endif

enum custom_keycodes {
  RGB_SLD = ZSA_SAFE_RANGE,
"####;

const TAPPING_OPEN: &str = r####"uint16_t get_tapping_term(uint16_t keycode, keyrecord_t *record) {
    switch (keycode) {
"####;

const TAPPING_CLOSE: &str = r####"        default:
            return TAPPING_TERM;
    }
}


"####;

const PROCESS_FIXED: &str = r####"bool process_record_user(uint16_t keycode, keyrecord_t *record) {
  switch (keycode) {
  case QK_MODS ... QK_MODS_MAX:
    // Mouse and consumer keys (volume, media) with modifiers work inconsistently across operating systems,
    // this makes sure that modifiers are always applied to the key that was pressed.
    if (IS_MOUSE_KEYCODE(QK_MODS_GET_BASIC_KEYCODE(keycode)) || IS_CONSUMER_KEYCODE(QK_MODS_GET_BASIC_KEYCODE(keycode))) {
      if (record->event.pressed) {
        add_mods(QK_MODS_GET_MODS(keycode));
        send_keyboard_report();
        wait_ms(2);
        register_code(QK_MODS_GET_BASIC_KEYCODE(keycode));
        return false;
      } else {
        wait_ms(2);
        del_mods(QK_MODS_GET_MODS(keycode));
      }
    }
    break;
"####;

const DUAL_CASE: &str = r####"    case DUAL_FUNC_0:
      if (record->tap.count > 0) {
        if (record->event.pressed) {
          register_code16({TAP});
        } else {
          unregister_code16({TAP});
        }
      } else {
        if (record->event.pressed) {
          layer_on({LAYER});
        } else {
          if (!is_layer_locked({LAYER})) {
          layer_off({LAYER});
          }
        }  
      }  
      return false;
"####;

const OVERLAY_CASE: &str = r####"    case FORGE_OVERLAY:
      if (record->event.pressed) {
        uint8_t event[RAW_EPSIZE] = {0};
        event[0] = 0xF0;
        event[1] = ORYX_STOP_BIT;
        raw_hid_send_oryx(event, sizeof(event));
      }
      return false;
"####;

const PROCESS_END: &str = r####"    case RGB_SLD:
      if (record->event.pressed) {
        rgblight_mode(1);
      }
      return false;
  }
  return true;
}
"####;


const COLORS_OPEN: &str = r####"extern rgb_config_t rgb_matrix_config;

RGB hsv_to_rgb_with_value(HSV hsv) {
  RGB rgb = hsv_to_rgb( hsv );
  float f = (float)rgb_matrix_config.hsv.v / UINT8_MAX;
  return (RGB){ f * rgb.r, f * rgb.g, f * rgb.b };
}

void keyboard_post_init_user(void) {
  rgb_matrix_enable();
}

const uint8_t PROGMEM ledmap[][RGB_MATRIX_LED_COUNT][3] = {
"####;

const COLORS_MID: &str = r####"};

void set_layer_color(int layer) {
  for (int i = 0; i < RGB_MATRIX_LED_COUNT; i++) {
    HSV hsv = {
      .h = pgm_read_byte(&ledmap[layer][i][0]),
      .s = pgm_read_byte(&ledmap[layer][i][1]),
      .v = pgm_read_byte(&ledmap[layer][i][2]),
    };
    if (!hsv.h && !hsv.s && !hsv.v) {
        rgb_matrix_set_color( i, 0, 0, 0 );
    } else {
        RGB rgb = hsv_to_rgb_with_value(hsv);
        rgb_matrix_set_color(i, rgb.r, rgb.g, rgb.b);
    }
  }
}

bool rgb_matrix_indicators_user(void) {
  if (rawhid_state.rgb_control) {
      return false;
  }
  if (!keyboard_config.disable_layer_led) { 
    switch (biton32(layer_state)) {
"####;

const COLORS_CLOSE: &str = r####"     default:
        if (rgb_matrix_get_flags() == LED_FLAG_NONE) {
          rgb_matrix_set_color_all(0, 0, 0);
        }
    }
  } else {
    if (rgb_matrix_get_flags() == LED_FLAG_NONE) {
      rgb_matrix_set_color_all(0, 0, 0);
    }
  }

  return true;
}




"####;

/// Fixed text, no origin in the layout data (copied from the Oryx reference).
const CONFIG_FIXED_TAIL: &str = r####"#define NAVIGATOR_SCROLL_DIVIDER 50

#define NAVIGATOR_SCROLL_INVERT_X
#define NAVIGATOR_SCROLL_INVERT_Y
#define RGB_MATRIX_STARTUP_SPD 60

"####;

/// Fixed text, no origin in the layout data (copied from the Oryx reference).
const RULES_MK: &str = r####"CONSOLE_ENABLE = no
COMMAND_ENABLE = no
ORYX_ENABLE = yes
RGB_MATRIX_CUSTOM_KB = yes
SPACE_CADET_ENABLE = no
LAYER_LOCK_ENABLE = yes
"####;

/// Fixed text: the module list has no origin in the layout data.
const KEYMAP_JSON: &str = r####"{
    "modules": [
        "zsa/oryx",
        "zsa/mousejiggler",
        "zsa/navigator_trackball",
        "zsa/defaults"
    ]
}
"####;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Combo, FirmwareConfig, Layer, Revision, Macro, MacroStep, Modifier};

    #[test]
    fn simple_layer_keys_are_taps() {
        for code in ["MO", "TG", "TO", "OSL", "TT", "DF"] {
            let a = KeyAction { code: code.into(), layer: Some(3), ..Default::default() };
            assert_eq!(plain_code(&a, ProblemPlace::None, &mut false).unwrap(), format!("{code}(3)"));
        }
    }

    #[test]
    fn hex_to_hsv_matches_oryx() {
        let cases = [
            ("#0000FF", (172, 255, 255)), ("#0075FF", (152, 255, 255)), ("#00FF00", (86, 255, 255)),
            ("#23CC1D", (84, 218, 204)), ("#2BCC1D", (82, 218, 204)), ("#CC1DC3", (217, 218, 204)),
            ("#CC921D", (28, 218, 204)), ("#E52F0F", (6, 238, 229)), ("#FF0000", (0, 255, 255)),
            ("#FF00E5", (219, 255, 255)), ("#FFF500", (41, 255, 255)), ("#FFFFFF", (0, 0, 255)),
            ("#6957d2", (178, 149, 210)), ("#000000", (0, 0, 0)),
        ];
        for (hex, want) in cases {
            assert_eq!(hex_to_hsv(hex).unwrap(), want, "{hex}");
        }
        assert_eq!(hex_to_hsv("#fff").unwrap(), (0, 0, 255));
        assert_eq!(hex_to_hsv("#F00").unwrap(), (0, 255, 255));
        assert!(hex_to_hsv("red").is_err());
    }

    fn act(code: &str) -> KeyAction {
        KeyAction { code: code.into(), ..Default::default() }
    }

    fn key(code: &str) -> Key {
        Key { tap: Some(act(code)), ..Default::default() }
    }

    fn small_layout() -> Layout {
        let layer = Layer { title: String::new(), position: 0, color: None, keys: vec![key("KC_A"); 52] };
        Layout {
            hash_id: "h".into(),
            title: "t".into(),
            geometry: KeyboardModel::Voyager,
            revision: Revision {
                hash_id: "r".into(),
                title: String::new(),
                model: String::new(),
                created_at: String::new(),
                layers: vec![layer],
                qmk_version: String::new(),
                config: FirmwareConfig::default(),
                combos: vec![],
                swatch: vec![],
            },
            private: false,
        }
    }

    #[test]
    fn overlay_action_emits_keycode_and_raw_event_only_when_used() {
        let plain = generate(&small_layout()).unwrap().keymap_c;
        assert!(!plain.contains("FORGE_OVERLAY") && !plain.contains("0xF0"));

        let mut l = small_layout();
        l.revision.layers[0].keys[0] = key("FORGE_OVERLAY");
        l.revision.layers[0].keys[1] = Key { hold: Some(act("FORGE_OVERLAY")), ..Default::default() };
        let c = generate(&l).unwrap().keymap_c;
        assert!(c.contains("RGB_SLD = ZSA_SAFE_RANGE,\n  FORGE_OVERLAY,\n};"));
        assert!(c.contains("case FORGE_OVERLAY:"));
        assert!(c.contains("void raw_hid_send_oryx(uint8_t *data, uint8_t length);"));
        assert!(c.contains("event[0] = 0xF0;") && c.contains("raw_hid_send_oryx(event, sizeof(event));"));
        assert!(c.matches("FORGE_OVERLAY").count() >= 4);

        let mut l = small_layout();
        l.revision.combos = vec![Combo { key_indices: vec![0, 1], layer: 0, name: "ov".into(), trigger: Some(act("FORGE_OVERLAY")) }];
        let c = generate(&l).unwrap().keymap_c;
        assert!(c.contains("COMBO(combo0, FORGE_OVERLAY),"));
        assert!(c.contains("case FORGE_OVERLAY:"));
    }

    #[test]
    fn serial_number_has_a_stable_mark_and_fits() {
        let mut l = small_layout();
        l.hash_id = "Lay01".into();
        l.revision.hash_id = "Rev001".into();
        let serial = serial_number(&l);
        assert!(serial.len() <= 30, "{serial}");
        assert_eq!(serial, serial_number(&l));
        assert!(serial.starts_with("Lay01/Rev001/f"));
        let mark = forge_mark(&l);
        assert_eq!(mark.len(), 8);
        assert!(mark.chars().all(|c| c.is_ascii_hexdigit()));
        l.revision.layers[0].keys[3] = key("KC_B");
        assert_ne!(forge_mark(&l), mark);
        assert!(generate(&l).unwrap().config_h.contains(&format!("#define SERIAL_NUMBER \"{}\"", serial_number(&l))));
    }

    #[test]
    fn key_problem_has_place_and_kind() {
        let mut l = small_layout();
        l.revision.layers[0].keys[5] = key("NOPE_CODE");
        let e = generate(&l).unwrap_err();
        assert_eq!(e.place, ProblemPlace::Key { layer: 0, index: 5 });
        assert_eq!(e.kind, ProblemKind::UnsupportedCode { code: "NOPE_CODE".into() });
        assert_eq!(e.to_string(), "layer 0, key 5: the code NOPE_CODE is not supported yet (no reference output)");
        assert_eq!(key_problem(&key("NOPE_CODE")), Some(ProblemKind::UnsupportedCode { code: "NOPE_CODE".into() }));
        assert_eq!(key_problem(&key("KC_A")), None);
    }

    #[test]
    fn macro_problem_has_place_and_kind() {
        let mut l = small_layout();
        l.revision.layers[0].keys[0] = Key { tap: Some(KeyAction { macro_: Some(Macro::default()), ..Default::default() }), ..Default::default() };
        let e = generate(&l).unwrap_err();
        assert_eq!(e.place, ProblemPlace::Macro { layer: 0, index: 0 });
        assert_eq!(e.kind, ProblemKind::EmptyMacro);
        assert_eq!(e.to_string(), "macro on layer 0, key 0: empty macro is not supported yet");
    }

    #[test]
    fn combo_problem_has_place_and_kind() {
        let mut l = small_layout();
        l.revision.combos = vec![Combo { key_indices: vec![1], layer: 0, name: String::new(), trigger: Some(act("KC_B")) }];
        let e = generate(&l).unwrap_err();
        assert_eq!(e.place, ProblemPlace::Combo(0));
        assert_eq!(e.kind, ProblemKind::ComboKeyCount { count: 1 });
        assert_eq!(e.to_string(), "combo 0: needs 2 to 6 keys, has 1");
        assert_eq!(combo_problem(&l, 0), Some(ProblemKind::ComboKeyCount { count: 1 }));
    }

    #[test]
    fn settings_problem_has_place_and_kind() {
        let mut l = small_layout();
        l.revision.config.disabled_animations = vec!["NOPE".into()];
        let e = generate(&l).unwrap_err();
        assert_eq!(e.place, ProblemPlace::Settings);
        assert_eq!(e.kind, ProblemKind::UnknownAnimation { name: "NOPE".into() });
        assert!(e.to_string().starts_with("unknown RGB animation \"NOPE\""));
    }

    #[test]
    fn empty_key_actions_generate_without_error() {
        let layer = Layer { title: String::new(), position: 0, color: None, keys: vec![Key { tap: None, hold: None, ..Default::default() }; 52] };
        let l = Layout {
            hash_id: "h".into(),
            title: "t".into(),
            geometry: KeyboardModel::Voyager,
            revision: Revision {
                hash_id: "r".into(),
                title: String::new(),
                model: String::new(),
                created_at: String::new(),
                layers: vec![layer],
                qmk_version: String::new(),
                config: FirmwareConfig::default(),
                combos: vec![],
                swatch: vec![],
            },
            private: false,
        };
        let result = generate(&l);
        assert!(result.is_ok(), "empty key actions should generate without error");
        let sources = result.unwrap();
        // When a key has no tap and no hold, it generates KC_TRANSPARENT
        assert!(sources.keymap_c.contains("KC_TRANSPARENT"), "keymap.c should contain KC_TRANSPARENT for empty keys");
    }

    #[test]
    fn macro_with_steps_and_modifiers_produces_send_string() {
        let mut l = small_layout();
        l.revision.layers[0].keys[0] = Key {
            tap: Some(KeyAction { macro_: Some(Macro { steps: vec![
                MacroStep { code: "KC_A".into(), modifiers: vec![Modifier::LeftShift, Modifier::RightCtrl], delay_ms: 0 },
                MacroStep { code: "KC_B".into(), modifiers: vec![Modifier::LeftAlt], delay_ms: 100 },
            ], ..Default::default() }), ..Default::default() }),
            ..Default::default() };
        let result = generate(&l);
        assert!(result.is_ok(), "macro with steps and modifiers should generate");
        let sources = result.unwrap();
        // Should produce SEND_STRING with SS_ modifier wrappers
        assert!(sources.keymap_c.contains("SEND_STRING"), "keymap.c should contain SEND_STRING");
        assert!(sources.keymap_c.contains("SS_LSFT"), "keymap.c should contain SS_LSFT modifier wrapper");
        assert!(sources.keymap_c.contains("SS_RCTL"), "keymap.c should contain SS_RCTL modifier wrapper");
        assert!(sources.keymap_c.contains("SS_LALT"), "keymap.c should contain SS_LALT modifier wrapper");
    }

    #[test]
    fn tap_dance_key_produces_tap_dance_block() {
        let mut l = small_layout();
        // Key with tap dance: set double_tap with a non-transparent, non-no-op code (no macro_),
        // so is_dance returns true (dance_slot checks !is_transparent && !is_no_op)
        // and dance_action will proceed since macro_ is None
        l.revision.layers[0].keys[0] = Key {
            tap: Some(KeyAction { code: "KC_A".into(), layer: None, modifiers: vec![], ..Default::default() }),
            hold: None,
            double_tap: Some(KeyAction { code: "KC_B".into(), layer: None, modifiers: vec![], ..Default::default() }),
            tap_hold: None,
            ..Default::default() };
        let result = generate(&l);
        assert!(result.is_ok(), "tap dance key should generate");
        let sources = result.unwrap();
        // Should contain tap dance block
        assert!(sources.keymap_c.contains("tap_dance_actions"), "keymap.c should contain tap_dance_actions");
        assert!(sources.keymap_c.contains("on_dance_0"), "keymap.c should contain on_dance_0 function");
    }

    #[test]
    fn invalid_combo_reported_as_source_problem_not_panic() {
        let mut l = small_layout();
        // Invalid combo with key index out of range (3 valid indices, one out of range 52)
        // Voyager has 52 keys (indices 0-51), so index 52 is invalid
        l.revision.combos = vec![Combo { key_indices: vec![0, 1, 52], layer: 0, name: String::new(), trigger: Some(act("KC_B")) }];
        let result = generate(&l);
        // Should produce an error, not panic
        assert!(result.is_err(), "invalid combo should produce an error");
        let err = result.unwrap_err();
        // Should be a SourceProblem (ComboKeyMissing), not a panic
        assert_eq!(err.kind, ProblemKind::ComboKeyMissing { key: 52, layer: 0 });
    }

    #[test]
    fn special_chars_in_titles_or_names_do_not_break_generation() {
        let special_title = "Layer med\"io\"na\\ś".to_string();
        let layer = Layer { title: special_title.clone(), position: 0, color: None, keys: vec![key("KC_A"); 52] };
        let l = Layout {
            hash_id: "h".into(),
            title: "t".into(),
            geometry: KeyboardModel::Voyager,
            revision: Revision {
                hash_id: "r".into(),
                title: String::new(),
                model: String::new(),
                created_at: String::new(),
                layers: vec![layer],
                qmk_version: String::new(),
                config: FirmwareConfig::default(),
                combos: vec![],
                swatch: vec![],
            },
            private: false,
        };
        // Layer titles never reach the C sources, so odd characters cannot break them.
        let sources = generate(&l).unwrap();
        assert!(!sources.keymap_c.contains(&special_title));
        assert!(sources.keymap_c.contains("KC_A"));
    }

    #[test]
    fn hex_to_hsv_rejects_malformed_colours() {
        // Empty string without # returns ColourMissingHash (code processes hash prefix first)
        assert!(hex_to_hsv("").err().is_some(), "hex_to_hsv(\"\") should return an error");
        let empty_err = hex_to_hsv("").unwrap_err();
        // The code returns ColourMissingHash when # is missing, which is an error
        assert!(matches!(empty_err, ProblemKind::ColourMissingHash { .. }), "empty hex should be ColourMissingHash, got {:?}", empty_err);

        let malformed_cases = [
            ("#12", ProblemKind::ColourBadFormat { colour: "#12".into() }),
            ("#zzzzzz", ProblemKind::ColourNotHex { colour: "#zzzzzz".into() }),
            ("#ggg000", ProblemKind::ColourNotHex { colour: "#ggg000".into() }),
        ];
        for (hex, expected_kind) in malformed_cases {
            let result = hex_to_hsv(hex);
            assert!(result.is_err(), "hex_to_hsv({:?}) should return an error", hex);
            assert_eq!(result.unwrap_err(), expected_kind, "hex_to_hsv({:?}) should return {:?}", hex, expected_kind);
        }
        // Valid colours should still work
        assert_eq!(hex_to_hsv("#000000").unwrap(), (0, 0, 0));
        assert_eq!(hex_to_hsv("#FFFFFF").unwrap(), (0, 0, 255));
    }
}
