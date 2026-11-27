//! Everything the editor can put on a key, generated and (ignored, slow) built
//! with the real QMK. Run the slow one with
//! `cargo test --offline -p keyboard-forge-infrastructure -- --ignored`.

use keyboard_forge_application::ports::FirmwareBuilder;
use keyboard_forge_infrastructure::demo::demo_layout;
use keyboard_forge_infrastructure::qmk::QmkBuilder;

/// Builds share QMK's keymap and `.build` folders: one at a time.
static QMK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The demo layout, stretched to 7 layers, with, from layer 1 on, everything the editor can put
/// on a key: every catalog code, each with a modifier, the layer keys and the
/// two kinds of hold.
fn editor_showcase() -> keyboard_forge_domain::Layout {
    use keyboard_forge_domain::editing::{apply, KeyChoice, KeyEdit};
    use keyboard_forge_domain::keycodes::{catalog, LAYER_CODES};
    use keyboard_forge_domain::layout::Modifier;

    let mut layout = demo_layout();
    layout.revision.config.per_key_tapping_term = true;
    while layout.revision.layers.len() < 7 {
        let mut extra = layout.revision.layers[1].clone();
        extra.position = layout.revision.layers.len();
        extra.title = format!("Layer {}", extra.position);
        layout.revision.layers.push(extra);
    }

    let code = |c: &str| KeyEdit::SetTap(KeyChoice::Code(c.to_string()));
    let mut edits: Vec<Vec<KeyEdit>> = Vec::new();
    for group in catalog() {
        for c in group.codes {
            edits.push(vec![code(c)]);
        }
    }
    for (i, m) in Modifier::ALL.into_iter().enumerate() {
        edits.push(vec![code("KC_C"), KeyEdit::SetTapModifiers(vec![m])]);
        edits.push(vec![code("KC_F5"), KeyEdit::SetTapModifiers(vec![m, Modifier::ALL[(i + 1) % 8]])]);
    }
    for (c, _) in LAYER_CODES {
        edits.push(vec![KeyEdit::SetTap(KeyChoice::Layer { code: c.to_string(), layer: 2 })]);
    }
    for c in catalog().iter().find(|g| g.name == "Modifiers").unwrap().codes {
        edits.push(vec![code("KC_A"), KeyEdit::SetHold(Some(KeyChoice::Code(c.to_string())))]);
    }
    edits.push(vec![code("KC_B"), KeyEdit::SetHold(Some(KeyChoice::Layer { code: "MO".into(), layer: 3 }))]);
    // Forge's own overlay action, as tap and as hold.
    edits.push(vec![code("FORGE_OVERLAY")]);
    edits.push(vec![KeyEdit::SetHold(Some(KeyChoice::Code("FORGE_OVERLAY".into())))]);

    // Tap dances: codes, modifiers, the three layer actions, a tapping term.
    let layer = |code: &str, layer| Some(KeyChoice::Layer { code: code.to_string(), layer });
    let key = |c: &str| Some(KeyChoice::Code(c.to_string()));
    edits.push(vec![code("KC_A"), KeyEdit::SetDoubleTap(key("KC_ESCAPE"))]);
    edits.push(vec![code("KC_B"), KeyEdit::SetTapModifiers(vec![Modifier::LeftCtrl]), KeyEdit::SetHold(key("KC_LEFT_SHIFT")), KeyEdit::SetDoubleTap(key("US_EACU")), KeyEdit::SetTapHold(layer("MO", 2)), KeyEdit::SetTappingTerm(Some(250))]);
    edits.push(vec![code("KC_C"), KeyEdit::SetHold(layer("MO", 1)), KeyEdit::SetDoubleTap(layer("TG", 3)), KeyEdit::SetTapHold(layer("TO", 0))]);
    edits.push(vec![KeyEdit::SetTap(KeyChoice::Layer { code: "TG".into(), layer: 2 }), KeyEdit::SetDoubleTap(key("KC_ENTER"))]);

    // Macros: every code a step can tap, typed text, several modifiers on a step.
    let mut all = Vec::new();
    for c in catalog().iter().flat_map(|g| g.codes).filter(|c| keyboard_forge_domain::qmk_source::is_macro_step(c)) {
        all.push(keyboard_forge_domain::MacroStep { code: c.to_string(), modifiers: vec![], delay_ms: 0 });
    }
    all[0].modifiers = vec![Modifier::LeftCtrl, Modifier::RightAlt];
    let typed = keyboard_forge_domain::editing::text_to_steps("Ciao, mondo! (1+1)").unwrap();
    for steps in [all, typed] {
        edits.push(vec![KeyEdit::SetMacro(Some(keyboard_forge_domain::Macro { steps, ..Default::default() }))]);
    }

    let slots = layout.revision.layers.iter().skip(1).map(|l| l.keys.len()).sum::<usize>();
    assert!(edits.len() <= slots, "{} edits for {slots} keys", edits.len());
    let mut keys = layout.revision.layers.iter_mut().skip(1).flat_map(|l| l.keys.iter_mut());
    for steps in &edits {
        let key = keys.next().unwrap();
        *key = Default::default();
        for e in steps {
            apply(key, e);
        }
        assert_eq!(keyboard_forge_domain::qmk_source::key_problem(key), None, "{steps:?}");
    }

    // Combos on layer 0 (untouched above): MT keys with a modifier output, a LT key with a layer toggle.
    let out = |code: &str, layer, modifiers| Some(keyboard_forge_domain::KeyAction { code: code.into(), layer, modifiers, ..Default::default() });
    layout.revision.combos = vec![
        keyboard_forge_domain::Combo { key_indices: vec![4, 5], layer: 0, name: "gui".into(), trigger: out("KC_F20", None, vec![Modifier::LeftGui]) },
        keyboard_forge_domain::Combo { key_indices: vec![6, 1, 12], layer: 0, name: "toggle".into(), trigger: out("TG", Some(2), vec![]) },
        keyboard_forge_domain::Combo { key_indices: vec![2, 3], layer: 0, name: "overlay".into(), trigger: out("FORGE_OVERLAY", None, vec![]) },
    ];
    // Autoshift, two disabled animations, colours per key and per layer.
    let c = &mut layout.revision.config;
    c.autoshift = true;
    c.autoshift_timeout = 150;
    c.autoshift_enable_numeric = false;
    c.autoshift_enable_special = false;
    c.disabled_animations = vec!["BREATHING".into(), "SOLID_SPLASH".into()];
    layout.revision.layers[1].color = Some("#3366cc".into());
    layout.revision.layers[2].color = Some("#ff8800".into());
    layout.revision.layers[1].keys[0].glow_color = Some("#00ff88".into());
    layout.revision.layers[2].keys[3].glow_color = Some("#aa22ee".into());
    // A layer added at the end, and a reorder that moves layer 2, which the keys and the
    // combo above point at: the references must follow it.
    keyboard_forge_domain::layers::add_layer(&mut layout, "Nuovo").unwrap();
    keyboard_forge_domain::layers::move_layer(&mut layout, 2, 5).unwrap();
    assert_eq!(layout.revision.combos[1].trigger.as_ref().unwrap().layer, Some(5));
    for i in 0..3 {
        assert_eq!(keyboard_forge_domain::qmk_source::combo_problem(&layout, i), None);
    }
    layout
}

#[test]
fn everything_the_editor_offers_generates() {
    let c = keyboard_forge_domain::generate(&editor_showcase()).unwrap().keymap_c;
    for expected in ["KC_BSPC,", "LCTL(KC_C)", "LGUI(LALT(KC_F5))", "TT(5)", "MT(MOD_RGUI, KC_A)", "LT(2, KC_B)", "SS_RALT(SS_LCTL(SS_TAP(X_A)))", "TD(DANCE_3)", "case TD(DANCE_1):", "register_code16(LCTL(KC_B))", "SS_LSFT(SS_TAP(X_C))SS_DELAY(10)  SS_TAP(X_I)", "COMBO(combo0, LGUI(KC_F20)),", "COMBO(combo1, TG(5)),", "COMBO(combo2, FORGE_OVERLAY),", "case FORGE_OVERLAY:", "event[0] = 0xF0;"] {
        assert!(c.contains(expected), "{expected}");
    }
    let s = keyboard_forge_domain::generate(&editor_showcase()).unwrap();
    assert!(s.config_h.contains("#define AUTO_SHIFT_TIMEOUT 150\n#define NO_AUTO_SHIFT_SPECIAL\n#define NO_AUTO_SHIFT_NUMERIC\n"));
    assert!(s.config_h.contains("#undef ENABLE_RGB_MATRIX_BREATHING\n#undef ENABLE_RGB_MATRIX_SOLID_SPLASH\n"));
    assert!(s.rules_mk.contains("AUTO_SHIFT_ENABLE = yes"));
}

/// Checks the catalog's names against the real QMK: a wrong one fails to compile.
#[test]
#[ignore]
fn everything_the_editor_offers_compiles() {
    let _one = QMK.lock().unwrap_or_else(|e| e.into_inner());
    let sources = keyboard_forge_domain::generate(&editor_showcase()).unwrap();
    let work = std::env::temp_dir().join("keyboard-forge-qmk-showcase-test");
    let data = dirs::data_dir().unwrap().join("keyboard-forge");
    let builder = QmkBuilder::new(work, data);
    builder.check().unwrap();
    let out = builder.build("zsa/voyager", &sources, &mut |_| {}).unwrap();
    assert!(std::fs::metadata(out).unwrap().len() > 40_000);
}
