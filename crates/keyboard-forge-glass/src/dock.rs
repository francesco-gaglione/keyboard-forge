//! Dock in basso, di vetro: tastiera collegata, modifiche, «Flasha» con anello di
//! avanzamento e menu «⋯». Disegna soltanto: restituisce gli eventi.
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use keyboard_forge_presentation::i18n::{text, Lang, Text};
use keyboard_forge_presentation::commands::{shortcut_of, with_shortcut, Command};
use keyboard_forge_presentation::dock::{flash_button_text, Ring};
use keyboard_forge_presentation::sheets::{Sheet, MENU};

use crate::{anim, Glass, Tokens};

pub const DOCK_H: f32 = 56.0;
const DOCK_MAX_W: f32 = 760.0;
const BUTTON_H: f32 = 40.0;
const FLASH_W: f32 = 150.0;
const MENU_W: f32 = 250.0;
const ITEM_H: f32 = 36.0;

#[derive(Debug, Default)]
pub struct DockState {
    pub menu_open: bool,
}

pub struct DockInput<'a> {
    pub keyboard: &'a str,
    pub connected: bool,
    pub changes: &'a str,
    /// Suggerimento sul numero di modifiche (dettaglio per tipo).
    pub changes_hint: Option<&'a str>,
    pub ring: Ring,
    pub busy: bool,
    /// Perché «Flasha» è spento, se lo è.
    pub blocked: Option<&'a str>,
    pub can_flash_file: bool,
    pub time: f64,
    pub reduce_motion: bool,
    pub lang: Lang,
}

#[derive(Debug, PartialEq)]
pub enum DockEvent {
    Flash,
    FlashFile,
    OpenSheet(Sheet),
    OpenPalette,
    Quit,
}

/// Rettangolo del dock in basso al centro di `screen`.
pub fn dock_rect(screen: Rect, margin: f32) -> Rect {
    let w = (screen.width() - 2.0 * margin).min(DOCK_MAX_W);
    Rect::from_center_size(Pos2::new(screen.center().x, screen.max.y - margin - DOCK_H / 2.0), Vec2::new(w, DOCK_H))
}

pub fn dock(ui: &mut egui::Ui, glass: &mut Glass, tokens: &Tokens, screen: Rect, input: &DockInput, state: &mut DockState) -> Vec<DockEvent> {
    let ppp = ui.ctx().pixels_per_point();
    let rect = dock_rect(screen, tokens.space_md);
    glass.pane(ui.painter(), rect, tokens.radius_panel, None, ppp);
    let mut events = Vec::new();
    let pad = tokens.space_md;
    // Tastiera collegata a sinistra.
    let dot = if input.connected { tokens.accent } else { tokens.text_secondary };
    let left = Pos2::new(rect.min.x + pad + 5.0, rect.center().y);
    ui.painter().circle_filled(left, 5.0, dot);
    let name = ui.painter().text(Pos2::new(left.x + 14.0, rect.center().y), Align2::LEFT_CENTER, input.keyboard, FontId::proportional(16.0), tokens.text);
    let changes = ui.painter().text(Pos2::new(name.max.x + tokens.space_lg, rect.center().y), Align2::LEFT_CENTER, input.changes, FontId::proportional(15.0), tokens.text_secondary);
    if let Some(hint) = input.changes_hint {
        ui.interact(changes, ui.make_persistent_id("dock-changes"), Sense::hover()).on_hover_text(hint);
    }

    // Menu «⋯» e «Flasha» a destra.
    let menu_btn = Rect::from_min_size(Pos2::new(rect.max.x - pad - BUTTON_H, rect.center().y - BUTTON_H / 2.0), Vec2::splat(BUTTON_H));
    let flash_btn = Rect::from_min_size(Pos2::new(menu_btn.min.x - tokens.space_sm - FLASH_W, menu_btn.min.y), Vec2::new(FLASH_W, BUTTON_H));
    let radius = CornerRadius::same(tokens.radius_control as u8);

    let menu_resp = ui.interact(menu_btn, ui.make_persistent_id("dock-menu"), Sense::click());
    let menu_fill = match tokens.theme {
        crate::Theme::Light => Color32::from_rgb(232, 230, 246),
        crate::Theme::Dark => Color32::from_rgb(52, 50, 82),
    };
    ui.painter().rect(menu_btn, radius, menu_fill, Stroke::new(1.5, if menu_resp.hovered() || state.menu_open { tokens.accent } else { tokens.text_secondary }), egui::StrokeKind::Inside);
    for dx in [-8.0, 0.0, 8.0] {
        ui.painter().circle_filled(menu_btn.center() + Vec2::new(dx, 0.0), 2.4, tokens.text);
    }
    menu_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text(Text::More, input.lang)));
    if menu_resp.clicked() {
        state.menu_open = !state.menu_open;
    }

    let enabled = input.blocked.is_none();
    let flash_resp = ui.interact(flash_btn, ui.make_persistent_id("dock-flash"), Sense::click());
    let (fill, fg) = if enabled { (tokens.accent, tokens.on_accent) } else { (tokens.text_secondary.gamma_multiply(0.12), tokens.text_secondary) };
    let stroke = if enabled { Stroke::new(1.5, tokens.accent) } else { Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.3)) };
    ui.painter().rect(flash_btn, radius, fill, stroke, egui::StrokeKind::Inside);
    if enabled && flash_resp.hovered() {
        ui.painter().rect_stroke(flash_btn.shrink(2.0), radius, Stroke::new(1.5, tokens.on_accent), egui::StrokeKind::Inside);
    }
    let label = flash_button_text(input.ring, input.busy, input.lang);
    let ring_c = Pos2::new(flash_btn.min.x + 24.0, flash_btn.center().y);
    let text_x = if input.ring == Ring::Off { flash_btn.center().x } else { flash_btn.center().x + 12.0 };
    ui.painter().text(Pos2::new(text_x, flash_btn.center().y), Align2::CENTER_CENTER, label, FontId::proportional(16.0), fg);
    draw_ring(ui, ring_c, input.ring, fg, input.time);
    flash_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    match input.blocked {
        Some(reason) => {
            flash_resp.clone().on_hover_text(reason);
        }
        None => {
            flash_resp.clone().on_hover_text(with_shortcut(text(Text::BuildAndFlash, input.lang), Command::Flash, input.lang));
        }
    }
    if enabled && flash_resp.clicked() {
        events.push(DockEvent::Flash);
    }

    let t = anim::amount(ui.ctx(), ui.make_persistent_id("dock-menu-anim"), state.menu_open, input.reduce_motion);
    if t > 0.0 {
        let live = state.menu_open;
        let outside_ok = menu_resp.clicked();
        let area = ui.max_rect();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        if let Some(e) = menu(&mut child, glass, tokens, menu_btn, rect, input, state, outside_ok, t) {
            if live {
                events.push(e);
            }
        }
    }
    events
}

/// Anello: tutto il giro in tinta tenue e, sopra, l'arco del progresso (o un arco che gira).
fn draw_ring(ui: &egui::Ui, center: Pos2, ring: Ring, color: Color32, time: f64) {
    if ring == Ring::Off {
        return;
    }
    let r = 10.0;
    let arc = |from: f32, sweep: f32, stroke: Stroke| {
        let n = 28;
        let pts: Vec<Pos2> = (0..=n).map(|i| {
            let a = from + sweep * i as f32 / n as f32;
            center + Vec2::new(a.cos(), a.sin()) * r
        }).collect();
        Shape::line(pts, stroke)
    };
    let top = -std::f32::consts::FRAC_PI_2;
    let tau = std::f32::consts::TAU;
    ui.painter().add(arc(top, tau, Stroke::new(2.5, color.gamma_multiply(0.35))));
    match ring {
        Ring::Fraction(f) => {
            ui.painter().add(arc(top, tau * f.clamp(0.0, 1.0), Stroke::new(2.5, color)));
        }
        Ring::Spinning => {
            ui.painter().add(arc(top + (time as f32 * 4.0) % tau, tau * 0.3, Stroke::new(2.5, color)));
            ui.ctx().request_repaint();
        }
        Ring::Off => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn menu(ui: &mut egui::Ui, glass: &mut Glass, tokens: &Tokens, button: Rect, dock: Rect, input: &DockInput, state: &mut DockState, just_opened: bool, open_t: f32) -> Option<DockEvent> {
    let ppp = ui.ctx().pixels_per_point();
    let rows = MENU.len() + 3;
    let pad = tokens.space_sm;
    let h = rows as f32 * ITEM_H + 2.0 * pad + 8.0;
    let rect = Rect::from_min_size(Pos2::new(dock.max.x - MENU_W, dock.min.y - tokens.space_sm - h + anim::lift(open_t)), Vec2::new(MENU_W, h));
    glass.alpha = anim::alpha(open_t);
    glass.pane(ui.painter(), rect, tokens.radius_panel, None, ppp);
    glass.alpha = 1.0;
    ui.set_opacity(anim::alpha(open_t));
    let mut event = None;
    let mut y = rect.min.y + pad;
    let item_rect = |y: f32| Rect::from_min_size(Pos2::new(rect.min.x + pad, y), Vec2::new(MENU_W - 2.0 * pad, ITEM_H));
    let radius = CornerRadius::same(tokens.radius_control as u8);
    // Prima voce: la palette con tutti i comandi e la sua scorciatoia.
    let r = item_rect(y);
    let resp = ui.interact(r, ui.make_persistent_id("dock-menu-palette"), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, radius, tokens.accent.gamma_multiply(0.25));
    }
    ui.painter().text(Pos2::new(r.min.x + tokens.space_sm, r.center().y), Align2::LEFT_CENTER, text(Text::AllCommands, input.lang), FontId::proportional(16.0), tokens.text);
    shortcut_hint(ui, tokens, input.lang, r, Command::OpenPalette);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text(Text::AllCommands, input.lang)));
    if resp.clicked() {
        event = Some(DockEvent::OpenPalette);
        state.menu_open = false;
    }
    y += ITEM_H;
    for sheet in MENU {
        let r = item_rect(y);
        let resp = ui.interact(r, ui.make_persistent_id(("dock-menu-sheet", sheet.title(input.lang))), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, radius, tokens.accent.gamma_multiply(0.25));
        }
        ui.painter().text(Pos2::new(r.min.x + tokens.space_sm, r.center().y), Align2::LEFT_CENTER, sheet.title(input.lang), FontId::proportional(16.0), tokens.text);
        shortcut_hint(ui, tokens, input.lang, r, Command::OpenSheet(sheet));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, sheet.title(input.lang)));
        if resp.clicked() {
            event = Some(DockEvent::OpenSheet(sheet));
            state.menu_open = false;
        }
        y += ITEM_H;
    }
    // Separatore e voce attiva.
    y += 4.0;
    ui.painter().line_segment([Pos2::new(rect.min.x + pad, y - 2.0), Pos2::new(rect.max.x - pad, y - 2.0)], Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.5)));
    let r = item_rect(y);
    let resp = ui.interact(r, ui.make_persistent_id("dock-menu-file"), Sense::click());
    let on = input.can_flash_file;
    if on && resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(tokens.radius_control as u8), tokens.accent.gamma_multiply(0.25));
    }
    let color = if on { tokens.text } else { tokens.text_secondary };
    ui.painter().text(Pos2::new(r.min.x + tokens.space_sm, r.center().y), Align2::LEFT_CENTER, text(Text::CmdFlashFile, input.lang), FontId::proportional(16.0), color);
    if on {
        shortcut_hint(ui, tokens, input.lang, r, Command::FlashFile);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, text(Text::FlashFile, input.lang)));
    if on && resp.clicked() {
        event = Some(DockEvent::FlashFile);
        state.menu_open = false;
    }
    let r = item_rect(y + ITEM_H);
    let resp = ui.interact(r, ui.make_persistent_id("dock-menu-quit"), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, radius, tokens.accent.gamma_multiply(0.25));
    }
    ui.painter().text(Pos2::new(r.min.x + tokens.space_sm, r.center().y), Align2::LEFT_CENTER, text(Text::CmdQuit, input.lang), FontId::proportional(16.0), tokens.text);
    shortcut_hint(ui, tokens, input.lang, r, Command::Quit);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text(Text::CmdQuit, input.lang)));
    if resp.clicked() {
        event = Some(DockEvent::Quit);
        state.menu_open = false;
    }
    let outside = ui.ctx().input(|i| i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|p| !rect.contains(p) && !button.contains(p)));
    if (outside && !just_opened) || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
        state.menu_open = false;
    }
    event
}

/// Scorciatoia del comando, a destra della riga (se ce l'ha).
fn shortcut_hint(ui: &egui::Ui, tokens: &Tokens, lang: Lang, row: Rect, command: Command) {
    if let Some(s) = shortcut_of(command) {
        ui.painter().text(Pos2::new(row.max.x - tokens.space_sm, row.center().y), Align2::RIGHT_CENTER, s.label(lang), FontId::proportional(14.0), tokens.text_secondary);
    }
}
