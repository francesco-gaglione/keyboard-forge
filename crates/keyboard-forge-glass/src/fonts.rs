//! Font di ripiego con i simboli che il font di egui non ha (☀ ☾ ⌫ Ⓜ).
//! DejaVu Sans (licenza Bitstream Vera/DejaVu, libera) copre ☀ ☾ ⌫;
//! Noto Sans Symbols (SIL OFL 1.1, dichiarata nel font) copre Ⓜ. Licenze in `assets/fonts/`.
use eframe::egui::{self, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const DEJAVU: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans.ttf");
const NOTO_SYMBOLS: &[u8] = include_bytes!("../../../assets/fonts/NotoSansSymbols-Regular.ttf");

/// Aggiunge i due font in coda alle famiglie: si usano solo per i glifi mancanti.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [("dejavu-sans", DEJAVU), ("noto-sans-symbols", NOTO_SYMBOLS)] {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(family).or_default().push(name.to_owned());
        }
    }
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_are_embedded() {
        assert!(DEJAVU.len() > 100_000 && NOTO_SYMBOLS.len() > 100_000);
        assert_eq!(&DEJAVU[..4], &[0, 1, 0, 0]);
    }
}
