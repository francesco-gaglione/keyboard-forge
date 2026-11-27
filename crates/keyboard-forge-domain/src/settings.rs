//! App settings and their default values.

/// Port of the local keyboard API (gRPC, compatible with ZSA's Keymapp API) when enabled.
pub const DEFAULT_API_PORT: u16 = 50051;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Ask once whether to check for updates (`prompt_update_check`).
    pub prompt_update_check: bool,
    /// Check for a new version at start-up (`update_check`).
    pub update_check: bool,
    /// Start with the window minimised (`startup_minimized`).
    pub startup_minimized: bool,
    /// Connect to the first ZSA keyboard found (`startup_autoconnect`).
    pub startup_autoconnect: bool,
    /// Smart layers on/off.
    pub smart_layers_enabled: bool,
    /// Local API for other programs (`api_enabled`, `api_port`).
    pub api_enabled: bool,
    pub api_port: u16,
    /// Keep the window on top of the others ("Pin to top").
    pub pinned: bool,
    pub theme: ThemePreference,
    /// Lingua dell'interfaccia; «Sistema» segue l'ambiente.
    pub language: LanguagePreference,
    /// «Riduci le animazioni»: aperture, chiusure e dissolvenze istantanee.
    pub reduce_motion: bool,
    /// «Vetro spento»: riempimenti pieni, niente sfocatura.
    pub solid_glass: bool,
    /// Sovrimpressione con la tastiera accesa (`overlay_enabled`); si cambia con `overlay --toggle`.
    pub overlay_enabled: bool,
    /// Dove sta la sovrimpressione, quanto è larga e quanto è opaca.
    pub overlay_look: OverlayAppearance,
}

/// Punto dello schermo dove si appoggia la sovrimpressione.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlayPosition {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    Center,
    MiddleRight,
    BottomLeft,
    #[default]
    BottomCenter,
    BottomRight,
}

impl OverlayPosition {
    /// Le nove celle, riga per riga dall'alto.
    pub const ALL: [OverlayPosition; 9] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::MiddleLeft,
        Self::Center,
        Self::MiddleRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];

    /// Nome nel file delle impostazioni.
    pub fn key(self) -> &'static str {
        match self {
            Self::TopLeft => "top-left",
            Self::TopCenter => "top-center",
            Self::TopRight => "top-right",
            Self::MiddleLeft => "middle-left",
            Self::Center => "center",
            Self::MiddleRight => "middle-right",
            Self::BottomLeft => "bottom-left",
            Self::BottomCenter => "bottom-center",
            Self::BottomRight => "bottom-right",
        }
    }

    /// Valore sconosciuto: `None` (chi legge usa il predefinito).
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == key)
    }

    /// Nome in italiano.
    pub fn label(self) -> &'static str {
        match self {
            Self::TopLeft => "In alto a sinistra",
            Self::TopCenter => "In alto al centro",
            Self::TopRight => "In alto a destra",
            Self::MiddleLeft => "Al centro a sinistra",
            Self::Center => "Al centro",
            Self::MiddleRight => "Al centro a destra",
            Self::BottomLeft => "In basso a sinistra",
            Self::BottomCenter => "In basso al centro",
            Self::BottomRight => "In basso a destra",
        }
    }
}

pub const OVERLAY_WIDTH_RANGE: (u8, u8) = (15, 60);
pub const OVERLAY_OPACITY_RANGE: (u8, u8) = (40, 100);

/// Aspetto della sovrimpressione; larghezza e opacità in percentuale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayAppearance {
    pub position: OverlayPosition,
    /// Larghezza in percentuale dello schermo (15–60).
    pub width_percent: u8,
    /// Opacità del pannello in percentuale (40–100).
    pub opacity_percent: u8,
}

impl Default for OverlayAppearance {
    fn default() -> Self {
        Self { position: OverlayPosition::BottomCenter, width_percent: 33, opacity_percent: 85 }
    }
}

impl OverlayAppearance {
    /// Riporta i valori dentro i limiti (file scritti a mano).
    pub fn clamped(self) -> Self {
        Self {
            position: self.position,
            width_percent: self.width_percent.clamp(OVERLAY_WIDTH_RANGE.0, OVERLAY_WIDTH_RANGE.1),
            opacity_percent: self.opacity_percent.clamp(OVERLAY_OPACITY_RANGE.0, OVERLAY_OPACITY_RANGE.1),
        }
    }

    pub fn width_fraction(self) -> f32 {
        self.width_percent as f32 / 100.0
    }

    pub fn opacity(self) -> f32 {
        self.opacity_percent as f32 / 100.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePreference {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LanguagePreference {
    #[default]
    System,
    It,
    En,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            prompt_update_check: true,
            update_check: false,
            startup_minimized: false,
            startup_autoconnect: false,
            smart_layers_enabled: true,
            api_enabled: false,
            api_port: DEFAULT_API_PORT,
            pinned: false,
            theme: ThemePreference::System,
            language: LanguagePreference::System,
            reduce_motion: false,
            solid_glass: false,
            overlay_enabled: false,
            overlay_look: OverlayAppearance::default(),
        }
    }
}

/// Validate a port typed by the person.
pub fn parse_port(text: &str) -> Option<u16> {
    text.trim().parse::<u16>().ok().filter(|p| *p >= 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_as_documented() {
        let s = Settings::default();
        assert!(s.prompt_update_check && !s.update_check && !s.startup_minimized);
        assert!(!s.startup_autoconnect && s.smart_layers_enabled && !s.api_enabled);
        assert_eq!(s.api_port, 50051);
        assert!(!s.reduce_motion && !s.solid_glass && !s.overlay_enabled);
    }

    #[test]
    fn port_validation() {
        assert_eq!(parse_port(" 50051 "), Some(50051));
        assert_eq!(parse_port("80"), None);
        assert_eq!(parse_port("x"), None);
    }

    #[test]
    fn overlay_defaults_and_clamping() {
        let a = OverlayAppearance::default();
        assert_eq!((a.position, a.width_percent, a.opacity_percent), (OverlayPosition::BottomCenter, 33, 85));
        let wild = OverlayAppearance { position: OverlayPosition::TopLeft, width_percent: 200, opacity_percent: 0 }.clamped();
        assert_eq!((wild.width_percent, wild.opacity_percent), (60, 40));
        let thin = OverlayAppearance { width_percent: 1, opacity_percent: 255, ..a }.clamped();
        assert_eq!((thin.width_percent, thin.opacity_percent), (15, 100));
        assert_eq!(a.clamped(), a);
        assert!((a.width_fraction() - 0.33).abs() < 1e-6 && (a.opacity() - 0.85).abs() < 1e-6);
    }

    #[test]
    fn overlay_position_keys_round_trip() {
        for p in OverlayPosition::ALL {
            assert_eq!(OverlayPosition::from_key(p.key()), Some(p));
        }
        assert_eq!(OverlayPosition::from_key("nowhere"), None);
        assert_eq!(OverlayPosition::ALL.len(), 9);
    }
}
