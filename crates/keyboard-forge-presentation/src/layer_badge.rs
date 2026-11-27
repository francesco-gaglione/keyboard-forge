//! Testo, colore e riga JSON del layer attivo, per la barra (Waybar/Polybar) e la sovrimpressione.

use keyboard_forge_application::ports::ActiveLayer;

use crate::i18n::{text as tr, Lang, Text};
use crate::layer_logic::rgb_or_swatch;

/// Testo mostrato quando la tastiera non è collegata.
pub const DISCONNECTED_TEXT: &str = "—";

/// Nome del layer, «Layer N» (indice da 0, come `Layer::display_title`) se il titolo è vuoto,
/// «—» se non c'è nessuna tastiera.
pub fn badge_text(layer: Option<&ActiveLayer>) -> String {
    match layer {
        None => DISCONNECTED_TEXT.to_string(),
        Some(l) if l.name.trim().is_empty() => format!("Layer {}", l.index),
        Some(l) => l.name.trim().to_string(),
    }
}

/// Colore del layer: il suo, altrimenti quello di ripiego della barra dei layer.
pub fn badge_color(layer: &ActiveLayer) -> [u8; 3] {
    rgb_or_swatch(layer.color, layer.index as usize)
}

/// Classe CSS: `layer-<indice>` o `disconnected`.
pub fn badge_class(layer: Option<&ActiveLayer>) -> String {
    match layer {
        None => "disconnected".to_string(),
        Some(l) => format!("layer-{}", l.index),
    }
}

/// Una riga JSON per Waybar: `{"text":..., "tooltip":..., "class":...}`.
pub fn waybar_line(layer: Option<&ActiveLayer>, lang: Lang) -> String {
    let text = badge_text(layer);
    let tooltip = match layer {
        None => tr(Text::BarDisconnected, lang).to_string(),
        Some(l) => format!("Layer {}: {}", l.index, text),
    };
    format!(
        "{{\"text\":{},\"tooltip\":{},\"class\":{}}}",
        json_string(&text),
        json_string(&tooltip),
        json_string(&badge_class(layer))
    )
}

fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(index: u8, name: &str, color: Option<[u8; 3]>) -> ActiveLayer {
        ActiveLayer { index, name: name.into(), color }
    }

    #[test]
    fn text_uses_name_then_number_then_dash() {
        assert_eq!(badge_text(Some(&layer(2, "Media", None))), "Media");
        assert_eq!(badge_text(Some(&layer(3, "  ", None))), "Layer 3");
        assert_eq!(badge_text(None), "—");
    }

    #[test]
    fn color_prefers_layer_then_swatch() {
        assert_eq!(badge_color(&layer(1, "", Some([1, 2, 3]))), [1, 2, 3]);
        let fallback = badge_color(&layer(1, "", None));
        assert_eq!(fallback, crate::layer_logic::layer_swatch(None, 1));
        assert_eq!(badge_color(&layer(1, "", Some([0, 0, 0]))), fallback);
    }

    #[test]
    fn classes() {
        assert_eq!(badge_class(Some(&layer(4, "", None))), "layer-4");
        assert_eq!(badge_class(None), "disconnected");
    }

    #[test]
    fn waybar_line_is_escaped_json() {
        let line = waybar_line(Some(&layer(1, "Say \"hi\"\\\n", None)), Lang::It);
        assert_eq!(
            line,
            "{\"text\":\"Say \\\"hi\\\"\\\\\",\"tooltip\":\"Layer 1: Say \\\"hi\\\"\\\\\",\"class\":\"layer-1\"}"
        );
        assert_eq!(
            waybar_line(None, Lang::It),
            "{\"text\":\"—\",\"tooltip\":\"Tastiera non collegata\",\"class\":\"disconnected\"}"
        );
    }
}
