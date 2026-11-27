//! Foglio del flash: vetro centrato sopra la finestra attenuata, quattro passi
//! (compila, reset, scrittura, fatto) e, sotto, ciò che serve al passo corrente.
//! Disegna soltanto: restituisce gli eventi, li applica l'app.
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Vec2};
use keyboard_forge_application::state::{BuildFailure, BuildStatus};
use keyboard_forge_domain::{FlashStep, KeyboardModel, ProblemPlace};
use keyboard_forge_presentation::dock::{reset_hint, reset_warning, sheet_title, step_labels};
use keyboard_forge_presentation::flash_steps::{step_states, StepState};
use keyboard_forge_presentation::flash_text::flash_phase_text;
use keyboard_forge_presentation::i18n::{msg, text, Lang, Msg, Text};
use keyboard_forge_presentation::problem_text::{go_to_label, problem_text};

use crate::style::{remember_height, remembered_height, secondary_button};
use crate::{Glass, Tokens};

const SHEET_W: f32 = 640.0;
const SHEET_H: f32 = 220.0;

/// Ciò che il foglio disegna, già calcolato.
pub struct SheetInput<'a> {
    pub build: &'a BuildStatus,
    pub step: Option<&'a FlashStep>,
    pub has_bootloader: bool,
    pub model: KeyboardModel,
    pub format: &'a str,
    pub built: bool,
    /// Scelta del file in corso su un altro thread.
    pub picking: bool,
    /// Nome del layer dell'errore del generatore, se è su un tasto.
    pub problem_layer: Option<&'a str>,
    pub lang: Lang,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FlashEvent {
    Build,
    Retry,
    Close,
    PickFirmware,
    GoTo(ProblemPlace),
}

pub fn flash_sheet(ctx: &egui::Context, glass: &mut Glass, tokens: &Tokens, input: &SheetInput) -> Vec<FlashEvent> {
    let mut events = Vec::new();
    let ppp = ctx.pixels_per_point();
    egui::Modal::new(egui::Id::unique("glass_flash_sheet")).frame(egui::Frame::NONE).show(ctx, |ui| {
        // Altezza del passo più alto visto finora: non cambia da un passo all'altro.
        let hid = egui::Id::unique("glass_flash_h");
        let max_h = ctx.content_rect().height() - 2.0 * tokens.space_lg;
        let rect = Rect::from_min_size(ui.available_rect_before_wrap().min, Vec2::new(SHEET_W, remembered_height(ctx, hid, SHEET_H).min(max_h)));
        ui.allocate_rect(rect, Sense::hover());
        glass.pane(ui.painter(), rect, tokens.radius_panel, None, ppp);
        let inner = rect.shrink(tokens.space_lg);
        let used = ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            let failed = matches!(input.build, BuildStatus::Failed(_));
            steps_row(ui, tokens, input.lang, &step_states(input.step, input.has_bootloader, input.built, failed));
            ui.add_space(tokens.space_md);
            body(ui, tokens, input, &mut events);
        });
        remember_height(ctx, hid, used.response.rect.height() + 2.0 * tokens.space_lg, true);
    });
    events
}

fn steps_row(ui: &mut egui::Ui, tokens: &Tokens, lang: Lang, states: &[StepState; 4]) {
    ui.horizontal(|ui| {
        for (i, (label, state)) in step_labels(lang).iter().zip(states).enumerate() {
            if i > 0 {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(34.0, 24.0), Sense::hover());
                let color = if *state == StepState::Pending { tokens.text_secondary.gamma_multiply(0.5) } else { tokens.accent };
                ui.painter().line_segment([rect.left_center(), rect.right_center()], Stroke::new(2.0, color));
            }
            step_mark(ui, tokens, i + 1, *state);
            let label = RichText::new(*label).size(15.0).color(if *state == StepState::Current { tokens.text } else { tokens.text_secondary });
            ui.label(if *state == StepState::Current { label.strong() } else { label });
        }
    });
}

/// Cerchio del passo, disegnato (i font non hanno i simboli di spunta e croce).
fn step_mark(ui: &mut egui::Ui, tokens: &Tokens, number: usize, state: StepState) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
    let (c, p) = (rect.center(), ui.painter());
    let on = Stroke::new(2.0, tokens.on_accent);
    match state {
        StepState::Done => {
            p.circle_filled(c, 12.0, tokens.accent);
            p.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(-1.5, 4.0)], on);
            p.line_segment([c + Vec2::new(-1.5, 4.0), c + Vec2::new(5.5, -4.0)], on);
        }
        StepState::Current => {
            p.circle_filled(c, 12.0, tokens.accent);
            p.text(c, Align2::CENTER_CENTER, number.to_string(), FontId::proportional(14.0), tokens.on_accent);
        }
        StepState::Pending => {
            p.circle_stroke(c, 11.5, Stroke::new(1.5, tokens.text_secondary));
            p.text(c, Align2::CENTER_CENTER, number.to_string(), FontId::proportional(14.0), tokens.text_secondary);
        }
        StepState::Failed => {
            p.circle_filled(c, 12.0, tokens.danger);
            let white = Stroke::new(2.0, if tokens.theme == crate::Theme::Dark { Color32::BLACK } else { Color32::WHITE });
            p.line_segment([c + Vec2::new(-4.0, -4.0), c + Vec2::new(4.0, 4.0)], white);
            p.line_segment([c + Vec2::new(-4.0, 4.0), c + Vec2::new(4.0, -4.0)], white);
        }
        StepState::Skipped => {
            p.circle_stroke(c, 11.5, Stroke::new(1.5, tokens.text_secondary));
            p.line_segment([c + Vec2::new(-4.0, 0.0), c + Vec2::new(4.0, 0.0)], Stroke::new(1.5, tokens.text_secondary));
        }
    }
}

fn accent_button(ui: &mut egui::Ui, tokens: &Tokens, text: &str, enabled: bool) -> egui::Response {
    ui.add_enabled(enabled, egui::Button::new(RichText::new(text).size(15.0).color(tokens.on_accent)).fill(tokens.accent))
}

fn title(ui: &mut egui::Ui, tokens: &Tokens, text: &str, color: Color32) {
    let _ = tokens;
    ui.label(RichText::new(text).size(20.0).strong().color(color));
}

/// Riquadro con bordo colorato per avvisi ed errori.
fn note(ui: &mut egui::Ui, tokens: &Tokens, text: &str, border: Color32) {
    egui::Frame::new().stroke(Stroke::new(1.5, border)).corner_radius(CornerRadius::same(tokens.radius_control as u8)).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(text).size(15.0).color(tokens.text));
    });
}

fn body(ui: &mut egui::Ui, tokens: &Tokens, input: &SheetInput, events: &mut Vec<FlashEvent>) {
    let lang = input.lang;
    let heading = sheet_title(input.build, input.step, lang);
    let board = if input.model.has_layout() { input.model.display_name() } else { text(Text::BoardWord, lang) };
    match input.step {
        None => match input.build {
            BuildStatus::Building(line) => {
                title(ui, tokens, heading, tokens.text);
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(22.0).color(tokens.accent));
                    ui.label(RichText::new(text(Text::BuildMinute, lang)).size(15.0).color(tokens.text));
                });
                ui.label(RichText::new(line).monospace().size(13.0).color(tokens.text_secondary));
                ui.add_space(tokens.space_sm);
                note(ui, tokens, &msg(&Msg::ResetFirst { warning: reset_warning(lang) }, lang), tokens.accent);
            }
            BuildStatus::Failed(error) => {
                title(ui, tokens, heading, tokens.danger);
                let go_to = match error {
                    BuildFailure::Generator(problem) => {
                        note(ui, tokens, &problem_text(problem, input.problem_layer, lang), tokens.danger);
                        go_to_label(&problem.place, lang).map(|label| (label, problem.place))
                    }
                    BuildFailure::Text(text) => {
                        note(ui, tokens, text, tokens.danger);
                        None
                    }
                };
                ui.add_space(tokens.space_sm);
                ui.horizontal(|ui| {
                    if let Some((label, place)) = go_to {
                        if accent_button(ui, tokens, label, true).clicked() {
                            events.push(FlashEvent::GoTo(place));
                        }
                    }
                    if accent_button(ui, tokens, text(Text::NoticeRetry, lang), true).clicked() {
                        events.push(FlashEvent::Build);
                    }
                    if secondary_button(ui, tokens, text(Text::Close, lang)).clicked() {
                        events.push(FlashEvent::Close);
                    }
                });
            }
            BuildStatus::Idle => {
                title(ui, tokens, heading, tokens.text);
                if secondary_button(ui, tokens, text(Text::Close, lang)).clicked() {
                    events.push(FlashEvent::Close);
                }
            }
        },
        Some(FlashStep::WaitingForBootloader) => {
            title(ui, tokens, heading, tokens.text);
            ui.label(RichText::new(reset_hint(input.model, lang)).size(15.0).color(tokens.text_secondary));
            note(ui, tokens, reset_warning(lang), tokens.accent);
            ui.add_space(tokens.space_xs);
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(22.0).color(tokens.accent));
                ui.label(RichText::new(text(Text::WaitingReset, lang)).size(15.0).color(tokens.text));
            });
            if secondary_button(ui, tokens, text(Text::Cancel, lang)).clicked() {
                events.push(FlashEvent::Close);
            }
        }
        Some(FlashStep::SelectFirmware) => {
            title(ui, tokens, heading, tokens.text);
            ui.label(RichText::new(msg(&Msg::ChooseFile { format: input.format, board }, lang)).size(15.0).color(tokens.text));
            ui.add_space(tokens.space_sm);
            ui.horizontal(|ui| {
                if accent_button(ui, tokens, text(Text::ChooseFile, lang), !input.picking).clicked() {
                    events.push(FlashEvent::PickFirmware);
                }
                if secondary_button(ui, tokens, text(Text::Cancel, lang)).clicked() {
                    events.push(FlashEvent::Close);
                }
            });
        }
        Some(step @ FlashStep::Flashing { phase, .. }) => {
            title(ui, tokens, heading, tokens.text);
            ui.add(egui::ProgressBar::new(step.fraction()).desired_width(SHEET_W - 2.0 * 24.0).fill(tokens.accent).text(RichText::new(format!("{:.0}%", step.fraction() * 100.0)).color(tokens.on_accent)));
            ui.label(RichText::new(flash_phase_text(phase, lang)).size(15.0).color(tokens.text_secondary));
            note(ui, tokens, text(Text::DoNotUnplug, lang), tokens.accent);
        }
        Some(FlashStep::Complete) => {
            title(ui, tokens, heading, tokens.text);
            ui.label(RichText::new(text(Text::FlashDone, lang)).size(15.0).color(tokens.text));
            ui.add_space(tokens.space_sm);
            if accent_button(ui, tokens, text(Text::Close, lang), true).clicked() {
                events.push(FlashEvent::Close);
            }
        }
        Some(FlashStep::Failed(error)) => {
            title(ui, tokens, heading, tokens.danger);
            note(ui, tokens, error, tokens.danger);
            ui.add_space(tokens.space_sm);
            ui.horizontal(|ui| {
                if accent_button(ui, tokens, text(Text::NoticeRetry, lang), true).clicked() {
                    events.push(FlashEvent::Retry);
                }
                if secondary_button(ui, tokens, text(Text::Close, lang)).clicked() {
                    events.push(FlashEvent::Close);
                }
            });
        }
    }
}

/// Foglio forzato per gli screenshot (`--demo-state flash-*`): niente nucleo.
pub fn forced(name: &str) -> Option<keyboard_forge_presentation::flash_steps::FlashView> {
    keyboard_forge_presentation::mode::DemoState::from_name(name).and_then(keyboard_forge_presentation::flash_steps::forced_view)
}
