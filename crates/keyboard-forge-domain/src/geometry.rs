//! Where each key sits on screen (in key units) and how the keyboard's
//! electrical matrix (column, row) maps to the Oryx key index.
//!
//! Matrix tables follow the keyboards' electrical layout. Screen positions
//! model the column stagger and thumb clusters but without rotation
//! (estimated).

use crate::model::KeyboardModel;

/// A key's box in key units (1.0 = one standard key).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl KeyRect {
    const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
}

/// Screen layout of a keyboard model, index-aligned with Oryx layer keys.
pub fn key_positions(model: KeyboardModel) -> Vec<KeyRect> {
    match model {
        KeyboardModel::Voyager => voyager(),
        KeyboardModel::Moonlander => moonlander(),
        KeyboardModel::Halfmoon => moonlander().into_iter().take(36).collect(),
        KeyboardModel::ErgodoxEz | KeyboardModel::ErgodoxEzSt => ergodox(),
        KeyboardModel::PlanckEz => planck(),
        _ => Vec::new(),
    }
}

/// Width and height of the whole keyboard in key units.
pub fn bounds(keys: &[KeyRect]) -> (f32, f32) {
    let w = keys.iter().map(|k| k.x + k.w).fold(0.0, f32::max);
    let min_y = keys.iter().map(|k| k.y).fold(0.0, f32::min);
    let h = keys.iter().map(|k| k.y + k.h).fold(0.0, f32::max);
    (w, h - min_y)
}

/// Smallest y (keys can be raised above row 0 by the stagger).
pub fn top(keys: &[KeyRect]) -> f32 {
    keys.iter().map(|k| k.y).fold(0.0, f32::min)
}

fn mirror(keys: &[KeyRect], total_width: f32) -> Vec<KeyRect> {
    keys.iter()
        .map(|k| KeyRect::new(total_width - k.x - k.w, k.y, k.w, k.h))
        .collect()
}

fn voyager() -> Vec<KeyRect> {
    // Column stagger: middle finger highest (-30% / -15% / -10%).
    const LEFT: [f32; 6] = [0.0, 0.0, -0.15, -0.3, -0.1, 0.0];
    const RIGHT: [f32; 6] = [0.0, -0.1, -0.3, -0.15, 0.0, 0.0];
    let mut keys = Vec::with_capacity(52);
    for i in 0..24 {
        let (row, col) = (i / 6, i % 6);
        keys.push(KeyRect::new(col as f32, row as f32 + LEFT[col], 1.0, 1.0));
    }
    keys.push(KeyRect::new(5.2, 4.25, 1.0, 1.0));
    keys.push(KeyRect::new(6.3, 4.5, 1.0, 1.4));
    for i in 0..24 {
        let (row, col) = (i / 6, i % 6);
        keys.push(KeyRect::new(9.0 + col as f32, row as f32 + RIGHT[col], 1.0, 1.0));
    }
    keys.push(KeyRect::new(7.7, 4.5, 1.0, 1.4));
    keys.push(KeyRect::new(8.8, 4.25, 1.0, 1.0));
    keys
}

fn moonlander() -> Vec<KeyRect> {
    const STAGGER: [f32; 7] = [0.0, 0.0, -0.15, -0.3, -0.15, 0.0, 0.0];
    const WIDTH: f32 = 18.0;
    let mut left = Vec::with_capacity(36);
    let rows: [usize; 5] = [7, 7, 7, 6, 5];
    for (row, count) in rows.iter().enumerate() {
        for (col, dy) in STAGGER.iter().enumerate().take(*count) {
            left.push(KeyRect::new(col as f32, row as f32 + dy, 1.0, 1.0));
        }
    }
    // Thumb cluster: the wide red key, then three tall keys.
    left.push(KeyRect::new(5.3, 4.1, 2.0, 0.9));
    left.push(KeyRect::new(4.6, 5.15, 1.0, 1.5));
    left.push(KeyRect::new(5.65, 5.15, 1.0, 1.5));
    left.push(KeyRect::new(6.7, 5.15, 1.0, 1.5));

    let mut keys = left.clone();
    // Right half: each row read left to right is the left row mirrored.
    let mut start = 0;
    for count in rows {
        let row: Vec<KeyRect> = left[start..start + count].to_vec();
        let mut m = mirror(&row, WIDTH);
        m.reverse();
        keys.extend(m);
        start += count;
    }
    let thumbs = mirror(&left[32..36], WIDTH);
    keys.push(thumbs[0]);
    let mut tall: Vec<KeyRect> = thumbs[1..].to_vec();
    tall.reverse();
    keys.extend(tall);
    keys
}

fn ergodox() -> Vec<KeyRect> {
    const WIDTH: f32 = 21.0;
    let mut left: Vec<Vec<KeyRect>> = Vec::new();
    // row 0: 1.5u outer key, five keys, inner key
    let mut r0 = vec![KeyRect::new(0.0, 0.0, 1.5, 1.0)];
    for c in 0..5 {
        r0.push(KeyRect::new(1.5 + c as f32, if c == 2 { -0.1 } else { 0.0 }, 1.0, 1.0));
    }
    r0.push(KeyRect::new(6.5, 0.0, 1.0, 1.0));
    let mut r1 = vec![KeyRect::new(0.0, 1.0, 1.5, 1.0)];
    for c in 0..5 {
        r1.push(KeyRect::new(1.5 + c as f32, 1.0 + if c == 2 { -0.1 } else { 0.0 }, 1.0, 1.0));
    }
    r1.push(KeyRect::new(6.5, 1.0, 1.0, 1.5));
    let mut r2 = vec![KeyRect::new(0.0, 2.0, 1.5, 1.0)];
    for c in 0..5 {
        r2.push(KeyRect::new(1.5 + c as f32, 2.0 + if c == 2 { -0.1 } else { 0.0 }, 1.0, 1.0));
    }
    let mut r3 = vec![KeyRect::new(0.0, 3.0, 1.5, 1.0)];
    for c in 0..5 {
        r3.push(KeyRect::new(1.5 + c as f32, 3.0 + if c == 2 { -0.1 } else { 0.0 }, 1.0, 1.0));
    }
    r3.push(KeyRect::new(6.5, 2.5, 1.0, 1.5));
    let mut r4 = Vec::new();
    for c in 0..5 {
        r4.push(KeyRect::new(0.5 + c as f32, 4.0, 1.0, 1.0));
    }
    left.extend([r0, r1, r2, r3, r4]);
    let thumbs = vec![
        KeyRect::new(7.6, 4.6, 1.0, 1.0),
        KeyRect::new(8.6, 4.6, 1.0, 1.0),
        KeyRect::new(8.6, 5.6, 1.0, 1.0),
        KeyRect::new(6.6, 5.6, 1.0, 2.0),
        KeyRect::new(7.6, 5.6, 1.0, 2.0),
        KeyRect::new(8.6, 6.6, 1.0, 1.0),
    ];

    let mut keys: Vec<KeyRect> = left.iter().flatten().copied().collect();
    keys.extend(thumbs.iter().copied());
    for row in &left {
        let mut m = mirror(row, WIDTH);
        m.reverse();
        keys.extend(m);
    }
    let mt = mirror(&thumbs, WIDTH);
    // left-to-right on the right half: top pair, single, bottom three
    keys.extend([mt[1], mt[0], mt[2], mt[5], mt[4], mt[3]]);
    keys
}

fn planck() -> Vec<KeyRect> {
    let mut keys = Vec::with_capacity(47);
    for row in 0..3 {
        for col in 0..12 {
            keys.push(KeyRect::new(col as f32, row as f32, 1.0, 1.0));
        }
    }
    for col in 0..5 {
        keys.push(KeyRect::new(col as f32, 3.0, 1.0, 1.0));
    }
    keys.push(KeyRect::new(5.0, 3.0, 2.0, 1.0));
    for col in 7..12 {
        keys.push(KeyRect::new(col as f32, 3.0, 1.0, 1.0));
    }
    keys
}

const N: i8 = -1;

/// ErgoDox: indexed `[column][row]`.
const ERGODOX_MATRIX: [[i8; 14]; 6] = [
    [0, 1, 2, 3, 4, 5, 6, 38, 39, 40, 41, 42, 43, 44],
    [7, 8, 9, 10, 11, 12, 13, 45, 46, 47, 48, 49, 50, 51],
    [14, 15, 16, 17, 18, 19, N, N, 52, 53, 54, 55, 56, 57],
    [20, 21, 22, 23, 24, 25, 26, 58, 59, 60, 61, 62, 63, 64],
    [27, 28, 29, 30, 31, N, N, N, N, 65, 66, 67, 68, 69],
    [N, 37, 36, 35, 34, 32, 33, 70, 71, 72, 75, 74, 73, N],
];

/// Moonlander: indexed `[row][column]`.
const MOONLANDER_MATRIX: [[i8; 7]; 12] = [
    [0, 1, 2, 3, 4, 5, 6],
    [7, 8, 9, 10, 11, 12, 13],
    [14, 15, 16, 17, 18, 19, 20],
    [21, 22, 23, 24, 25, 26, N],
    [27, 28, 29, 30, 31, N, N],
    [33, 34, 35, 32, N, N, N],
    [36, 37, 38, 39, 40, 41, 42],
    [43, 44, 45, 46, 47, 48, 49],
    [50, 51, 52, 53, 54, 55, 56],
    [N, 57, 58, 59, 60, 61, 62],
    [N, N, 63, 64, 65, 66, 67],
    [N, N, N, 68, 69, 70, 71],
];

/// Voyager: indexed `[row][column]`.
const VOYAGER_MATRIX: [[i8; 7]; 12] = [
    [N, 0, 1, 2, 3, 4, 5],
    [N, 6, 7, 8, 9, 10, 11],
    [N, 12, 13, 14, 15, 16, 17],
    [N, 18, 19, 20, 21, 22, N],
    [N, N, N, N, 23, N, N],
    [24, 25, N, N, N, N, N],
    [26, 27, 28, 29, 30, 31, N],
    [32, 33, 34, 35, 36, 37, N],
    [38, 39, 40, 41, 42, 43, N],
    [N, 45, 46, 47, 48, 49, N],
    [N, N, 44, N, N, N, N],
    [N, N, N, N, N, 50, 51],
];

/// Planck EZ: indexed `[row][column]`.
const PLANCK_MATRIX: [[i8; 6]; 8] = [
    [0, 1, 2, 3, 4, 5],
    [12, 13, 14, 15, 16, 17],
    [24, 25, 26, 27, 28, 29],
    [36, 37, 38, 45, 46, N],
    [6, 7, 8, 9, 10, 11],
    [18, 19, 20, 21, 22, 23],
    [30, 31, 32, 33, 34, 35],
    [42, 43, 44, 39, 40, 41],
];

/// Oryx key index of a key event reported as (column, row).
pub fn matrix_index(model: KeyboardModel, column: u8, row: u8) -> Option<usize> {
    let (c, r) = (column as usize, row as usize);
    let value = match model {
        KeyboardModel::ErgodoxEz | KeyboardModel::ErgodoxEzSt => {
            *ERGODOX_MATRIX.get(c)?.get(r)?
        }
        KeyboardModel::Moonlander | KeyboardModel::Halfmoon => *MOONLANDER_MATRIX.get(r)?.get(c)?,
        KeyboardModel::Voyager => *VOYAGER_MATRIX.get(r)?.get(c)?,
        KeyboardModel::PlanckEz => *PLANCK_MATRIX.get(r)?.get(c)?,
        _ => return None,
    };
    (value >= 0).then_some(value as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_match_key_counts() {
        for m in [
            KeyboardModel::Voyager,
            KeyboardModel::Moonlander,
            KeyboardModel::ErgodoxEz,
            KeyboardModel::PlanckEz,
            KeyboardModel::Halfmoon,
        ] {
            assert_eq!(key_positions(m).len(), m.key_count().unwrap(), "{m:?}");
        }
    }

    #[test]
    fn matrix_lookup() {
        assert_eq!(matrix_index(KeyboardModel::Voyager, 1, 0), Some(0));
        assert_eq!(matrix_index(KeyboardModel::Voyager, 0, 0), None);
        assert_eq!(matrix_index(KeyboardModel::Moonlander, 3, 5), Some(32));
        assert_eq!(matrix_index(KeyboardModel::ErgodoxEz, 0, 7), Some(38));
    }
}
