//! Fogli di vetro sovrapposti: Versioni, Log, Smart Layers, Impostazioni dell'app e
//! Oryx. Stesso stile del foglio del flash; disegnano soltanto e restituiscono eventi,
//! li applica l'app.
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Rect, RichText, Sense, Stroke, Vec2};
use keyboard_forge_application::ports::FlashedVersion;
use keyboard_forge_application::state::SmartLayersView;
use keyboard_forge_application::LogEntry;
use keyboard_forge_domain::{LanguagePreference, LogLevel, OverlayAppearance, OverlayPosition, Settings, ThemePreference};
pub use keyboard_forge_presentation::sheets::Sheet;
use keyboard_forge_presentation::sheets::{clamp_layer, foreground_text, overlay_position_text, SettingChange, AUTH_PHRASE_URL, ORYX_URL};
use keyboard_forge_presentation::i18n::{msg, text, Lang, Msg, Text};
use keyboard_forge_presentation::versions_text;

use crate::anim;
use crate::style::{remember_height, remembered_height, secondary_button};
use crate::{Glass, Theme, Tokens};

const SHEET_W: f32 = 760.0;
const SHEET_H: f32 = 620.0;

/// Stato dei campi dei fogli (non sta nel nucleo): si azzera ogni volta che se ne apre uno.
#[derive(Clone, Debug, Default)]
pub struct SheetState {
    pub version_confirm: Option<String>,
    /// Testo della porta; `None` = ancora quello salvato.
    pub port_text: Option<String>,
    pub confirm_reset: bool,
    pub update_message: Option<String>,
    pub copied_logs: bool,
    pub new_app: String,
    pub new_layer: u8,
    pub running_apps: Vec<String>,
    pub code: String,
    /// Accesso a Oryx in corso.
    pub busy: bool,
    pub error: Option<String>,
    /// Porta la sezione «Sovrimpressione» in vista alla prossima resa (anteprime e prove).
    pub scroll_to_overlay: bool,
}

/// Ciò che i fogli mostrano, già preso dal nucleo.
pub struct SheetData<'a> {
    pub lang: Lang,
    pub versions: &'a [FlashedVersion],
    pub has_layout: bool,
    pub edited: usize,
    /// Dal più recente al meno recente.
    pub logs: &'a [&'a LogEntry],
    /// `None` = nessun layout caricato.
    pub smart: Option<&'a SmartLayersView>,
    pub layer_titles: &'a [String],
    pub settings: &'a Settings,
    pub autostart: bool,
    pub api_running: bool,
    pub version: &'a str,
    pub signed_in_as: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SheetEvent {
    Close,
    ReopenVersion(String),
    CopyLogs,
    SmartEnabled(bool),
    /// Sovrimpressione accesa o spenta (`Forge::set_overlay`).
    Overlay(bool),
    /// Posizione, larghezza e opacità della sovrimpressione (`Forge::set_overlay_appearance`).
    OverlayLook(keyboard_forge_domain::OverlayAppearance),
    AddBinding { app: String, layer: u8 },
    RemoveBinding(u64),
    RefreshApps,
    Setting(SettingChange),
    Autostart(bool),
    SavePort(String),
    CheckUpdates,
    ResetData,
    SignIn(String),
    SignOut,
    OpenUrl(String),
}

pub fn sheet(ctx: &egui::Context, glass: &mut Glass, tokens: &Tokens, kind: Sheet, data: &SheetData, state: &mut SheetState, open_t: f32) -> Vec<SheetEvent> {
    let mut events = Vec::new();
    let ppp = ctx.pixels_per_point();
    let max_h = SHEET_H.min(ctx.content_rect().height() - 2.0 * tokens.space_lg);
    // Il foglio Oryx è corto: si adatta al contenuto misurato al fotogramma prima.
    let fit_id = egui::Id::unique(("glass_sheet_h", kind.title(data.lang)));
    let height = if kind == Sheet::Oryx { remembered_height(ctx, fit_id, 300.0).min(max_h) } else { max_h };
    let al = anim::alpha(open_t);
    let modal = egui::Modal::new(egui::Id::unique(("glass_sheet", kind.title(data.lang)))).backdrop_color(anim::scrim(tokens, open_t)).frame(egui::Frame::NONE).show(ctx, |ui| {
        let rect = Rect::from_center_size(ctx.content_rect().center() + Vec2::new(0.0, anim::lift(open_t)), Vec2::new(SHEET_W, height));
        ui.allocate_rect(rect, Sense::hover());
        glass.alpha = al;
        glass.pane(ui.painter(), rect, tokens.radius_panel, None, ppp);
        glass.alpha = 1.0;
        let inner = rect.shrink(tokens.space_lg);
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.set_opacity(al);
            ui.horizontal(|ui| {
                ui.label(RichText::new(kind.title(data.lang)).size(24.0).strong().color(tokens.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, tokens, text(Text::Close, data.lang)).clicked() {
                        events.push(SheetEvent::Close);
                    }
                });
            });
            ui.add_space(tokens.space_md);
            let room = (inner.max.y - ui.cursor().min.y).max(80.0);
            // Il log scorre da solo (righe virtuali): gli altri fogli scorrono interi.
            if kind == Sheet::Logs {
                ui.allocate_ui(Vec2::new(inner.width(), room), |ui| logs(ui, tokens, data, state, &mut events, room));
            } else {
                ui.style_mut().spacing.scroll = egui::style::ScrollStyle { foreground_color: true, bar_width: 8.0, ..egui::style::ScrollStyle::solid() };
                if tokens.theme == Theme::Dark {
                    ui.style_mut().visuals.extreme_bg_color = Color32::from_rgb(64, 62, 96);
                }
                ui.style_mut().visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, tokens.text_secondary);
                let header = inner.max.y - room - inner.min.y;
                let out = egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(room).scroll_bar_visibility(if kind == Sheet::Oryx { egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded } else { egui::scroll_area::ScrollBarVisibility::AlwaysVisible }).show(ui, |ui| {
                    ui.set_width(inner.width() - tokens.space_md);
                    match kind {
                        Sheet::Versions => versions(ui, tokens, data, state, &mut events),
                        Sheet::SmartLayers => smart_layers(ui, tokens, data, state, &mut events),
                        Sheet::Settings => settings(ui, tokens, data, state, &mut events),
                        Sheet::Oryx => oryx(ui, tokens, data, state, &mut events),
                        Sheet::Logs => {}
                    }
                });
                if kind == Sheet::Oryx {
                    remember_height(ctx, fit_id, 2.0 * tokens.space_lg + header + out.content_size.y + 4.0, false);
                }
                fade_bottom(ui, tokens, out.inner_rect, out.state.clamped_offset().y, out.content_size.y);
            }
        });
    });
    if modal.should_close() && !events.contains(&SheetEvent::Close) {
        events.push(SheetEvent::Close);
    }
    events
}

/// Sfumatura in basso quando sotto c'è altro contenuto: il bordo non taglia di netto.
fn fade_bottom(ui: &egui::Ui, tokens: &Tokens, area: Rect, offset: f32, content: f32) {
    if offset + area.height() >= content - 1.0 {
        return;
    }
    let base = tokens.solid_panel;
    let band = Rect::from_min_max(egui::pos2(area.min.x, area.max.y - 36.0), area.max);
    let clear = base.gamma_multiply(0.0);
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(band.left_top(), clear);
    mesh.colored_vertex(band.right_top(), clear);
    mesh.colored_vertex(band.right_bottom(), base.gamma_multiply(0.85));
    mesh.colored_vertex(band.left_bottom(), base.gamma_multiply(0.85));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().hline(area.x_range(), area.max.y - 0.5, Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.35)));
}

fn muted(ui: &mut egui::Ui, tokens: &Tokens, t: &str) {
    ui.label(RichText::new(t).size(15.0).color(tokens.text_secondary));
}

fn plain(ui: &mut egui::Ui, tokens: &Tokens, t: &str) {
    ui.label(RichText::new(t).size(15.0).color(tokens.text));
}

fn heading(ui: &mut egui::Ui, tokens: &Tokens, t: &str) {
    ui.add_space(tokens.space_md);
    ui.label(RichText::new(t).size(18.0).strong().color(tokens.text));
    ui.add_space(tokens.space_xs);
}

/// Riquadro leggero dentro il foglio.
fn card<R>(ui: &mut egui::Ui, tokens: &Tokens, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(tokens.text.gamma_multiply(0.07))
        .stroke(Stroke::new(1.0, tokens.text_secondary.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(tokens.radius_control as u8))
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn accent_button(ui: &mut egui::Ui, tokens: &Tokens, t: &str, enabled: bool) -> egui::Response {
    ui.add_enabled(enabled, egui::Button::new(RichText::new(t).size(15.0).color(tokens.on_accent)).fill(tokens.accent))
}

fn danger_button(ui: &mut egui::Ui, tokens: &Tokens, t: &str) -> egui::Response {
    let fg = if tokens.theme == Theme::Dark { Color32::BLACK } else { Color32::WHITE };
    ui.add(egui::Button::new(RichText::new(t).size(15.0).color(fg)).fill(tokens.danger))
}

/// Scelta a pastiglia: piena nel colore d'accento se scelta.
fn chip(ui: &mut egui::Ui, tokens: &Tokens, t: &str, selected: bool) -> egui::Response {
    if selected {
        accent_button(ui, tokens, t, true)
    } else {
        secondary_button(ui, tokens, t)
    }
}

fn check(ui: &mut egui::Ui, tokens: &Tokens, value: bool, label: &str) -> Option<bool> {
    let mut v = value;
    ui.checkbox(&mut v, RichText::new(label).size(15.0).color(tokens.text)).changed().then_some(v)
}

fn versions(ui: &mut egui::Ui, tokens: &Tokens, data: &SheetData, state: &mut SheetState, events: &mut Vec<SheetEvent>) {
    if !data.has_layout {
        plain(ui, tokens, text(Text::VersionsNoLayout, data.lang));
        return;
    }
    if data.versions.is_empty() {
        plain(ui, tokens, text(Text::VersionsEmpty, data.lang));
        return;
    }
    for v in data.versions {
        card(ui, tokens, |ui| {
            let asking = state.version_confirm.as_deref() == Some(v.id.as_str());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(&v.title).size(17.0).color(tokens.text));
                    let when = versions_text::format_when(v.flashed_at, versions_text::local_offset(v.flashed_at));
                    muted(ui, tokens, &format!("{when}  ·  {}", versions_text::layers(v.layer_count, data.lang)));
                    if asking {
                        ui.label(RichText::new(versions_text::confirm_text(data.edited, data.lang)).size(15.0).strong().color(tokens.text));
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if asking {
                        if accent_button(ui, tokens, text(Text::VersionsConfirm, data.lang), true).clicked() {
                            events.push(SheetEvent::ReopenVersion(v.id.clone()));
                        }
                        if secondary_button(ui, tokens, text(Text::VersionsCancel, data.lang)).clicked() {
                            state.version_confirm = None;
                        }
                    } else if secondary_button(ui, tokens, text(Text::VersionsReopen, data.lang)).clicked() {
                        if data.edited > 0 {
                            state.version_confirm = Some(v.id.clone());
                        } else {
                            events.push(SheetEvent::ReopenVersion(v.id.clone()));
                        }
                    }
                });
            });
        });
        ui.add_space(tokens.space_sm);
    }
}

fn level_color(level: LogLevel, tokens: &Tokens) -> Color32 {
    match level {
        LogLevel::Info => tokens.text_secondary,
        LogLevel::Warning => tokens.text,
        LogLevel::Error | LogLevel::Fatal => tokens.danger,
    }
}

fn logs(ui: &mut egui::Ui, tokens: &Tokens, data: &SheetData, state: &mut SheetState, events: &mut Vec<SheetEvent>, room: f32) {
    ui.horizontal(|ui| {
        muted(ui, tokens, &msg(&Msg::LogRows { count: data.logs.len() }, data.lang));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let label = text(if state.copied_logs { Text::Copied } else { Text::CopyLogs }, data.lang);
            if secondary_button(ui, tokens, label).clicked() {
                events.push(SheetEvent::CopyLogs);
            }
        });
    });
    ui.add_space(tokens.space_sm);
    let row = ui.text_style_height(&egui::TextStyle::Monospace) + ui.spacing().item_spacing.y;
    card(ui, tokens, |ui| {
        if data.logs.is_empty() {
            plain(ui, tokens, text(Text::NoLogs, data.lang));
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height((room - 70.0).max(60.0)).show_rows(ui, row, data.logs.len(), |ui, range| {
            for entry in &data.logs[range] {
                ui.horizontal(|ui| {
                    ui.add_sized([70.0, row], egui::Label::new(RichText::new(keyboard_forge_presentation::log_text::local_time_of_day(entry)).monospace().color(tokens.text_secondary)));
                    ui.add_sized([70.0, row], egui::Label::new(RichText::new(entry.level.as_str()).monospace().color(level_color(entry.level, tokens))));
                    ui.add(egui::Label::new(RichText::new(keyboard_forge_presentation::log_text::log_text(&entry.event, data.lang)).monospace().color(tokens.text)).truncate());
                });
            }
        });
    });
}

fn smart_layers(ui: &mut egui::Ui, tokens: &Tokens, data: &SheetData, state: &mut SheetState, events: &mut Vec<SheetEvent>) {
    let Some(smart) = data.smart else {
        plain(ui, tokens, text(Text::SmartNoLayout, data.lang));
        return;
    };
    let chosen = clamp_layer(state.new_layer, data.layer_titles.len());
    ui.horizontal(|ui| {
        muted(ui, tokens, text(Text::SmartIntro, data.lang));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(v) = check(ui, tokens, smart.enabled, text(Text::SmartOn, data.lang)) {
                events.push(SheetEvent::SmartEnabled(v));
            }
        });
    });
    ui.add_space(tokens.space_md);
    if smart.bindings.is_empty() {
        plain(ui, tokens, text(Text::NoSmart, data.lang));
    }
    for b in &smart.bindings {
        let on = smart.active == Some(b.layer) && smart.foreground_app == b.app;
        card(ui, tokens, |ui| {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 5.0, if on { tokens.accent } else { tokens.text_secondary.gamma_multiply(0.6) });
                ui.label(RichText::new(&b.app).size(15.0).strong().color(tokens.text));
                muted(ui, tokens, text(Text::SwitchesToLayer, data.lang));
                let title = data.layer_titles.get(b.layer as usize).cloned().unwrap_or_else(|| format!("Layer {}", b.layer));
                plain(ui, tokens, &title);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, tokens, text(Text::Remove, data.lang)).clicked() {
                        events.push(SheetEvent::RemoveBinding(b.id));
                    }
                });
            });
        });
        ui.add_space(tokens.space_xs);
    }
    heading(ui, tokens, text(Text::SmartAddHeading, data.lang));
    card(ui, tokens, |ui| {
        plain(ui, tokens, text(Text::SmartWhenForeground, data.lang));
        ui.add(egui::TextEdit::singleline(&mut state.new_app).hint_text(text(Text::AppNameHint, data.lang)).desired_width(f32::INFINITY));
        if state.running_apps.is_empty() {
            muted(ui, tokens, text(Text::NoAppsFound, data.lang));
        } else {
            muted(ui, tokens, text(Text::RunningApps, data.lang));
            ui.horizontal_wrapped(|ui| {
                for app in state.running_apps.clone().iter().take(24) {
                    if chip(ui, tokens, app, false).clicked() {
                        state.new_app = app.clone();
                    }
                }
            });
        }
        plain(ui, tokens, text(Text::TurnOnLayer, data.lang));
        ui.horizontal_wrapped(|ui| {
            for (i, title) in data.layer_titles.iter().enumerate() {
                if chip(ui, tokens, title, i as u8 == chosen).clicked() {
                    state.new_layer = i as u8;
                }
            }
        });
        ui.add_space(tokens.space_xs);
        ui.horizontal(|ui| {
            if accent_button(ui, tokens, text(Text::Add, data.lang), !state.new_app.trim().is_empty()).clicked() {
                events.push(SheetEvent::AddBinding { app: state.new_app.clone(), layer: chosen });
                state.new_app.clear();
            }
            if secondary_button(ui, tokens, text(Text::RefreshList, data.lang)).clicked() {
                events.push(SheetEvent::RefreshApps);
            }
        });
    });
    ui.add_space(tokens.space_sm);
    muted(ui, tokens, &foreground_text(&smart.foreground_app, smart.window_source, data.lang));
}

/// Costruisce il cambio di una casella.
type Maker = fn(bool) -> SettingChange;

fn settings(ui: &mut egui::Ui, tokens: &Tokens, data: &SheetData, state: &mut SheetState, events: &mut Vec<SheetEvent>) {
    let s = data.settings;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Keyboard Forge").size(20.0).color(tokens.text));
        muted(ui, tokens, &format!("v{}", data.version));
    });
    muted(ui, tokens, text(Text::AppTagline, data.lang));

    heading(ui, tokens, text(Text::HeadingLook, data.lang));
    ui.horizontal(|ui| {
        for (label, pref) in [(text(Text::ThemeSystem, data.lang), ThemePreference::System), (text(Text::ThemeLight, data.lang), ThemePreference::Light), (text(Text::ThemeDark, data.lang), ThemePreference::Dark)] {
            if chip(ui, tokens, label, s.theme == pref).clicked() {
                events.push(SheetEvent::Setting(SettingChange::Theme(pref)));
            }
        }
    });

    muted(ui, tokens, text(Text::LanguageLabel, data.lang));
    ui.horizontal(|ui| {
        for (label, pref) in [(text(Text::LangSystem, data.lang), LanguagePreference::System), (text(Text::LangItalian, data.lang), LanguagePreference::It), (text(Text::LangEnglish, data.lang), LanguagePreference::En)] {
            if chip(ui, tokens, label, s.language == pref).clicked() {
                events.push(SheetEvent::Setting(SettingChange::Language(pref)));
            }
        }
    });

    heading(ui, tokens, text(Text::HeadingMotion, data.lang));
    if let Some(v) = check(ui, tokens, s.reduce_motion, text(Text::CmdReduceMotion, data.lang)) {
        events.push(SheetEvent::Setting(SettingChange::ReduceMotion(v)));
    }
    if let Some(v) = check(ui, tokens, s.solid_glass, text(Text::GlassOffLabel, data.lang)) {
        events.push(SheetEvent::Setting(SettingChange::SolidGlass(v)));
    }

    heading(ui, tokens, text(Text::HeadingGeneral, data.lang));
    if let Some(v) = check(ui, tokens, data.autostart, text(Text::AutostartLogin, data.lang)) {
        events.push(SheetEvent::Autostart(v));
    }
    let rows: [(bool, &str, Maker); 4] = [
        (s.startup_minimized, text(Text::StartMinimized, data.lang), SettingChange::StartMinimized),
        (s.startup_autoconnect, text(Text::AutoConnectFirst, data.lang), SettingChange::AutoConnect),
        (s.update_check, text(Text::UpdateCheckAuto, data.lang), SettingChange::UpdateCheck),
        (s.pinned, text(Text::KeepOnTop, data.lang), SettingChange::Pinned),
    ];
    for (value, label, make) in rows {
        if let Some(v) = check(ui, tokens, value, label) {
            events.push(SheetEvent::Setting(make(v)));
        }
    }

    let section = ui.scope(|ui| heading(ui, tokens, text(Text::GroupOverlay, data.lang))).response;
    if std::mem::take(&mut state.scroll_to_overlay) {
        section.scroll_to_me(Some(Align::TOP));
    }
    if let Some(v) = check(ui, tokens, s.overlay_enabled, text(Text::GroupOverlay, data.lang)) {
        events.push(SheetEvent::Overlay(v));
    }
    muted(ui, tokens, text(Text::OverlayHint, data.lang));
    overlay_look(ui, tokens, data.lang, s.overlay_look, s.overlay_enabled, events);

    heading(ui, tokens, text(Text::HeadingApi, data.lang));
    ui.horizontal(|ui| {
        if let Some(v) = check(ui, tokens, s.api_enabled, text(Text::ApiForOthers, data.lang)) {
            events.push(SheetEvent::Setting(SettingChange::ApiEnabled(v)));
        }
        let status = if data.api_running { msg(&Msg::ApiListening { port: s.api_port }, data.lang) } else { text(Text::ApiNotActive, data.lang).to_owned() };
        muted(ui, tokens, &status);
    });
    ui.horizontal(|ui| {
        let label = ui.label(RichText::new(text(Text::ListenPort, data.lang)).size(15.0).color(tokens.text)).id;
        let port = state.port_text.get_or_insert_with(|| s.api_port.to_string());
        ui.add(egui::TextEdit::singleline(port).desired_width(90.0)).labelled_by(label);
        if secondary_button(ui, tokens, text(Text::Save, data.lang)).clicked() {
            events.push(SheetEvent::SavePort(port.clone()));
            state.port_text = None;
        }
    });
    muted(ui, tokens, text(Text::ApiNotYet, data.lang));

    heading(ui, tokens, text(Text::HeadingUpdates, data.lang));
    ui.horizontal(|ui| {
        if secondary_button(ui, tokens, text(Text::CheckUpdates, data.lang)).clicked() {
            events.push(SheetEvent::CheckUpdates);
        }
        if let Some(m) = &state.update_message {
            plain(ui, tokens, m);
        }
    });

    heading(ui, tokens, text(Text::HeadingData, data.lang));
    if state.confirm_reset {
        card(ui, tokens, |ui| {
            plain(ui, tokens, text(Text::ResetAsk, data.lang));
            ui.add_space(tokens.space_xs);
            ui.horizontal(|ui| {
                if danger_button(ui, tokens, text(Text::ResetYes, data.lang)).clicked() {
                    events.push(SheetEvent::ResetData);
                    state.confirm_reset = false;
                    state.port_text = None;
                }
                if secondary_button(ui, tokens, text(Text::VersionsCancel, data.lang)).clicked() {
                    state.confirm_reset = false;
                }
            });
        });
    } else if secondary_button(ui, tokens, text(Text::ResetButton, data.lang)).clicked() {
        state.confirm_reset = true;
    }
}

/// Posizione (griglia 3×3), larghezza e opacità della sovrimpressione.
fn overlay_look(ui: &mut egui::Ui, tokens: &Tokens, lang: Lang, look: OverlayAppearance, enabled: bool, events: &mut Vec<SheetEvent>) {
    use keyboard_forge_domain::settings::{OVERLAY_OPACITY_RANGE, OVERLAY_WIDTH_RANGE};
    ui.add_space(tokens.space_xs);
    plain(ui, tokens, text(Text::FieldPosition, lang));
    ui.add_enabled_ui(enabled, |ui| {
        egui::Grid::new("overlay_position").spacing(Vec2::splat(tokens.space_xs)).show(ui, |ui| {
            for (i, position) in OverlayPosition::ALL.into_iter().enumerate() {
                let selected = position == look.position;
                let mark = if selected { "●" } else { "○" };
                let response = chip(ui, tokens, mark, selected).on_hover_text(overlay_position_text(position, lang));
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, overlay_position_text(position, lang)));
                if response.clicked() && !selected {
                    events.push(SheetEvent::OverlayLook(OverlayAppearance { position, ..look }));
                }
                if i % 3 == 2 {
                    ui.end_row();
                }
            }
        });
    });
    plain(ui, tokens, overlay_position_text(look.position, lang));
    ui.add_space(tokens.space_xs);
    let (mut width, mut opacity) = (look.width_percent, look.opacity_percent);
    ui.add_enabled_ui(enabled, |ui| {
        // Binario ben visibile in entrambi i temi, anche attenuato; vale per i due cursori.
        let visuals = ui.visuals_mut();
        visuals.widgets.inactive.bg_fill = tokens.text_secondary.gamma_multiply(0.55);
        visuals.widgets.hovered.bg_fill = tokens.text_secondary.gamma_multiply(0.7);
        visuals.widgets.active.bg_fill = tokens.text_secondary.gamma_multiply(0.7);
        visuals.selection.bg_fill = tokens.accent;
        ui.spacing_mut().slider_rail_height = 6.0;
        const LABEL_W: f32 = 100.0;
        const VALUE_W: f32 = 80.0;
        let track = (ui.available_width() - LABEL_W - VALUE_W - 2.0 * ui.spacing().item_spacing.x).max(80.0);
        ui.spacing_mut().slider_width = track;
        for (label, value, range) in [(text(Text::FieldWidth, lang), &mut width, OVERLAY_WIDTH_RANGE), (text(Text::FieldOpacity, lang), &mut opacity, OVERLAY_OPACITY_RANGE)] {
            ui.horizontal(|ui| {
                let id = ui.allocate_ui_with_layout(Vec2::new(LABEL_W, ui.spacing().interact_size.y), Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(LABEL_W);
                    ui.label(RichText::new(label).size(15.0).color(tokens.text)).id
                }).inner;
                ui.add(egui::Slider::new(value, range.0..=range.1).suffix(" %")).labelled_by(id);
            });
        }
    });
    if (width, opacity) != (look.width_percent, look.opacity_percent) {
        events.push(SheetEvent::OverlayLook(OverlayAppearance { width_percent: width, opacity_percent: opacity, ..look }));
    }
}

fn oryx(ui: &mut egui::Ui, tokens: &Tokens, data: &SheetData, state: &mut SheetState, events: &mut Vec<SheetEvent>) {
    match data.signed_in_as {
        Some(name) => {
            plain(ui, tokens, &msg(&Msg::OryxSignedIn { name }, data.lang));
            ui.add_space(tokens.space_sm);
            ui.horizontal(|ui| {
                if secondary_button(ui, tokens, text(Text::SignOut, data.lang)).clicked() {
                    events.push(SheetEvent::SignOut);
                }
                if secondary_button(ui, tokens, text(Text::OpenOryx, data.lang)).clicked() {
                    events.push(SheetEvent::OpenUrl(ORYX_URL.to_owned()));
                }
            });
        }
        None => {
            plain(ui, tokens, text(Text::OryxNotSignedIn, data.lang));
            muted(ui, tokens, text(Text::OryxCopyCode, data.lang));
            ui.add_space(tokens.space_sm);
            if secondary_button(ui, tokens, text(Text::OpenCodePage, data.lang)).clicked() {
                events.push(SheetEvent::OpenUrl(AUTH_PHRASE_URL.to_owned()));
            }
            ui.add_space(tokens.space_sm);
            let label = ui.label(RichText::new(text(Text::AccessCode, data.lang)).size(15.0).color(tokens.text)).id;
            let field = ui.add_enabled(!state.busy, egui::TextEdit::singleline(&mut state.code).desired_width(f32::INFINITY)).labelled_by(label);
            let submitted = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if let Some(error) = &state.error {
                ui.label(RichText::new(error).size(15.0).color(tokens.danger));
            }
            ui.add_space(tokens.space_sm);
            if state.busy {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(22.0).color(tokens.accent));
                    muted(ui, tokens, text(Text::SigningIn, data.lang));
                });
            } else if (accent_button(ui, tokens, text(Text::NoticeSignIn, data.lang), true).clicked() || submitted) && !state.code.trim().is_empty() {
                events.push(SheetEvent::SignIn(state.code.clone()));
            }
        }
    }
}
