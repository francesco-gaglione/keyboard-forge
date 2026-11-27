//! Fondamenta grafiche della nuova interfaccia: vetro con sfocatura GPU, ripiego
//! «vetro spento», stile dei due temi e font con i simboli mancanti. Nessuna vista.
pub mod advice;
pub mod anim;
pub mod app;
pub mod dock;
pub mod flash;
pub mod fonts;
pub mod gpu;
pub mod inspector;
pub mod key_map;
pub mod keys;
pub mod library;
pub mod mode;
pub mod palette;
pub mod rail;
pub mod sheets;
pub mod start;
pub mod style;
pub mod switch;

pub use gpu::{install, Glass};
pub use mode::{pane_fill, GlassMode, PaneFill};
pub use style::{apply_style, Theme, Tokens};
