//! Structured errors of the QMK source generator: where the problem is and
//! what it is. No user-facing text lives here beyond the English `Display`
//! (for logs and exports); the interface writes its own wording.

use std::fmt;

/// Where in the layout a problem sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemPlace {
    /// A key: layer and index in the layer.
    Key { layer: usize, index: usize },
    /// The macro on a key: layer and index of the key that holds it.
    Macro { layer: usize, index: usize },
    /// A combo, by index.
    Combo(usize),
    /// The layout's settings (config, animations, colours).
    Settings,
    /// No particular place (whole layout, or the caller knows it).
    None,
}

/// What is wrong. The data are what a message needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemKind {
    ColourMissingHash { colour: String },
    ColourNotHex { colour: String },
    ColourBadFormat { colour: String },
    UnknownAnimation { name: String },
    /// A code with no reference output.
    UnsupportedCode { code: String },
    /// `MO`, `TG`, ... without a layer.
    LayerCodeWithoutLayer { code: String },
    ModifiersOnLayerCode { code: String },
    MacroOptions,
    EmptyMacro,
    MacroStep { code: String },
    MacroInTapDance,
    CodeInTapDance { code: String },
    MacroWithHold,
    ModifiersOnHold,
    SecondDualFunc,
    TapWithLayerHold { tap: String },
    TapWithModifierHold { tap: String },
    UnsupportedHold { code: String },
    TwoTappingTerms { code: String },
    OnlyVoyager { geometry: String },
    NoKeyOrder,
    WrongKeyCount,
    ComboMissing,
    ComboKeyCount { count: usize },
    ComboLayerMissing { layer: usize },
    ComboKeyRepeated { key: usize },
    ComboKeyMissing { key: usize, layer: usize },
    ComboKeyTapDance { key: usize },
    ComboKeyEmpty { key: usize },
    ComboKeyTransparent { key: usize },
    ComboNoAction,
    ComboActionMacro,
    ComboActionNotAllowed { code: String },
}

/// A generator error: where and what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceProblem {
    pub place: ProblemPlace,
    pub kind: ProblemKind,
}

impl SourceProblem {
    pub fn new(place: ProblemPlace, kind: ProblemKind) -> Self {
        Self { place, kind }
    }
}

impl fmt::Display for ProblemPlace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProblemPlace::Key { layer, index } => write!(f, "layer {layer}, key {index}"),
            ProblemPlace::Macro { layer, index } => write!(f, "macro on layer {layer}, key {index}"),
            ProblemPlace::Combo(n) => write!(f, "combo {n}"),
            ProblemPlace::Settings | ProblemPlace::None => Ok(()),
        }
    }
}

impl fmt::Display for ProblemKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ProblemKind::*;
        match self {
            ColourMissingHash { colour } => write!(f, "colour {colour}: missing #"),
            ColourNotHex { colour } => write!(f, "colour {colour}: not hexadecimal"),
            ColourBadFormat { colour } => write!(f, "colour {colour}: expected #rrggbb or #rgb"),
            UnknownAnimation { name } => write!(f, "unknown RGB animation \"{name}\" (not one of the Voyager's)"),
            UnsupportedCode { code } => write!(f, "the code {code} is not supported yet (no reference output)"),
            LayerCodeWithoutLayer { code } => write!(f, "{code} without a layer"),
            ModifiersOnLayerCode { code } => write!(f, "modifiers on {code} are not supported yet"),
            MacroOptions => write!(f, "macro options applyAlt/endEnter are not supported yet"),
            EmptyMacro => write!(f, "empty macro is not supported yet"),
            MacroStep { code } => write!(f, "macro step {code} is not supported yet (no reference output)"),
            MacroInTapDance => write!(f, "a macro inside a tap dance is not supported yet"),
            CodeInTapDance { code } => write!(f, "{code} inside a tap dance is not supported yet"),
            MacroWithHold => write!(f, "a macro with a hold action is not supported yet"),
            ModifiersOnHold => write!(f, "modifiers on a hold action are not supported yet"),
            SecondDualFunc => write!(f, "a second DUAL_FUNC is not supported yet"),
            TapWithLayerHold { tap } => write!(f, "tap {tap} with a layer hold is not supported yet"),
            TapWithModifierHold { tap } => write!(f, "tap {tap} with a modifier hold is not supported yet"),
            UnsupportedHold { code } => write!(f, "hold {code} is not supported yet"),
            TwoTappingTerms { code } => write!(f, "{code} has two different tapping terms"),
            OnlyVoyager { geometry } => {
                write!(f, "QMK sources are only generated for the Voyager so far (this layout is a {geometry})")
            }
            NoKeyOrder => write!(f, "no key order for the Voyager"),
            WrongKeyCount => write!(f, "every layer must have 52 keys"),
            ComboMissing => write!(f, "no such combo"),
            ComboKeyCount { count } => write!(f, "needs 2 to 6 keys, has {count}"),
            ComboLayerMissing { layer } => write!(f, "layer {layer} does not exist"),
            ComboKeyRepeated { key } => write!(f, "key {key} is repeated"),
            ComboKeyMissing { key, layer } => write!(f, "key {key} does not exist on layer {layer}"),
            ComboKeyTapDance { key } => write!(f, "key {key} is a tap dance, not allowed in a combo"),
            ComboKeyEmpty { key } => write!(f, "key {key} is empty or transparent"),
            ComboKeyTransparent { key } => write!(f, "key {key} is transparent"),
            ComboNoAction => write!(f, "has no action"),
            ComboActionMacro => write!(f, "a macro is not allowed as the action"),
            ComboActionNotAllowed { code } => write!(f, "the action {code} is not allowed"),
        }
    }
}

impl fmt::Display for SourceProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.place {
            ProblemPlace::Settings | ProblemPlace::None => write!(f, "{}", self.kind),
            place => write!(f, "{place}: {}", self.kind),
        }
    }
}

impl std::error::Error for SourceProblem {}
