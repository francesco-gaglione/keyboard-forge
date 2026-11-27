//! Oryx JSON → domain layout. Kept apart so the domain never sees JSON.

use keyboard_forge_domain::{
    Combo, FirmwareConfig, Key, KeyAction, KeyboardModel, Layer, Layout, Macro, MacroStep, Modifier, Revision,
};
use serde_json::Value;

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn opt_text(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

const MODIFIER_KEYS: [(Modifier, &str); 8] = [
    (Modifier::LeftCtrl, "leftCtrl"),
    (Modifier::LeftShift, "leftShift"),
    (Modifier::LeftAlt, "leftAlt"),
    (Modifier::LeftGui, "leftGui"),
    (Modifier::RightCtrl, "rightCtrl"),
    (Modifier::RightShift, "rightShift"),
    (Modifier::RightAlt, "rightAlt"),
    (Modifier::RightGui, "rightGui"),
];

/// Oryx sends modifiers as `{leftAlt: true, ...}` or `null`.
fn modifiers(v: &Value) -> Vec<Modifier> {
    MODIFIER_KEYS.iter().filter(|(_, k)| v[*k].as_bool().unwrap_or(false)).map(|(m, _)| *m).collect()
}

fn modifiers_json(mods: &[Modifier]) -> Value {
    let mut map = serde_json::Map::new();
    for (m, k) in MODIFIER_KEYS {
        map.insert(k.to_string(), Value::Bool(mods.contains(&m)));
    }
    Value::Object(map)
}

fn uint(v: &Value) -> u32 {
    v.as_u64().unwrap_or(0) as u32
}

fn macro_from(v: &Value) -> Option<Macro> {
    if v.is_null() {
        return None;
    }
    let steps = v["keys"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|s| s["code"].as_str().unwrap_or_default() != "KC_TRANSPARENT")
                .map(|s| MacroStep { code: text(&s["code"]), modifiers: modifiers(&s["modifiers"]), delay_ms: uint(&s["delay"]) })
                .collect()
        })
        .unwrap_or_default();
    Some(Macro {
        name: opt_text(&v["name"]),
        steps,
        apply_alt: v["applyAlt"].as_bool().unwrap_or(false),
        end_enter: v["endEnter"].as_bool().unwrap_or(false),
    })
}

fn macro_json(m: &Macro) -> Value {
    let keys: Vec<Value> = m
        .steps
        .iter()
        .map(|s| serde_json::json!({ "code": s.code, "delay": s.delay_ms, "modifiers": modifiers_json(&s.modifiers) }))
        .collect();
    serde_json::json!({ "keys": keys, "name": m.name, "applyAlt": m.apply_alt, "endEnter": m.end_enter })
}

fn action(v: &Value) -> Option<KeyAction> {
    if v.is_null() {
        return None;
    }
    let code = text(&v["code"]);
    let macro_ = macro_from(&v["macro"]);
    if code.is_empty() && macro_.is_none() {
        return None;
    }
    Some(KeyAction {
        code,
        layer: v["layer"].as_u64().map(|l| l as usize),
        modifiers: modifiers(&v["modifiers"]),
        macro_,
        description: opt_text(&v["description"]),
    })
}

fn key(v: &Value) -> Key {
    Key {
        tap: action(&v["tap"]),
        hold: action(&v["hold"]),
        double_tap: action(&v["doubleTap"]),
        tap_hold: action(&v["tapHold"]),
        custom_label: opt_text(&v["customLabel"]),
        glow_color: opt_text(&v["glowColor"]),
        tapping_term: v["tappingTerm"].as_u64().map(|t| t as u32),
    }
}

fn keys(v: &Value) -> Vec<Key> {
    // `keys` is a JSON scalar: an array, or sometimes a string holding one.
    let owned;
    let arr = match v {
        Value::String(s) => {
            owned = serde_json::from_str::<Value>(s).unwrap_or(Value::Null);
            &owned
        }
        other => other,
    };
    arr.as_array().map(|a| a.iter().map(key).collect()).unwrap_or_default()
}

fn action_json(a: &Option<KeyAction>) -> Value {
    match a {
        None => Value::Null,
        Some(a) => serde_json::json!({
            "code": a.code,
            "layer": a.layer,
            "modifiers": modifiers_json(&a.modifiers),
            "macro": a.macro_.as_ref().map(macro_json),
            "description": a.description,
        }),
    }
}

fn config_json(c: &FirmwareConfig) -> Value {
    serde_json::json!({
        "usint": c.usint,
        "autoshift": c.autoshift,
        "rgbBriStep": c.rgb_bri_step,
        "rgbTimeout": c.rgb_timeout,
        "autoshiftTimeout": c.autoshift_timeout,
        "perKeyTappingTerm": c.per_key_tapping_term,
        "autoshiftEnableTab": c.autoshift_enable_tab,
        "disabledAnimations": c.disabled_animations,
        "autoshiftEnableNumeric": c.autoshift_enable_numeric,
        "autoshiftEnableSpecial": c.autoshift_enable_special,
    })
}

fn config_from(v: &Value) -> FirmwareConfig {
    let flag = |k: &str| v[k].as_bool().unwrap_or(false);
    FirmwareConfig {
        usint: flag("usint"),
        autoshift: flag("autoshift"),
        rgb_bri_step: uint(&v["rgbBriStep"]),
        rgb_timeout: uint(&v["rgbTimeout"]),
        autoshift_timeout: uint(&v["autoshiftTimeout"]),
        per_key_tapping_term: flag("perKeyTappingTerm"),
        autoshift_enable_tab: flag("autoshiftEnableTab"),
        disabled_animations: v["disabledAnimations"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_default(),
        autoshift_enable_numeric: flag("autoshiftEnableNumeric"),
        autoshift_enable_special: flag("autoshiftEnableSpecial"),
    }
}

fn combos_from(v: &Value) -> Vec<Combo> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|c| Combo {
                    key_indices: c["keyIndices"]
                        .as_array()
                        .map(|i| i.iter().filter_map(|x| x.as_u64().map(|x| x as usize)).collect())
                        .unwrap_or_default(),
                    layer: c["layerIdx"].as_u64().unwrap_or(0) as usize,
                    name: text(&c["name"]),
                    // Oryx sends a flat action, or a whole key (`{tap, hold}`).
                    trigger: action(if c["trigger"]["tap"].is_object() { &c["trigger"]["tap"] } else { &c["trigger"] }),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Domain layout → the same JSON shape Oryx sends (used for drafts).
pub fn layout_to_json(l: &Layout) -> Value {
    let layers: Vec<Value> = l
        .revision
        .layers
        .iter()
        .map(|layer| {
            let keys: Vec<Value> = layer
                .keys
                .iter()
                .map(|k| {
                    serde_json::json!({
                        "tap": action_json(&k.tap),
                        "hold": action_json(&k.hold),
                        "doubleTap": action_json(&k.double_tap),
                        "tapHold": action_json(&k.tap_hold),
                        "customLabel": k.custom_label,
                        "glowColor": k.glow_color,
                        "tappingTerm": k.tapping_term,
                    })
                })
                .collect();
            serde_json::json!({ "title": layer.title, "position": layer.position, "color": layer.color, "keys": keys })
        })
        .collect();
    serde_json::json!({
        "hashId": l.hash_id,
        "title": l.title,
        "geometry": l.geometry.id(),
        "privacy": if l.private { "private" } else { "public" },
        "revision": {
            "hashId": l.revision.hash_id,
            "title": l.revision.title,
            "model": l.revision.model,
            "createdAt": l.revision.created_at,
            "layers": layers,
            "qmkVersion": l.revision.qmk_version,
            "config": config_json(&l.revision.config),
            "swatch": { "colors": l.revision.swatch },
            "combos": l.revision.combos.iter().map(|c| serde_json::json!({
                "keyIndices": c.key_indices,
                "layerIdx": c.layer,
                "name": c.name,
                "trigger": action_json(&c.trigger),
            })).collect::<Vec<_>>(),
        }
    })
}

pub fn layout_from_json(v: &Value) -> Result<Layout, String> {
    let rev = &v["revision"];
    if rev.is_null() {
        return Err("the layout has no revision".into());
    }
    let mut layers: Vec<Layer> = rev["layers"]
        .as_array()
        .map(|ls| {
            ls.iter()
                .enumerate()
                .map(|(i, l)| Layer {
                    title: text(&l["title"]),
                    position: l["position"].as_u64().map(|p| p as usize).unwrap_or(i),
                    color: opt_text(&l["color"]),
                    keys: keys(&l["keys"]),
                })
                .collect()
        })
        .unwrap_or_default();
    layers.sort_by_key(|l| l.position);
    let model = text(&rev["model"]);
    let geometry = KeyboardModel::from_id(&text(&v["geometry"]));
    Ok(Layout {
        hash_id: text(&v["hashId"]),
        title: text(&v["title"]),
        geometry: if geometry == KeyboardModel::Unknown { KeyboardModel::from_id(&model) } else { geometry },
        private: text(&v["privacy"]) == "private",
        revision: Revision {
            hash_id: text(&rev["hashId"]),
            title: text(&rev["title"]),
            model,
            created_at: text(&rev["createdAt"]),
            layers,
            qmk_version: text(&rev["qmkVersion"]),
            config: config_from(&rev["config"]),
            combos: combos_from(&rev["combos"]),
            swatch: rev["swatch"]["colors"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                .unwrap_or_default(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_a_layout() {
        let l = crate::demo::demo_layout();
        let back = layout_from_json(&layout_to_json(&l)).unwrap();
        assert_eq!(back, l);
    }

    #[test]
    fn maps_a_layout() {
        let v: Value = serde_json::json!({
            "hashId": "abc", "title": "My Layout", "geometry": "voyager", "privacy": "public",
            "revision": { "hashId": "r1", "model": "v1", "layers": [
                { "title": "Base", "position": 0, "color": null, "keys": [
                    { "tap": { "code": "KC_Q" }, "hold": null },
                    { "tap": { "code": "MO", "layer": 1 } }
                ]},
                { "title": "", "position": 1, "keys": "[{\"tap\":{\"code\":\"KC_1\"}}]" }
            ]}
        });
        let l = layout_from_json(&v).unwrap();
        assert_eq!(l.geometry, KeyboardModel::Voyager);
        assert_eq!(l.layer_count(), 2);
        assert_eq!(l.revision.layers[0].keys[1].tap.as_ref().unwrap().layer, Some(1));
        assert_eq!(l.revision.layers[1].keys[0].labels().main, "1");
        assert_eq!(l.layer_title(1), "Layer 1");
    }

    #[test]
    fn malformed_json_does_not_panic() {
        assert!(layout_from_json(&Value::Null).is_err());
        assert!(layout_from_json(&serde_json::json!([1, 2])).is_err());
        let v = serde_json::json!({
            "revision": { "layers": [1, "x", { "position": -1, "keys": "not json" },
                { "position": 1e30, "keys": [null, 5, { "tap": [], "hold": { "layer": 1e30, "code": 3 } }] }],
              "combos": [null, { "keyIndices": "x", "trigger": 7 }], "swatch": 4, "config": [] }
        });
        let l = layout_from_json(&v).unwrap();
        assert_eq!(l.revision.layers.len(), 4);
        assert!(layout_from_json(&serde_json::json!({ "revision": { "layers": {} } })).unwrap().revision.layers.is_empty());
    }
}
