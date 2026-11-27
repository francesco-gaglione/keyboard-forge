//! Raw HID connection to keyboards.
pub mod hidraw;
pub mod protocol;
pub use hidraw::HidrawKeyboardLink;
