//! Pannello dei consigli della heatmap, senza egui: dal layout e dalla heatmap correnti
//! al testo di ogni consiglio e all'azione di «Applica».
use crate::i18n::{msg, Lang, Msg};
use keyboard_forge_domain::advice::{advise, Advice, MIN_TOTAL_PRESSES};
use keyboard_forge_domain::{voyager_finger, Finger, Hand, Heatmap, Layout};

/// Che cosa fa «Applica».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdviceAction {
    /// Passa a Modifica e apre l'ispettore sul tasto (e sul suo layer).
    OpenKey { layer: usize, index: usize },
    /// Mostra il layer in heatmap.
    ShowLayer(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdviceItem {
    pub text: String,
    /// `None`: consiglio senza tasto, nessun pulsante.
    pub action: Option<AdviceAction>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AdviceView {
    /// Meno di 1000 pressioni in tutto.
    NotEnough { total: u64 },
    /// Pressioni a sufficienza ma nulla da dire.
    Nothing,
    Items(Vec<AdviceItem>),
}

fn tenths(part: u64, total: u64) -> usize {
    if total == 0 {
        0
    } else {
        (part as f64 * 1000.0 / total as f64).round() as usize
    }
}

/// Etichetta del tasto (quella che si legge sulla tessera); senza, «Layer, tasto N».
fn key_label(layout: &Layout, layer: usize, index: usize, with_layer: bool, lang: Lang) -> String {
    let main = layout.layer(layer).and_then(|l| l.keys.get(index)).map(|k| k.labels().main).unwrap_or_default();
    let title = layout.layer_title(layer);
    if main.trim().is_empty() {
        return msg(&Msg::LayerKey { layer: &title, number: index }, lang);
    }
    if with_layer {
        format!("{main} ({title})")
    } else {
        main
    }
}

fn finger_of(index: usize) -> (Hand, Finger) {
    voyager_finger(index).map_or((Hand::Left, Finger::Index), |f| (f.hand, f.finger))
}

/// Testo e azione di un consiglio.
pub fn item(layout: &Layout, heatmap: &Heatmap, advice: &Advice, lang: Lang) -> AdviceItem {
    let label = |l, i| key_label(layout, l, i, false, lang);
    match *advice {
        Advice::SwapKeys { layer, from, to, from_count, .. } => {
            let (hand, finger) = finger_of(from);
            let title = layout.layer_title(layer);
            let m = Msg::AdviceSwap {
                layer: &title,
                from: &label(layer, from),
                to: &label(layer, to),
                tenths: tenths(from_count as u64, heatmap.total(layer)),
                hand,
                finger,
            };
            AdviceItem { text: msg(&m, lang), action: Some(AdviceAction::OpenKey { layer, index: from }) }
        }
        Advice::UnusedKey { layer, index } => {
            let title = layout.layer_title(layer);
            let m = Msg::AdviceUnused { layer: &title, key: &label(layer, index) };
            AdviceItem { text: msg(&m, lang), action: Some(AdviceAction::OpenKey { layer, index }) }
        }
        Advice::FingerOverload { hand, finger, share_percent } => AdviceItem {
            text: msg(&Msg::AdviceFinger { hand, finger, tenths: (share_percent * 10.0).round() as usize }, lang),
            action: None,
        },
        Advice::HandOverload { hand, share_percent } => AdviceItem {
            text: msg(&Msg::AdviceHand { hand, tenths: (share_percent * 10.0).round() as usize }, lang),
            action: None,
        },
        Advice::IdleLayer { layer, share_percent } => {
            let title = layout.layer_title(layer);
            AdviceItem {
                text: msg(&Msg::AdviceIdle { layer: &title, tenths: (share_percent * 10.0).round() as usize }, lang),
                action: Some(AdviceAction::ShowLayer(layer)),
            }
        }
        Advice::SameFingerPair { a, b, hand, finger, count } => {
            let cross = a.0 != b.0;
            let (la, lb) = (key_label(layout, a.0, a.1, cross, lang), key_label(layout, b.0, b.1, cross, lang));
            let m = Msg::AdviceSameFinger { a: &la, b: &lb, hand, finger, count: count as usize };
            AdviceItem { text: msg(&m, lang), action: Some(AdviceAction::OpenKey { layer: a.0, index: a.1 }) }
        }
        Advice::LayerKeyReach { layer, index, far_layer, far_index, count } => {
            let cross = layer != far_layer;
            let (lk, lf) = (key_label(layout, layer, index, true, lang), key_label(layout, far_layer, far_index, cross, lang));
            let m = Msg::AdviceReach { layer_key: &lk, far: &lf, count: count as usize };
            AdviceItem { text: msg(&m, lang), action: Some(AdviceAction::OpenKey { layer, index }) }
        }
    }
}

/// Consigli per layout e heatmap correnti.
pub fn build(layout: &Layout, heatmap: &Heatmap, lang: Lang) -> AdviceView {
    let total: u64 = (0..heatmap.keys.len()).map(|l| heatmap.total(l)).sum();
    if total < MIN_TOTAL_PRESSES {
        return AdviceView::NotEnough { total };
    }
    let items: Vec<AdviceItem> = advise(layout, heatmap).iter().map(|a| item(layout, heatmap, a, lang)).collect();
    if items.is_empty() {
        AdviceView::Nothing
    } else {
        AdviceView::Items(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyboard_forge_domain::layout::{Key, KeyAction, Layer, Revision};
    use keyboard_forge_domain::KeyboardModel;

    fn layout() -> Layout {
        let key = |c: &str| Key { tap: Some(KeyAction { code: c.into(), ..Default::default() }), ..Default::default() };
        Layout {
            hash_id: "h".into(),
            title: "t".into(),
            geometry: KeyboardModel::Voyager,
            revision: Revision {
                hash_id: "r".into(),
                title: "t".into(),
                model: "voyager".into(),
                created_at: String::new(),
                layers: vec![Layer {
                    title: "Base".into(),
                    position: 0,
                    color: None,
                    keys: (0..52).map(|i| key(if i == 1 { "KC_SCLN" } else if i == 15 { "KC_QUOTE" } else { "KC_COMMA" })).collect(),
                }],
                qmk_version: "25.0".into(),
                config: Default::default(),
                combos: vec![],
                swatch: vec![],
            },
            private: false,
        }
    }

    #[test]
    fn demo_heatmap_gives_some_advice() {
        let AdviceView::Items(items) = build(&layout(), &crate::board::demo_heatmap(1, 52), Lang::It) else { panic!("no advice") };
        assert!(items.len() >= 2);
    }

    #[test]
    fn few_presses_give_the_empty_state() {
        let mut h = Heatmap::new("r", 1, 52);
        h.keys[0][1] = 999;
        assert_eq!(build(&layout(), &h, Lang::It), AdviceView::NotEnough { total: 999 });
    }

    #[test]
    fn swap_advice_names_the_keys_and_opens_the_first() {
        let mut h = Heatmap::new("r", 1, 52);
        h.keys[0][1] = 60; // awkward: little finger, 6% of 1000
        h.keys[0][15] = 1;
        h.keys[0][16] = 939;
        let AdviceView::Items(items) = build(&layout(), &h, Lang::It) else { panic!("expected advice") };
        let swap = items.iter().find(|i| i.action == Some(AdviceAction::OpenKey { layer: 0, index: 1 })).expect("swap");
        assert!(swap.text.contains("6%"), "{}", swap.text);
        assert!(!swap.text.contains(" 1 ") && swap.text.contains("scambialo"), "{}", swap.text);
        let en = item(&layout(), &h, &Advice::SwapKeys { layer: 0, from: 1, to: 15, from_count: 60, to_count: 1 }, Lang::En);
        assert!(en.text.contains("swap it with"), "{}", en.text);
        assert!(en.text.contains("Base"), "{}", en.text);
    }

    #[test]
    fn keyless_advice_has_no_apply_and_idle_layer_shows_it() {
        let l = layout();
        let h = Heatmap::new("r", 1, 52);
        let f = item(&l, &h, &Advice::FingerOverload { hand: Hand::Left, finger: Finger::Pinky, share_percent: 16.4 }, Lang::It);
        assert_eq!(f.action, None);
        assert!(f.text.contains("mignolo sinistro") && f.text.contains("16,4%"), "{}", f.text);
        let idle = item(&l, &h, &Advice::IdleLayer { layer: 0, share_percent: 0.4 }, Lang::En);
        assert_eq!(idle.action, Some(AdviceAction::ShowLayer(0)));
        assert!(idle.text.contains("0.4%"), "{}", idle.text);
    }
}
