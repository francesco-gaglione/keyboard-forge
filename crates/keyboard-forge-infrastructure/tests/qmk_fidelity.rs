//! The generator's rules, checked on the demo layout: tap dances, dual function
//! keys, macros, colours, tapping terms and combos.

use keyboard_forge_domain::{generate, KeyAction, Layout};
use keyboard_forge_infrastructure::demo::demo_layout;
use keyboard_forge_infrastructure::oryx::mapping::layout_from_json;

fn reference() -> Layout {
    demo_layout()
}

#[test]
fn a_double_tap_makes_a_tap_dance() {
    let mut l = reference();
    let key = &mut l.revision.layers[0].keys[1]; // tap: KC_1
    key.double_tap = Some(KeyAction { code: "KC_A".into(), ..Default::default() });
    key.tap_hold = Some(KeyAction { code: "MO".into(), layer: Some(2), ..Default::default() });
    let s = generate(&l).unwrap();
    let c = &s.keymap_c;
    assert!(c.contains("TD(DANCE_0),") && c.contains("enum tap_dance_codes {\n  DANCE_0,\n};"));
    assert!(c.contains("case SINGLE_TAP: register_code16(KC_1); break;"));
    assert!(c.contains("case SINGLE_HOLD: register_code16(KC_1); break;"), "no hold: falls back to the tap");
    assert!(c.contains("case DOUBLE_TAP: register_code16(KC_A); break;"));
    assert!(c.contains("case DOUBLE_HOLD: layer_on(2); break;") && c.contains("case DOUBLE_HOLD: layer_off(2); break;"));
    assert!(c.contains("case DOUBLE_SINGLE_TAP: tap_code16(KC_1); register_code16(KC_1); break;"));
    assert!(c.contains("[DANCE_0] = ACTION_TAP_DANCE_FN_ADVANCED(on_dance_0, dance_0_finished, dance_0_reset),"));
    assert!(s.rules_mk.ends_with("TAP_DANCE_ENABLE = yes\n"));
    assert!(!generate(&reference()).unwrap().rules_mk.contains("TAP_DANCE"));

    l.revision.layers[0].keys[1].double_tap = Some(KeyAction { code: "RGB_VAI".into(), ..Default::default() });
    let err = generate(&l).unwrap_err().to_string();
    assert!(err.contains("layer 0, key 1") && err.contains("tap dance"), "{err}");
}

#[test]
fn other_models_are_refused() {
    let mut l = reference();
    l.geometry = keyboard_forge_domain::KeyboardModel::Moonlander;
    assert!(generate(&l).unwrap_err().to_string().contains("Voyager"));
}

// The tests below change the base layout: one layout can't tell a computed
// value from a fixed one.

fn act(code: &str) -> Option<KeyAction> {
    Some(KeyAction { code: code.into(), ..Default::default() })
}

#[test]
fn dual_function_key_follows_the_model() {
    let mut l = reference();
    let key = &mut l.revision.layers[0].keys[43]; // tap: KC_QUOTE
    key.tap = act("KC_DQUO");
    key.hold = Some(KeyAction { code: "MO".into(), layer: Some(2), ..Default::default() });
    let c = generate(&l).unwrap().keymap_c;
    assert!(c.contains("register_code16(KC_DQUO)") && c.contains("unregister_code16(KC_DQUO)"));
    assert!(c.contains("layer_on(2)") && c.contains("is_layer_locked(2)") && c.contains("layer_off(2)"));
    assert!(!c.contains("KC_QUOTE") && !c.contains("layer_on(1)"));
}

#[test]
fn shifted_tap_with_hold_never_becomes_lt_or_mt() {
    // LT/MT would compile and silently drop the shift.
    let mut l = reference();
    l.revision.layers[0].keys[12].tap = act("KC_EXLM");
    l.revision.layers[0].keys[12].hold = Some(KeyAction { code: "MO".into(), layer: Some(1), ..Default::default() });
    l.revision.layers[0].keys[13].tap = act("KC_DQUO"); // hold: left ctrl
    match generate(&l) {
        Err(_) => {}
        Ok(s) => assert!(!s.keymap_c.contains(", KC_EXLM)") && !s.keymap_c.contains(", KC_DQUO)")),
    }
}

#[test]
fn unknown_hold_is_refused_not_dropped() {
    let mut l = reference();
    l.revision.layers[0].keys[13].hold = act("KC_LCTRL"); // old Oryx name, unknown to QMK
    assert!(generate(&l).is_err());
}

#[test]
fn macro_colour_and_tapping_term_follow_the_model() {
    let mut l = reference();
    let keys = &mut l.revision.layers[0].keys;
    let step = keyboard_forge_domain::MacroStep { code: "KC_A".into(), modifiers: vec![keyboard_forge_domain::Modifier::LeftCtrl], delay_ms: 0 };
    let mac = keyboard_forge_domain::Macro { steps: vec![step], ..Default::default() };
    keys[37].tap = Some(KeyAction { macro_: Some(mac), ..Default::default() });
    keys[37].tap.as_mut().unwrap().macro_.as_mut().unwrap().steps[0].code = "KC_Z".into();
    keys[0].glow_color = Some("#FF0000".into());
    keys[43].tapping_term = Some(120);
    l.revision.config.per_key_tapping_term = true;
    l.revision.config.rgb_timeout = 7;
    let s = generate(&l).unwrap();
    assert!(s.keymap_c.contains("SEND_STRING(SS_LCTL(SS_TAP(X_Z)));"));
    assert!(s.keymap_c.contains("[0] = { {0,255,255}, {0,0,0},"));
    assert!(s.keymap_c.contains("return TAPPING_TERM -80;"));
    assert!(s.config_h.contains("#define RGB_MATRIX_TIMEOUT 420000"));
}

fn combo(keys: &[usize], layer: usize, trigger: Option<KeyAction>) -> keyboard_forge_domain::Combo {
    keyboard_forge_domain::Combo { key_indices: keys.to_vec(), layer, name: String::new(), trigger }
}

#[test]
fn combos_follow_the_oryx_reference_text() {
    let mut l = reference();
    // Keys 13 and 14 hold a modifier, key 12 a layer: the codes are the keymap's own.
    l.revision.layers[0].keys[14].hold = Some(KeyAction { code: "KC_LEFT_ALT".into(), ..Default::default() });
    l.revision.layers[0].keys[12].hold = Some(KeyAction { code: "MO".into(), layer: Some(1), ..Default::default() });
    let (a, b, lt) = (13, 14, 12);
    let gui_f20 = KeyAction { code: "KC_F20".into(), modifiers: vec![keyboard_forge_domain::Modifier::LeftGui], ..Default::default() };
    let tg = KeyAction { code: "TG".into(), layer: Some(2), ..Default::default() };
    l.revision.combos = vec![combo(&[a, b], 0, Some(gui_f20)), combo(&[0, 1, lt], 0, Some(tg))];
    let s = generate(&l).unwrap();
    let c = s.keymap_c;
    assert!(c.contains("};\n\nconst uint16_t PROGMEM combo0[] = { MT(MOD_LCTL, KC_A), MT(MOD_LALT, KC_S), COMBO_END};\n"), "{}", &c[c.find("combo0").unwrap_or(0)..][..300.min(c.len())]);
    assert!(c.contains("const uint16_t PROGMEM combo1[] = { KC_ESCAPE, KC_1, LT(1, KC_BSPC)"), "combo1");
    assert!(c.contains("COMBO_END};\n\ncombo_t key_combos[COMBO_COUNT] = {\n    COMBO(combo0, LGUI(KC_F20)),\n    COMBO(combo1, TG(2)),\n};\n\n\n"));
    assert!(s.config_h.contains("#define LAYER_STATE_8BIT\n#define COMBO_COUNT 2\n"));
    assert!(s.rules_mk.ends_with("COMBO_ENABLE = yes\n"));
    // Without combos nothing of this appears.
    let plain = generate(&reference()).unwrap();
    assert!(!plain.keymap_c.contains("COMBO") && !plain.config_h.contains("COMBO") && !plain.rules_mk.contains("COMBO"));
}

#[test]
fn combo_problems_are_clear() {
    use keyboard_forge_domain::qmk_source::combo_problem;
    let tg = || act("KC_A");
    let cases: Vec<(keyboard_forge_domain::Combo, &str)> = vec![
        (combo(&[1], 0, tg()), "needs 2 to 6 keys"),
        (combo(&[1, 2, 3, 6, 7, 8, 9], 0, tg()), "needs 2 to 6 keys"),
        (combo(&[1, 1], 0, tg()), "repeated"),
        (combo(&[1, 99], 0, tg()), "does not exist"),
        (combo(&[1, 2], 99, tg()), "layer 99 does not exist"),
        (combo(&[1, 2], 0, None), "no action"),
        (combo(&[1, 2], 0, Some(KeyAction { macro_: Some(Default::default()), ..Default::default() })), "macro"),
    ];
    for (c, want) in cases {
        let mut l = reference();
        l.revision.combos = vec![c];
        let err = generate(&l).unwrap_err().to_string();
        assert!(err.starts_with("combo 0: ") && err.contains(want), "{err}");
        let p = combo_problem(&l, 0).unwrap().to_string();
        assert!(p.contains(want) && !p.starts_with("combo"), "{p}");
    }
    // Transparent and tap dance keys.
    let mut l = reference();
    let n = l.revision.layers[0].keys.len();
    l.revision.layers[0].keys[2] = Default::default();
    l.revision.layers[0].keys[3].double_tap = act("KC_B");
    for (k, want) in [(2, "transparent"), (3, "tap dance")] {
        l.revision.combos = vec![combo(&[1, k], 0, tg())];
        assert!(generate(&l).unwrap_err().to_string().contains(want));
    }
    l.revision.combos = vec![combo(&[1, 4], 0, tg())];
    assert_eq!(combo_problem(&l, 0), None);
    assert!(combo_problem(&l, 1).is_some() && n == 52);
}

#[test]
fn combos_round_trip_and_read_both_trigger_forms() {
    use keyboard_forge_infrastructure::oryx::mapping::layout_to_json;
    let mut l = reference();
    l.revision.combos = vec![combo(&[1, 2], 0, act("KC_A"))];
    assert_eq!(layout_from_json(&layout_to_json(&l)).unwrap(), l);
    let mut v = layout_to_json(&l);
    v["revision"]["combos"][0]["trigger"] = serde_json::json!({ "tap": { "code": "KC_B" }, "hold": null });
    assert_eq!(layout_from_json(&v).unwrap().revision.combos[0].trigger, act("KC_B"));
}

#[test]
fn autoshift_adds_its_lines() {
    let mut l = reference();
    let c = &mut l.revision.config;
    c.autoshift = true;
    c.autoshift_timeout = 185;
    c.autoshift_enable_special = false;
    c.autoshift_enable_numeric = false;
    c.autoshift_enable_tab = true;
    let s = generate(&l).unwrap();
    assert!(s.config_h.contains("#define AUTO_SHIFT_TIMEOUT 185\n#define NO_AUTO_SHIFT_SPECIAL\n#define NO_AUTO_SHIFT_NUMERIC\n#define NAVIGATOR_SCROLL_DIVIDER"), "{}", s.config_h);
    assert!(!s.config_h.contains("NO_AUTO_SHIFT_TAB"));
    assert!(s.rules_mk.ends_with("AUTO_SHIFT_ENABLE = yes\n"));
}

#[test]
fn disabled_animations_are_undefined_in_order() {
    let mut l = reference();
    l.revision.config.disabled_animations = vec!["SPLASH".into(), "BREATHING".into()];
    let h = generate(&l).unwrap().config_h;
    assert!(h.ends_with("#define RGB_MATRIX_STARTUP_SPD 60\n\n#undef ENABLE_RGB_MATRIX_BREATHING\n#undef ENABLE_RGB_MATRIX_SPLASH\n"), "{h}");
    l.revision.config.disabled_animations = vec!["NOPE".into()];
    assert!(generate(&l).unwrap_err().to_string().contains("NOPE"));
}
