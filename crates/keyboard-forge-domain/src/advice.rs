//! Ergonomic advice from a layout and its heatmap (rules 1-6 below, with
//! fixed thresholds). Pure functions, no I/O.
//!
//! 1. Frequent key (>= 3% of its layer) on an awkward position, swapped with
//!    the least used comfortable key that has under half its presses. Keys
//!    whose tap is a letter are left out on both sides: letters stay where
//!    the alphabet layout puts them.
//! 2. Key with an action and 0 presses in a layer with >= 500 presses.
//! 3. Finger over 15% (little finger) or 25% (others) of all presses; hand
//!    over 60%.
//! 4. Layer other than the base one with under 1% of all presses.
//!
//! 5. Two different keys (different index, any layers) on the same finger of
//!    the same hand pressed one after the other: both directions A->B and
//!    B->A add up into one advice; needs >= 20 occurrences and >= 1% of all
//!    pairs. Thumbs are excluded: the thumb moves freely between its two keys,
//!    so alternating them is not a strain.
//! 6. A layer key (any action of the key, tap or hold, targets a layer)
//!    followed by a key of the same hand at >= 2 rows from the home row; needs
//!    >= 20 occurrences and >= 2% of the pairs that start at that layer key.
//!
//! No advice when all layers together have under 1000 presses. Order: by rule,
//! then layer, then index (rules 5-6: first key's layer and index, then the
//! second's).

use crate::fingers::{voyager_finger, Finger, Hand};
use crate::heatmap::{Heatmap, StrokeKey};
use crate::keycodes::{self, Category};
use crate::layout::{KeyKind, Layout};
use std::collections::{BTreeMap, BTreeSet};

/// Below this many presses (all layers) there is no advice.
pub const MIN_TOTAL_PRESSES: u64 = 1000;
/// Rule 2: minimum presses of the layer.
pub const MIN_LAYER_PRESSES: u64 = 500;

#[derive(Debug, Clone, PartialEq)]
pub enum Advice {
    /// Rule 1: swap a frequent awkward key with a rarely used comfortable one.
    SwapKeys { layer: usize, from: usize, to: usize, from_count: u32, to_count: u32 },
    /// Rule 2: key with an action never pressed.
    UnusedKey { layer: usize, index: usize },
    /// Rule 3: one finger carries too much.
    FingerOverload { hand: Hand, finger: Finger, share_percent: f32 },
    /// Rule 3: one hand carries too much.
    HandOverload { hand: Hand, share_percent: f32 },
    /// Rule 4: layer almost never used.
    IdleLayer { layer: usize, share_percent: f32 },
    /// Rule 5: two keys on the same finger pressed in sequence (`a` < `b` as
    /// (layer, index)); `count` sums both directions.
    SameFingerPair { a: StrokeKey, b: StrokeKey, hand: Hand, finger: Finger, count: u32 },
    /// Rule 6: a layer key followed by a far key of the same hand.
    LayerKeyReach { layer: usize, index: usize, far_layer: usize, far_index: usize, count: u32 },
}

fn percent(part: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (part as f64 * 100.0 / total as f64) as f32
    }
}

fn layer_total(keys: &[u32]) -> u64 {
    keys.iter().map(|&c| c as u64).sum()
}

/// Rules 1-6. Empty under 1000 presses in total.
pub fn advise(layout: &Layout, heatmap: &Heatmap) -> Vec<Advice> {
    let totals: Vec<u64> = heatmap.keys.iter().map(|l| layer_total(l)).collect();
    let total: u64 = totals.iter().sum();
    if total < MIN_TOTAL_PRESSES {
        return Vec::new();
    }
    let mut out = Vec::new();
    swap_keys(layout, heatmap, &totals, &mut out);
    unused_keys(layout, heatmap, &totals, &mut out);
    overloads(heatmap, total, &mut out);
    idle_layers(&totals, total, &mut out);
    same_finger_pairs(heatmap, &mut out);
    layer_key_reach(layout, heatmap, &mut out);
    out
}

/// Minimum occurrences for rules 5 and 6.
pub const MIN_PAIR_COUNT: u64 = 20;

fn same_finger_pairs(heatmap: &Heatmap, out: &mut Vec<Advice>) {
    let all = heatmap.pairs_total();
    let mut sums: BTreeMap<(StrokeKey, StrokeKey), u64> = BTreeMap::new();
    for (from, to, n) in heatmap.pairs() {
        if from.1 == to.1 {
            continue;
        }
        let (Some(f), Some(t)) = (voyager_finger(from.1), voyager_finger(to.1)) else { continue };
        if f.hand != t.hand || f.finger != t.finger || f.finger == Finger::Thumb {
            continue;
        }
        let key = if from <= to { (from, to) } else { (to, from) };
        *sums.entry(key).or_default() += n as u64;
    }
    for ((a, b), n) in sums {
        if n >= MIN_PAIR_COUNT && n * 100 >= all {
            let kf = voyager_finger(a.1).expect("checked above");
            out.push(Advice::SameFingerPair {
                a,
                b,
                hand: kf.hand,
                finger: kf.finger,
                count: n.min(u32::MAX as u64) as u32,
            });
        }
    }
}

fn layer_key_reach(layout: &Layout, heatmap: &Heatmap, out: &mut Vec<Advice>) {
    let is_layer_key = |(layer, index): StrokeKey| {
        layout
            .layer(layer)
            .and_then(|l| l.keys.get(index))
            .is_some_and(|k| k.actions().any(|a| a.layer.is_some()))
    };
    // BTreeMap order: first key (layer, index), then second.
    for (from, to, n) in heatmap.pairs() {
        let (Some(f), Some(t)) = (voyager_finger(from.1), voyager_finger(to.1)) else { continue };
        if f.hand != t.hand || t.row < 2 || !is_layer_key(from) {
            continue;
        }
        let n = n as u64;
        if n >= MIN_PAIR_COUNT && n * 100 >= heatmap.pairs_from_total(from) * 2 {
            out.push(Advice::LayerKeyReach {
                layer: from.0,
                index: from.1,
                far_layer: to.0,
                far_index: to.1,
                count: n as u32,
            });
        }
    }
}

/// True when the key's tap types a letter (A-Z): rule 1 never moves it.
fn is_letter(layout: &Layout, layer: usize, index: usize) -> bool {
    layout
        .layer(layer)
        .and_then(|l| l.keys.get(index))
        .and_then(|k| k.tap.as_ref())
        .is_some_and(|t| t.layer.is_none() && keycodes::category(&t.code) == Category::Letter)
}

fn swap_keys(layout: &Layout, heatmap: &Heatmap, totals: &[u64], out: &mut Vec<Advice>) {
    for (layer, keys) in heatmap.keys.iter().enumerate() {
        let layer_sum = totals[layer];
        let mut awkward: Vec<(usize, u32)> = keys
            .iter()
            .enumerate()
            .filter(|&(i, &c)| {
                c > 0
                    && c as u64 * 100 >= layer_sum * 3
                    && voyager_finger(i).is_some_and(|f| f.is_awkward())
                    && !is_letter(layout, layer, i)
            })
            .map(|(i, &c)| (i, c))
            .collect();
        awkward.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut used = BTreeSet::new();
        for (from, from_count) in awkward {
            let best = keys
                .iter()
                .enumerate()
                .filter(|&(i, &c)| {
                    !used.contains(&i)
                        && (c as u64) * 2 < from_count as u64
                        && voyager_finger(i).is_some_and(|f| !f.is_awkward())
                        && !is_letter(layout, layer, i)
                })
                .min_by_key(|&(i, &c)| (c, i));
            if let Some((to, &to_count)) = best {
                used.insert(to);
                out.push(Advice::SwapKeys { layer, from, to, from_count, to_count });
            }
        }
    }
}

fn unused_keys(layout: &Layout, heatmap: &Heatmap, totals: &[u64], out: &mut Vec<Advice>) {
    for (layer, keys) in heatmap.keys.iter().enumerate() {
        if totals[layer] < MIN_LAYER_PRESSES {
            continue;
        }
        let Some(l) = layout.layer(layer) else { continue };
        for (index, &count) in keys.iter().enumerate() {
            if count != 0 {
                continue;
            }
            let has_action = l
                .keys
                .get(index)
                .is_some_and(|k| !matches!(k.kind(), KeyKind::Disabled | KeyKind::Transparent));
            if has_action {
                out.push(Advice::UnusedKey { layer, index });
            }
        }
    }
}

fn overloads(heatmap: &Heatmap, total: u64, out: &mut Vec<Advice>) {
    let mut fingers: BTreeMap<(Hand, Finger), u64> = BTreeMap::new();
    let mut hands: BTreeMap<Hand, u64> = BTreeMap::new();
    for layer in &heatmap.keys {
        for (index, &count) in layer.iter().enumerate() {
            if let Some(kf) = voyager_finger(index) {
                *fingers.entry((kf.hand, kf.finger)).or_default() += count as u64;
                *hands.entry(kf.hand).or_default() += count as u64;
            }
        }
    }
    for (&(hand, finger), &count) in &fingers {
        let limit = if finger == Finger::Pinky { 15 } else { 25 };
        if count * 100 > total * limit {
            out.push(Advice::FingerOverload { hand, finger, share_percent: percent(count, total) });
        }
    }
    for (&hand, &count) in &hands {
        if count * 100 > total * 60 {
            out.push(Advice::HandOverload { hand, share_percent: percent(count, total) });
        }
    }
}

fn idle_layers(totals: &[u64], total: u64, out: &mut Vec<Advice>) {
    for (layer, &t) in totals.iter().enumerate().skip(1) {
        if t * 100 < total {
            out.push(Advice::IdleLayer { layer, share_percent: percent(t, total) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Key, KeyAction, Layer, Revision};
    use crate::model::KeyboardModel;

    const AWKWARD: usize = 1; // left pinky, row 2 away: awkward
    const AWKWARD2: usize = 0; // left corner: awkward
    const COMFY: usize = 15; // home row, checked in comfy_keys_are_comfy
    const COMFY2: usize = 16;

    fn key() -> Key {
        Key { tap: Some(KeyAction { code: "KC_SCLN".into(), ..Default::default() }), ..Default::default() }
    }

    fn layout(layers: usize) -> Layout {
        Layout {
            hash_id: "h".into(),
            title: "t".into(),
            geometry: KeyboardModel::Voyager,
            revision: Revision {
                hash_id: "r".into(),
                title: "t".into(),
                model: "voyager".into(),
                created_at: String::new(),
                layers: (0..layers)
                    .map(|p| Layer { title: String::new(), position: p, color: None, keys: vec![key(); 52] })
                    .collect(),
                qmk_version: "25.0".into(),
                config: Default::default(),
                combos: vec![],
                swatch: vec![],
            },
            private: false,
        }
    }

    fn heat(layers: usize) -> Heatmap {
        Heatmap::new("r", layers, 52)
    }

    #[test]
    fn comfy_keys_are_comfy() {
        assert!(voyager_finger(AWKWARD).unwrap().is_awkward());
        assert!(voyager_finger(AWKWARD2).unwrap().is_awkward());
        assert!(!voyager_finger(COMFY).unwrap().is_awkward());
        assert!(!voyager_finger(COMFY2).unwrap().is_awkward());
    }

    #[test]
    fn under_1000_presses_no_advice() {
        let mut h = heat(2);
        h.keys[0][AWKWARD] = 999;
        assert!(advise(&layout(2), &h).is_empty());
        assert!(advise(&layout(0), &Heatmap::default()).is_empty());
    }

    #[test]
    fn rule1_swaps_each_comfortable_once() {
        let mut h = heat(1);
        h.keys[0][AWKWARD] = 60_000;
        h.keys[0][AWKWARD2] = 40_000;
        // every other comfortable key is busy, except two free ones
        for (i, slot) in h.keys[0].iter_mut().enumerate() {
            if voyager_finger(i).is_some_and(|f| !f.is_awkward()) {
                *slot = 40_000;
            }
        }
        h.keys[0][COMFY] = 5;
        h.keys[0][COMFY2] = 15_000;
        let a: Vec<_> = advise(&layout(1), &h).into_iter().filter(|a| matches!(a, Advice::SwapKeys { .. })).collect();
        assert_eq!(
            a,
            vec![
                Advice::SwapKeys { layer: 0, from: AWKWARD, to: COMFY, from_count: 60_000, to_count: 5 },
                Advice::SwapKeys { layer: 0, from: AWKWARD2, to: COMFY2, from_count: 40_000, to_count: 15_000 },
            ]
        );
    }

    #[test]
    fn rule1_negative_comfortable_not_under_half() {
        let mut h = heat(1);
        h.keys[0][AWKWARD] = 1000;
        for (i, slot) in h.keys[0].iter_mut().enumerate() {
            if voyager_finger(i).is_some_and(|f| !f.is_awkward()) {
                *slot = 500; // exactly half: not "less than half"
            }
        }
        let a = advise(&layout(1), &h);
        assert!(!a.iter().any(|a| matches!(a, Advice::SwapKeys { .. })), "{a:?}");
    }

    #[test]
    fn rule1_negative_awkward_key_under_3_percent() {
        let mut h = heat(1);
        h.keys[0][COMFY] = 1000;
        h.keys[0][AWKWARD] = 20; // < 3% of 1020
        let a = advise(&layout(1), &h);
        assert!(!a.iter().any(|a| matches!(a, Advice::SwapKeys { .. })), "{a:?}");
    }

    #[test]
    fn rule1_never_moves_letters() {
        let letter = Key { tap: Some(KeyAction { code: "KC_A".into(), ..Default::default() }), ..Default::default() };
        let mut h = heat(1);
        h.keys[0][AWKWARD] = 60_000;
        h.keys[0][AWKWARD2] = 40_000;
        for (i, slot) in h.keys[0].iter_mut().enumerate() {
            if voyager_finger(i).is_some_and(|f| !f.is_awkward()) {
                *slot = 40_000;
            }
        }
        h.keys[0][COMFY] = 5;
        h.keys[0][COMFY2] = 15_000;
        let mut l = layout(1);
        l.revision.layers[0].keys[AWKWARD] = letter.clone(); // a frequent letter stays put
        l.revision.layers[0].keys[COMFY] = letter; // a letter is not a swap target either
        let a: Vec<_> = advise(&l, &h).into_iter().filter(|a| matches!(a, Advice::SwapKeys { .. })).collect();
        assert_eq!(a, vec![Advice::SwapKeys { layer: 0, from: AWKWARD2, to: COMFY2, from_count: 40_000, to_count: 15_000 }]);
    }

    #[test]
    fn rule2_unused_key_with_action() {
        let mut h = heat(1);
        h.keys[0][COMFY] = 1000;
        let mut l = layout(1);
        l.revision.layers[0].keys[20] = Key::default(); // no action: not advised
        let a = advise(&l, &h);
        let unused: Vec<_> = a.iter().filter(|a| matches!(a, Advice::UnusedKey { .. })).collect();
        assert_eq!(unused.len(), 50);
        assert_eq!(unused[0], &Advice::UnusedKey { layer: 0, index: 0 });
        assert!(!a.contains(&Advice::UnusedKey { layer: 0, index: 20 }));
        assert!(!a.contains(&Advice::UnusedKey { layer: 0, index: COMFY }));
    }

    #[test]
    fn rule2_negative_layer_under_500() {
        let mut h = heat(2);
        h.keys[0][COMFY] = 1000;
        h.keys[1][COMFY] = 499;
        let a = advise(&layout(2), &h);
        assert!(!a.iter().any(|a| matches!(a, Advice::UnusedKey { layer: 1, .. })));
        h.keys[1][COMFY] = 500;
        let a = advise(&layout(2), &h);
        assert!(a.contains(&Advice::UnusedKey { layer: 1, index: 0 }));
    }

    #[test]
    fn rule3_pinky_and_hand() {
        let mut h = heat(1);
        h.keys[0][AWKWARD] = 160; // left pinky 16% of 1000
        h.keys[0][COMFY] = 840; // left middle: same hand
        let a = advise(&layout(1), &h);
        assert!(a.iter().any(|a| matches!(a, Advice::FingerOverload { hand: Hand::Left, finger: Finger::Pinky, .. })));
        assert!(a.iter().any(|a| matches!(a, Advice::HandOverload { hand: Hand::Left, .. })));
    }

    #[test]
    fn rule3_negative_at_threshold() {
        let mut h = heat(1);
        h.keys[0][AWKWARD] = 150; // exactly 15%: not over
        h.keys[0][COMFY] = 350;
        h.keys[0][26 + 8] = 500; // right hand 50%
        let a = advise(&layout(1), &h);
        assert!(!a.iter().any(|a| matches!(a, Advice::FingerOverload { finger: Finger::Pinky, .. })), "{a:?}");
        assert!(!a.iter().any(|a| matches!(a, Advice::HandOverload { .. })), "{a:?}");
    }

    #[test]
    fn rule4_idle_layer() {
        let mut h = heat(3);
        h.keys[0][COMFY] = 1000;
        h.keys[1][COMFY] = 9; // < 1% of 1009+
        h.keys[2][COMFY] = 100;
        let a = advise(&layout(3), &h);
        let idle: Vec<_> = a.iter().filter(|a| matches!(a, Advice::IdleLayer { .. })).collect();
        assert_eq!(idle.len(), 1);
        assert!(matches!(idle[0], Advice::IdleLayer { layer: 1, .. }));
    }

    #[test]
    fn rule4_base_layer_never_idle() {
        let mut h = heat(2);
        h.keys[0][COMFY] = 1;
        h.keys[1][COMFY] = 2000;
        let a = advise(&layout(2), &h);
        assert!(!a.iter().any(|a| matches!(a, Advice::IdleLayer { .. })));
    }

    #[test]
    fn order_is_by_rule() {
        let mut h = heat(2);
        h.keys[0][AWKWARD] = 1000;
        h.keys[1][COMFY] = 3;
        let a = advise(&layout(2), &h);
        let rank = |a: &Advice| match a {
            Advice::SwapKeys { .. } => 1,
            Advice::UnusedKey { .. } => 2,
            Advice::FingerOverload { .. } | Advice::HandOverload { .. } => 3,
            Advice::IdleLayer { .. } => 4,
            Advice::SameFingerPair { .. } => 5,
            Advice::LayerKeyReach { .. } => 6,
        };
        assert!(a.windows(2).all(|w| rank(&w[0]) <= rank(&w[1])), "{a:?}");
    }

    // Left pinky: 1 (row 2), 7 (row 1), 13 (home). Left ring: 2.
    fn pair_heat(entries: &[(StrokeKey, StrokeKey, u32)]) -> Heatmap {
        let mut h = heat(2);
        h.keys[0][COMFY] = 1000;
        for &(a, b, n) in entries {
            h.pairs.insert((a, b), n);
        }
        h
    }

    fn only(a: &[Advice], f: fn(&Advice) -> bool) -> Vec<&Advice> {
        a.iter().filter(|x| f(x)).collect()
    }
    fn is5(a: &Advice) -> bool {
        matches!(a, Advice::SameFingerPair { .. })
    }
    fn is6(a: &Advice) -> bool {
        matches!(a, Advice::LayerKeyReach { .. })
    }

    #[test]
    fn rule5_sums_both_directions_across_layers() {
        let h = pair_heat(&[((0, 7), (1, 13), 15), ((1, 13), (0, 7), 10), ((0, 2), (0, 3), 500)]);
        let a = advise(&layout(2), &h);
        assert_eq!(
            only(&a, is5),
            vec![&Advice::SameFingerPair { a: (0, 7), b: (1, 13), hand: Hand::Left, finger: Finger::Pinky, count: 25 }]
        );
    }

    #[test]
    fn rule5_negative_cases() {
        // 19 occurrences; same key repeated; thumbs; different hands
        let h = pair_heat(&[((0, 7), (0, 13), 19), ((0, 7), (0, 7), 500), ((0, 24), (0, 25), 500), ((0, 7), (0, 33), 500)]);
        assert!(only(&advise(&layout(2), &h), is5).is_empty());
    }

    #[test]
    fn rule5_under_1_percent_of_pairs() {
        let h = pair_heat(&[((0, 7), (0, 13), 20), ((0, 2), (0, 3), 2000)]);
        assert!(only(&advise(&layout(2), &h), is5).is_empty());
        let h = pair_heat(&[((0, 7), (0, 13), 20), ((0, 2), (0, 3), 1980)]); // exactly 1%
        assert_eq!(only(&advise(&layout(2), &h), is5).len(), 1);
    }

    fn layer_key_layout() -> Layout {
        let mut l = layout(2);
        l.revision.layers[0].keys[24] = Key {
            hold: Some(KeyAction { code: "MO".into(), layer: Some(1), ..Default::default() }),
            ..key()
        };
        l
    }

    #[test]
    fn rule6_layer_key_then_far_key() {
        let h = pair_heat(&[((0, 24), (1, 1), 30), ((0, 24), (0, 15), 970)]);
        let a = advise(&layer_key_layout(), &h);
        assert_eq!(
            only(&a, is6),
            vec![&Advice::LayerKeyReach { layer: 0, index: 24, far_layer: 1, far_index: 1, count: 30 }]
        );
    }

    #[test]
    fn rule6_negative_cases() {
        // not a layer key; other hand; row 1 only; under 20
        let h = pair_heat(&[((0, 15), (0, 1), 100), ((0, 24), (0, 27), 100), ((0, 24), (0, 7), 100), ((0, 24), (0, 1), 19)]);
        assert!(only(&advise(&layer_key_layout(), &h), is6).is_empty());
    }

    #[test]
    fn rule6_under_2_percent_of_starting_pairs() {
        let h = pair_heat(&[((0, 24), (0, 1), 20), ((0, 24), (0, 15), 1000)]);
        assert!(only(&advise(&layer_key_layout(), &h), is6).is_empty());
        let h = pair_heat(&[((0, 24), (0, 1), 20), ((0, 24), (0, 15), 980)]); // exactly 2%
        assert_eq!(only(&advise(&layer_key_layout(), &h), is6).len(), 1);
    }
}
