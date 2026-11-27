//! Heatmap: how often each key is pressed, per layer.
//!
//! Rules:
//! a press adds 1 to `keys[layer][index]` only while the heatmap is enabled;
//! the colour scale's maximum is the highest count but never below 100; the
//! colour goes linearly from rgb(44,101,232) to rgb(218,44,44).
//! Two presses at most 1 s apart also count as a pair (from -> to).

use std::collections::BTreeMap;

/// Lowest value the scale's maximum can take.
pub const MIN_SCALE_MAX: u32 = 100;
pub const COLD: (u8, u8, u8) = (44, 101, 232);
pub const HOT: (u8, u8, u8) = (218, 44, 44);
/// Two presses further apart than this (ms) do not make a pair.
pub const PAIR_MAX_GAP_MS: u64 = 1000;

/// A key as (layer, key index).
pub type StrokeKey = (usize, usize);

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Heatmap {
    pub revision_id: String,
    pub enabled: bool,
    /// `keys[layer][key index]` = number of presses.
    pub keys: Vec<Vec<u32>>,
    /// Consecutive presses (at most 1 s apart): (from, to) -> occurrences.
    pub pairs: BTreeMap<(StrokeKey, StrokeKey), u32>,
    /// Last counted press and its time (ms); not saved.
    last_stroke: Option<(StrokeKey, u64)>,
}

impl Heatmap {
    pub fn new(revision_id: impl Into<String>, layers: usize, keys_per_layer: usize) -> Self {
        Self {
            revision_id: revision_id.into(),
            enabled: false,
            keys: vec![vec![0; keys_per_layer]; layers],
            pairs: BTreeMap::new(),
            last_stroke: None,
        }
    }

    /// Make sure the grid fits the layout (layers may have been added).
    pub fn resize(&mut self, layers: usize, keys_per_layer: usize) {
        self.keys.resize(layers, vec![0; keys_per_layer]);
        for layer in &mut self.keys {
            layer.resize(keys_per_layer, 0);
        }
    }

    /// Count a key press at `at_ms` (any clock, in ms). Also counts the pair
    /// with the previous press when it was at most 1 s earlier. Returns true
    /// when something was counted.
    pub fn add_stroke(&mut self, layer: usize, index: usize, at_ms: u64) -> bool {
        if !self.enabled {
            return false;
        }
        match self.keys.get_mut(layer).and_then(|l| l.get_mut(index)) {
            Some(count) => {
                *count = count.saturating_add(1);
                let key = (layer, index);
                if let Some((prev, t)) = self.last_stroke {
                    if at_ms.saturating_sub(t) <= PAIR_MAX_GAP_MS {
                        let c = self.pairs.entry((prev, key)).or_insert(0);
                        *c = c.saturating_add(1);
                    }
                }
                self.last_stroke = Some((key, at_ms));
                true
            }
            None => false,
        }
    }

    pub fn clear(&mut self) {
        for layer in &mut self.keys {
            layer.iter_mut().for_each(|c| *c = 0);
        }
        self.pairs.clear();
        self.last_stroke = None;
    }

    /// Occurrences of `to` pressed right after `from`.
    pub fn pair_count(&self, from: StrokeKey, to: StrokeKey) -> u32 {
        self.pairs.get(&(from, to)).copied().unwrap_or(0)
    }

    /// Every pair with its count.
    pub fn pairs(&self) -> impl Iterator<Item = (StrokeKey, StrokeKey, u32)> + '_ {
        self.pairs.iter().map(|(&(a, b), &n)| (a, b, n))
    }

    /// Number of pairs counted in total.
    pub fn pairs_total(&self) -> u64 {
        self.pairs.values().map(|&c| c as u64).sum()
    }

    /// Number of pairs that start at `from`.
    pub fn pairs_from_total(&self, from: StrokeKey) -> u64 {
        self.pairs.iter().filter(|((a, _), _)| *a == from).map(|(_, &c)| c as u64).sum()
    }

    pub fn count(&self, layer: usize, index: usize) -> u32 {
        self.keys.get(layer).and_then(|l| l.get(index)).copied().unwrap_or(0)
    }

    pub fn total(&self, layer: usize) -> u64 {
        self.keys.get(layer).map(|l| l.iter().map(|&c| c as u64).sum()).unwrap_or(0)
    }

    /// The maximum of the colour scale.
    pub fn scale_max(&self) -> u32 {
        let max = self.keys.iter().flatten().copied().max().unwrap_or(0);
        max.max(MIN_SCALE_MAX)
    }
}

/// Colour for a count on a scale (both ends clamped).
pub fn heat_color(count: u32, scale_max: u32) -> (u8, u8, u8) {
    let t = if scale_max == 0 { 0.0 } else { (count as f32 / scale_max as f32).clamp(0.0, 1.0) };
    let lerp = |a: u8, b: u8| (a as f32 + t * (b as f32 - a as f32)).round() as u8;
    (lerp(COLD.0, HOT.0), lerp(COLD.1, HOT.1), lerp(COLD.2, HOT.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_counts_when_enabled() {
        let mut h = Heatmap::new("r", 2, 4);
        assert!(!h.add_stroke(0, 1, 0));
        h.enabled = true;
        assert!(h.add_stroke(1, 3, 0));
        assert_eq!(h.count(1, 3), 1);
        assert!(!h.add_stroke(5, 0, 0));
    }

    #[test]
    fn pairs_only_within_one_second() {
        let mut h = Heatmap::new("r", 2, 4);
        h.add_stroke(0, 0, 0);
        h.enabled = true;
        h.add_stroke(0, 0, 100);
        h.add_stroke(0, 1, 600);
        h.add_stroke(1, 2, 1600); // exactly 1 s: counts
        h.add_stroke(0, 1, 2601); // 1001 ms: does not
        assert_eq!(h.pair_count((0, 0), (0, 1)), 1);
        assert_eq!(h.pair_count((0, 1), (1, 2)), 1);
        assert_eq!(h.pair_count((1, 2), (0, 1)), 0);
        assert_eq!(h.pairs_total(), 2);
        assert_eq!(h.pairs_from_total((0, 1)), 1);
        assert_eq!(h.pairs().count(), 2);
        h.clear();
        assert_eq!(h.pairs_total(), 0);
        h.add_stroke(0, 2, 2700);
        assert_eq!(h.pairs_total(), 0);
    }

    #[test]
    fn scale_never_below_100() {
        let mut h = Heatmap::new("r", 1, 2);
        h.keys[0][0] = 7;
        assert_eq!(h.scale_max(), 100);
        h.keys[0][1] = 250;
        assert_eq!(h.scale_max(), 250);
    }

    #[test]
    fn colour_ends() {
        assert_eq!(heat_color(0, 100), COLD);
        assert_eq!(heat_color(100, 100), HOT);
        assert_eq!(heat_color(500, 100), HOT);
    }
}
