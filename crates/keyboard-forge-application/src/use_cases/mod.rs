//! One module per feature. To add a feature, add a module here with an
//! `impl Forge` block, plus any new port it needs in `ports.rs`.

mod editor;
pub(crate) mod flashing;
mod heatmap;
mod keyboard;
mod layout;
mod settings;
mod smart_layers;
