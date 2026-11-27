//! Schermata di avvio (nessuna tastiera collegata) ed errore fatale, di vetro.
//! Disegnano soltanto e restituiscono eventi: li applica l'app.
use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Layout, Rect, RichText, Sense, Stroke, Vec2};
use keyboard_forge_application::ports::split_fix_command;
use keyboard_forge_domain::{Device, Fingerprint};
use keyboard_forge_presentation::i18n::{text, Lang, Text};

use crate::style::{remember_height, remembered_height, secondary_button};
use crate::{Glass, Tokens};

const PANE_W: f32 = 640.0;
const ROW_H: f32 = 64.0;
/// Righe di tastiere mostrate prima di scorrere.
const MAX_ROWS: usize = 4;
const FATAL_W: f32 = 600.0;

pub struct StartInput<'a> {
    pub devices: &'a [Device],
    pub connect_error: Option<&'a str>,
    pub copied_fix: bool,
    pub lang: Lang,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StartEvent {
    Connect(Fingerprint),
    /// Tastiera già in modalità reset: apre il flash di un file.
    FlashDevice(Fingerprint),
    CopyFix(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum FatalEvent {
    CopyLogs,
    Dismiss,
}

fn accent_button(ui: &mut egui::Ui, tokens: &Tokens, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).size(16.0).strong().color(tokens.on_accent)).fill(tokens.accent).min_size(Vec2::new(110.0, 36.0)))
}

/// Altezza del pannello di benvenuto per questo contenuto.
fn start_height(input: &StartInput) -> f32 {
    let rows = input.devices.len().clamp(1, MAX_ROWS) as f32;
    let error = match input.connect_error {
        Some(e) if split_fix_command(e).1.is_some() => 190.0,
        Some(_) => 130.0,
        None => 0.0,
    };
    150.0 + rows * (ROW_H + 8.0) + error
}

pub fn start_screen(ui: &mut egui::Ui, glass: &mut Glass, tokens: &Tokens, area: Rect, input: &StartInput) -> Vec<StartEvent> {
    let mut events = Vec::new();
    let ppp = ui.ctx().pixels_per_point();
    let h = start_height(input).min(area.height() - 2.0 * tokens.space_md);
    let rect = Rect::from_center_size(area.center(), Vec2::new(PANE_W.min(area.width() - 2.0 * tokens.space_md), h));
    glass.pane(ui.painter(), rect, tokens.radius_panel, None, ppp);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(tokens.space_lg)), |ui| {
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("Keyboard Forge").size(32.0).strong().color(tokens.text));
            ui.label(RichText::new(text(Text::StartSubtitle, input.lang)).size(15.0).color(tokens.text_secondary));
        });
        ui.add_space(tokens.space_md);
        if input.devices.is_empty() {
            empty_state(ui, tokens, input.lang);
        } else {
            ui.label(RichText::new(text(Text::KeyboardsFound, input.lang)).size(15.0).color(tokens.text_secondary));
            egui::ScrollArea::vertical().max_height(MAX_ROWS as f32 * (ROW_H + 8.0)).auto_shrink([false, true]).show(ui, |ui| {
                for device in input.devices {
                    device_row(ui, tokens, input.lang, device, &mut events);
                }
            });
        }
        if let Some(error) = input.connect_error {
            ui.add_space(tokens.space_sm);
            error_box(ui, tokens, input.lang, error, input.copied_fix, &mut events);
        }
    });
    events
}

fn empty_state(ui: &mut egui::Ui, tokens: &Tokens, lang: Lang) {
    ui.vertical_centered(|ui| {
        ui.add_space(tokens.space_md);
        ui.label(RichText::new(text(Text::NoticeNoKeyboard, lang)).size(20.0).color(tokens.text));
        ui.add_space(tokens.space_xs);
        ui.horizontal_centered(|ui| {
            let hint = text(Text::PlugInVoyager, lang);
            let w = ui.fonts_mut(|f| f.layout_no_wrap(hint.to_owned(), egui::FontId::proportional(15.0), Color32::WHITE).size().x) + 22.0 + ui.spacing().item_spacing.x;
            ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
            ui.add(egui::Spinner::new().size(22.0).color(tokens.accent));
            ui.label(RichText::new(hint).size(15.0).color(tokens.text_secondary));
        });
    });
}

fn device_row(ui: &mut egui::Ui, tokens: &Tokens, lang: Lang, device: &Device, events: &mut Vec<StartEvent>) {
    let can_connect = !device.bootloader && device.model.has_layout();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::hover());
    let radius = CornerRadius::same(tokens.radius_control as u8);
    ui.painter().rect(rect, radius, tokens.text.gamma_multiply(0.07), Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.45)), egui::StrokeKind::Inside);
    let inner = rect.shrink2(Vec2::new(tokens.space_md, 0.0));
    ui.painter().circle_filled(egui::pos2(inner.min.x + 5.0, rect.center().y), 5.0, if can_connect { tokens.accent } else { tokens.text_secondary });
    let name_y = if device.bootloader { rect.center().y - 11.0 } else { rect.center().y };
    ui.painter().text(egui::pos2(inner.min.x + 20.0, name_y), Align2::LEFT_CENTER, &device.friendly_name, egui::FontId::proportional(18.0), tokens.text);
    if device.bootloader {
        ui.painter().text(egui::pos2(inner.min.x + 20.0, rect.center().y + 12.0), Align2::LEFT_CENTER, text(Text::ResetMode, lang), egui::FontId::proportional(14.0), tokens.text_secondary);
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(Layout::right_to_left(Align::Center)), |ui| {
        if can_connect && accent_button(ui, tokens, text(Text::Connect, lang)).clicked() {
            events.push(StartEvent::Connect(device.fingerprint));
        }
        if device.bootloader && secondary_button(ui, tokens, text(Text::FlashFile, lang)).clicked() {
            events.push(StartEvent::FlashDevice(device.fingerprint));
        }
    });
    ui.add_space(tokens.space_sm);
}

/// Perché la tastiera non si è aperta, con il comando che lo risolve (permessi udev).
fn error_box(ui: &mut egui::Ui, tokens: &Tokens, lang: Lang, message: &str, copied: bool, events: &mut Vec<StartEvent>) {
    let (why, command) = split_fix_command(message);
    egui::Frame::new()
        .fill(tokens.danger.gamma_multiply(0.12))
        .stroke(Stroke::new(1.5, tokens.danger))
        .corner_radius(CornerRadius::same(tokens.radius_control as u8))
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text(Text::CannotTalk, lang)).size(15.0).strong().color(tokens.danger));
            ui.label(RichText::new(why.trim()).size(14.0).color(tokens.text));
            if let Some(command) = command {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(command).monospace().size(13.0).color(tokens.text));
                    if secondary_button(ui, tokens, text(if copied { Text::Copied } else { Text::Copy }, lang)).clicked() {
                        events.push(StartEvent::CopyFix(command.to_owned()));
                    }
                });
            }
        });
}

/// Errore fatale: foglio sovrapposto con il messaggio e i log da mandare.
pub fn fatal_sheet(ctx: &egui::Context, glass: &mut Glass, tokens: &Tokens, message: &str, copied_logs: bool, lang: Lang) -> Vec<FatalEvent> {
    let mut events = Vec::new();
    let ppp = ctx.pixels_per_point();
    let modal = egui::Modal::new(egui::Id::unique("glass_fatal")).frame(egui::Frame::NONE).show(ctx, |ui| {
        let hid = egui::Id::unique("glass_fatal_h");
        let max_h = ctx.content_rect().height() - 2.0 * tokens.space_lg;
        let rect = Rect::from_min_size(ui.available_rect_before_wrap().min, Vec2::new(FATAL_W, remembered_height(ctx, hid, 220.0).min(max_h)));
        ui.allocate_rect(rect, Sense::hover());
        glass.pane(ui.painter(), rect, tokens.radius_panel, None, ppp);
        let used = ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(tokens.space_lg)), |ui| {
            ui.label(RichText::new(text(Text::SheetWrong, lang)).size(24.0).strong().color(tokens.danger));
            ui.add_space(tokens.space_sm);
            egui::Frame::new()
                .fill(tokens.text.gamma_multiply(0.07))
                .stroke(Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.45)))
                .corner_radius(CornerRadius::same(tokens.radius_control as u8))
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical().max_height(110.0).auto_shrink([false, true]).show(ui, |ui| {
                        ui.label(RichText::new(message).monospace().size(14.0).color(tokens.text));
                    });
                });
            ui.add_space(tokens.space_sm);
            ui.label(RichText::new(text(Text::FatalHint, lang)).size(15.0).color(tokens.text_secondary));
            ui.add_space(tokens.space_md);
            ui.horizontal(|ui| {
                let fill = match tokens.theme {
                    crate::Theme::Light => Color32::from_rgb(232, 230, 246),
                    crate::Theme::Dark => Color32::from_rgb(52, 50, 82),
                };
                let copy = egui::Button::new(RichText::new(text(if copied_logs { Text::LogsCopied } else { Text::CopyLogs }, lang)).size(16.0).color(tokens.text)).fill(fill).stroke(Stroke::new(1.5, tokens.text_secondary)).min_size(Vec2::new(110.0, 36.0));
                if ui.add(copy).clicked() {
                    events.push(FatalEvent::CopyLogs);
                }
                if accent_button(ui, tokens, text(Text::BackToForge, lang)).clicked() {
                    events.push(FatalEvent::Dismiss);
                }
            });
        });
        remember_height(ctx, hid, used.response.rect.height() + 2.0 * tokens.space_lg, false);
    });
    if modal.should_close() && !events.contains(&FatalEvent::Dismiss) {
        events.push(FatalEvent::Dismiss);
    }
    events
}
