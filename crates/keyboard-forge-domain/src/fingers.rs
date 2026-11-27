//! Standard ergonomic map of the Voyager: hand, finger and row of every key
//! index (same order as `geometry.rs` and the layers). Fixed, not editable.
//!
//! Rules: the home row is row 2 of the 4-row blocks, so `row` is the distance
//! in rows from it (0 = home row; thumb keys count as 0). The outermost column
//! and the next one go to the little finger; the two innermost columns to the
//! index finger. A position is uncomfortable when it is off the home row, or
//! under the little finger, or in a corner.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hand {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Finger {
    Pinky,
    Ring,
    Middle,
    Index,
    Thumb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyFinger {
    pub hand: Hand,
    pub finger: Finger,
    /// Distance in rows from the home row (0 = home row).
    pub row: u8,
    /// Outermost column on the top or bottom row.
    pub corner: bool,
    /// Big thumb key.
    pub big: bool,
}

impl KeyFinger {
    /// Off the home row, or little finger, or corner.
    pub fn is_awkward(&self) -> bool {
        self.row > 0 || self.finger == Finger::Pinky || self.corner
    }
}

/// Number of keys on the Voyager.
pub const VOYAGER_KEYS: usize = 52;

/// Hand, finger and row of a Voyager key index; `None` past 51.
pub fn voyager_finger(index: usize) -> Option<KeyFinger> {
    let thumb = |hand, big| KeyFinger { hand, finger: Finger::Thumb, row: 0, corner: false, big };
    match index {
        0..=23 | 26..=49 => {
            let right = index >= 26;
            let i = if right { index - 26 } else { index };
            let (block_row, col) = (i / 6, i % 6);
            let (hand, finger) = if right {
                (
                    Hand::Right,
                    [Finger::Index, Finger::Index, Finger::Middle, Finger::Ring, Finger::Pinky, Finger::Pinky][col],
                )
            } else {
                (
                    Hand::Left,
                    [Finger::Pinky, Finger::Pinky, Finger::Ring, Finger::Middle, Finger::Index, Finger::Index][col],
                )
            };
            let outer = if right { col == 5 } else { col == 0 };
            Some(KeyFinger {
                hand,
                finger,
                row: block_row.abs_diff(2) as u8,
                corner: outer && block_row != 2,
                big: false,
            })
        }
        24 => Some(thumb(Hand::Left, false)),
        25 => Some(thumb(Hand::Left, true)),
        50 => Some(thumb(Hand::Right, true)),
        51 => Some(thumb(Hand::Right, false)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_index_has_an_entry() {
        for i in 0..VOYAGER_KEYS {
            assert!(voyager_finger(i).is_some(), "{i}");
        }
        assert!(voyager_finger(VOYAGER_KEYS).is_none());
    }

    #[test]
    fn known_keys() {
        // Left home row: index 12..17 (row 2).
        let k = voyager_finger(15).unwrap();
        assert_eq!((k.hand, k.finger, k.row, k.is_awkward()), (Hand::Left, Finger::Middle, 0, false));
        let k = voyager_finger(16).unwrap();
        assert_eq!((k.finger, k.is_awkward()), (Finger::Index, false));
        // Outer left column: little finger, awkward even on the home row.
        let k = voyager_finger(12).unwrap();
        assert_eq!((k.finger, k.row, k.corner, k.is_awkward()), (Finger::Pinky, 0, false, true));
        // Top-left corner.
        let k = voyager_finger(0).unwrap();
        assert_eq!((k.finger, k.row, k.corner), (Finger::Pinky, 2, true));
        // Right side mirrored: index 26 + 4 is the right ring... col 3 = ring.
        let k = voyager_finger(26 + 9).unwrap();
        assert_eq!((k.hand, k.finger, k.row), (Hand::Right, Finger::Ring, 1));
        let k = voyager_finger(26 + 23).unwrap();
        assert_eq!((k.finger, k.row, k.corner), (Finger::Pinky, 1, true));
        // Thumbs.
        let k = voyager_finger(25).unwrap();
        assert_eq!((k.hand, k.finger, k.big, k.is_awkward()), (Hand::Left, Finger::Thumb, true, false));
        let k = voyager_finger(50).unwrap();
        assert_eq!((k.hand, k.big), (Hand::Right, true));
        assert!(!voyager_finger(51).unwrap().big);
    }
}
