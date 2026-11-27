//! Keyboard model families and their key counts.
//!
//! Key counts: ergodox-ez 76,
//! moonlander 72, planck-ez 47, voyager 52, halfmoon 36 (half a moonlander).

/// A keyboard family. Adding a new board = a new variant + its geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyboardModel {
    ErgodoxEz,
    ErgodoxEzSt,
    PlanckEz,
    Moonlander,
    Halfmoon,
    Voyager,
    /// Generic STM32 DFU bootloader: we don't know which board yet.
    Stm32Bootloader,
    IgnitionVoyagerStm32,
    IgnitionVoyagerGd32,
    /// ErgoDox EZ (STM32) bootloader, 0x2000-0x2002.
    IgnitionErgodoxStm32,
    /// Moonlander bootloader, 0x2003.
    IgnitionMoonlander,
    Unknown,
}

impl KeyboardModel {
    /// The id Oryx uses for the board geometry (`model` / `geometry`).
    pub fn id(self) -> &'static str {
        match self {
            KeyboardModel::ErgodoxEz => "ergodox-ez",
            KeyboardModel::ErgodoxEzSt => "ergodox-ez-st",
            KeyboardModel::PlanckEz => "planck-ez",
            KeyboardModel::Moonlander => "moonlander",
            KeyboardModel::Halfmoon => "halfmoon",
            KeyboardModel::Voyager => "voyager",
            KeyboardModel::Stm32Bootloader => "stm32",
            KeyboardModel::IgnitionVoyagerStm32 => "ignition-voyager-stm32",
            KeyboardModel::IgnitionVoyagerGd32 => "ignition-voyager-gd32",
            KeyboardModel::IgnitionErgodoxStm32 => "ignition-ergodox-stm32",
            KeyboardModel::IgnitionMoonlander => "ignition-moonlander",
            KeyboardModel::Unknown => "unknown",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "ergodox-ez" => KeyboardModel::ErgodoxEz,
            "ergodox-ez-st" => KeyboardModel::ErgodoxEzSt,
            "planck-ez" => KeyboardModel::PlanckEz,
            "moonlander" => KeyboardModel::Moonlander,
            "halfmoon" => KeyboardModel::Halfmoon,
            "voyager" => KeyboardModel::Voyager,
            "stm32" => KeyboardModel::Stm32Bootloader,
            "ignition-voyager-stm32" => KeyboardModel::IgnitionVoyagerStm32,
            "ignition-voyager-gd32" => KeyboardModel::IgnitionVoyagerGd32,
            "ignition-moonlander" => KeyboardModel::IgnitionMoonlander,
            s if s.starts_with("ignition-ergodox-stm32") => KeyboardModel::IgnitionErgodoxStm32,
            _ => KeyboardModel::Unknown,
        }
    }

    /// Name shown to people.
    pub fn display_name(self) -> &'static str {
        match self {
            KeyboardModel::ErgodoxEz | KeyboardModel::ErgodoxEzSt => "ErgoDox EZ",
            KeyboardModel::PlanckEz => "Planck EZ",
            KeyboardModel::Moonlander => "Moonlander",
            KeyboardModel::Halfmoon => "Halfmoon",
            KeyboardModel::Voyager => "Voyager",
            KeyboardModel::Stm32Bootloader => "Keyboard in reset mode",
            KeyboardModel::IgnitionVoyagerStm32 | KeyboardModel::IgnitionVoyagerGd32 => {
                "Voyager in reset mode"
            }
            KeyboardModel::IgnitionErgodoxStm32 => "ErgoDox in reset mode",
            KeyboardModel::IgnitionMoonlander => "Moonlander in reset mode",
            KeyboardModel::Unknown => "Unknown keyboard",
        }
    }

    /// Number of keys in an Oryx layer for this geometry (`None` = no layout).
    pub fn key_count(self) -> Option<usize> {
        match self {
            KeyboardModel::ErgodoxEz | KeyboardModel::ErgodoxEzSt => Some(76),
            KeyboardModel::PlanckEz => Some(47),
            KeyboardModel::Moonlander => Some(72),
            KeyboardModel::Halfmoon => Some(36),
            KeyboardModel::Voyager => Some(52),
            _ => None,
        }
    }

    /// Does this model show a live layout (i.e. is it a keyboard, not a bootloader)?
    pub fn has_layout(self) -> bool {
        self.key_count().is_some()
    }
}
