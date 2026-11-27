//! When the overlay is shown: a pure rule.
//!
//! Visible iff it is switched on AND a keyboard is connected; the active layer does not matter
//! (the base layer included).

use keyboard_forge_application::ports::ActiveLayer;
use keyboard_forge_domain::{OverlayAppearance, OverlayPosition};

/// What the settings decide (position, width, opacity); the margin is fixed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlayConfig {
    pub position: OverlayPosition,
    /// Fraction of the output's logical width taken by the overlay.
    pub width_fraction: f32,
    /// Distance from the screen edges the overlay touches, in logical pixels.
    pub margin: i32,
    /// Opacity of the dark panel (0..=1).
    pub opacity: f32,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        OverlayAppearance::default().into()
    }
}

impl From<OverlayAppearance> for OverlayConfig {
    fn from(look: OverlayAppearance) -> Self {
        let look = look.clamped();
        Self { position: look.position, width_fraction: look.width_fraction(), margin: 32, opacity: look.opacity() }
    }
}

/// Screen edges a surface is anchored to; an axis with none (or both) is centred.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edges {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

/// Anchors for a position; the margin applies to the anchored edges only.
pub fn edges(position: OverlayPosition) -> Edges {
    use OverlayPosition::*;
    Edges {
        top: matches!(position, TopLeft | TopCenter | TopRight),
        bottom: matches!(position, BottomLeft | BottomCenter | BottomRight),
        left: matches!(position, TopLeft | MiddleLeft | BottomLeft),
        right: matches!(position, TopRight | MiddleRight | BottomRight),
    }
}

/// Follows the switch and the published layer and answers «visible now?».
#[derive(Debug, Default)]
pub struct Visibility {
    enabled: bool,
    layer: Option<ActiveLayer>,
}

impl Visibility {
    pub fn new() -> Self {
        Self::default()
    }

    /// A new layer from the core; `None` means no keyboard is connected.
    pub fn update(&mut self, layer: Option<ActiveLayer>) {
        self.layer = layer;
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn visible(&self) -> bool {
        self.enabled && self.layer.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_map_to_anchors() {
        let e = |t, b, l, r| Edges { top: t, bottom: b, left: l, right: r };
        assert_eq!(edges(OverlayPosition::BottomCenter), e(false, true, false, false));
        assert_eq!(edges(OverlayPosition::TopLeft), e(true, false, true, false));
        assert_eq!(edges(OverlayPosition::TopCenter), e(true, false, false, false));
        assert_eq!(edges(OverlayPosition::MiddleRight), e(false, false, false, true));
        assert_eq!(edges(OverlayPosition::BottomRight), e(false, true, false, true));
        assert_eq!(edges(OverlayPosition::Center), e(false, false, false, false));
        for p in OverlayPosition::ALL {
            let x = edges(p);
            assert!(!(x.top && x.bottom) && !(x.left && x.right));
        }
    }

    #[test]
    fn config_follows_the_appearance() {
        let c = OverlayConfig::from(OverlayAppearance { position: OverlayPosition::TopRight, width_percent: 50, opacity_percent: 70 });
        assert_eq!(c.position, OverlayPosition::TopRight);
        assert!((c.width_fraction - 0.5).abs() < 1e-6 && (c.opacity - 0.7).abs() < 1e-6);
        assert_eq!(OverlayConfig::default().position, OverlayPosition::BottomCenter);
    }

    fn layer(index: u8) -> Option<ActiveLayer> {
        Some(ActiveLayer { index, name: format!("L{index}"), color: None })
    }

    #[test]
    fn hidden_until_enabled_and_connected() {
        let mut v = Visibility::new();
        assert!(!v.visible());
        v.set_enabled(true);
        assert!(!v.visible());
        v.update(layer(0));
        assert!(v.visible());
    }

    #[test]
    fn disabled_never_shows_on_any_layer() {
        let mut v = Visibility::new();
        for i in [0, 1, 5] {
            v.update(layer(i));
            assert!(!v.visible());
        }
    }

    #[test]
    fn base_layer_is_shown_when_enabled() {
        let mut v = Visibility::new();
        v.set_enabled(true);
        v.update(layer(0));
        assert!(v.visible());
        v.update(layer(3));
        assert!(v.visible());
    }

    #[test]
    fn disconnection_hides_and_reconnection_shows_again() {
        let mut v = Visibility::new();
        v.set_enabled(true);
        v.update(layer(2));
        v.update(None);
        assert!(!v.visible());
        v.update(layer(0));
        assert!(v.visible());
    }

    #[test]
    fn switching_off_hides_at_once() {
        let mut v = Visibility::new();
        v.set_enabled(true);
        v.update(layer(1));
        v.set_enabled(false);
        assert!(!v.visible());
    }
}
