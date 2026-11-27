//! The Oryx mapping: layouts survive a round trip through the draft JSON, and
//! the layout cache ignores copies saved by an older query.

use keyboard_forge_domain::{KeyAction, Layout};
use keyboard_forge_infrastructure::demo::demo_layout;
use keyboard_forge_infrastructure::oryx::mapping::{layout_from_json, layout_to_json};
use keyboard_forge_infrastructure::oryx::OryxClient;

#[test]
fn demo_layout_survives_a_draft_round_trip() {
    let l = demo_layout();
    assert_eq!(layout_from_json(&layout_to_json(&l)).unwrap(), l);
}

#[test]
fn round_trip_keeps_combos() {
    let mut l: Layout = demo_layout();
    l.revision.combos.push(keyboard_forge_domain::Combo {
        key_indices: vec![3, 4],
        layer: 1,
        name: "esc".into(),
        trigger: Some(KeyAction { code: "KC_ESCAPE".into(), ..Default::default() }),
    });
    assert_eq!(layout_from_json(&layout_to_json(&l)).unwrap(), l);
}

#[test]
fn cache_from_the_old_query_is_ignored() {
    let dir = std::env::temp_dir().join(format!("keyboard-forge-cache-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let client = OryxClient::new(Some(dir.clone()));

    let mut current = layout_to_json(&demo_layout());
    current["revision"]["qmkVersion"] = serde_json::json!("25.0");
    let mut old = current.clone();
    old["revision"].as_object_mut().unwrap().remove("qmkVersion");
    std::fs::write(dir.join("demo1.json"), old.to_string()).unwrap();
    assert!(client.read_cache("demo1").is_none());

    std::fs::write(dir.join("demo1.json"), current.to_string()).unwrap();
    assert!(client.read_cache("demo1").is_some());
    let _ = std::fs::remove_dir_all(dir);
}
