//! Use cases: edit the layout in Forge.
//!
//! Edits go to a draft (a copy of the layout the keyboard runs), saved
//! after every change and kept per revision. Oryx can't receive changes from
//! here (layouts are only read from Oryx), so a draft becomes
//! firmware by exporting it as a QMK keymap, building it with QMK and
//! flashing the result.

use std::path::PathBuf;
use std::thread;

use keyboard_forge_domain::editing::{self, KeyEdit};
use keyboard_forge_domain::layers::{self, LayerError};
use keyboard_forge_domain::{Combo, FirmwareConfig, LogLevel};

use crate::log::LogEvent;
use crate::app::{Inbox, Forge, UiEvent};
use crate::state::{BuildFailure, BuildStatus};

impl Forge {
    /// The draft being edited, starting it from the loaded layout if needed.
    pub fn start_editing(&mut self) -> bool {
        if self.draft.is_some() {
            return true;
        }
        let Some(layout) = self.layout.clone() else {
            self.log(LogLevel::Warning, LogEvent::EditNeedsLayout);
            return false;
        };
        let saved = self.ports.drafts.load(&layout.revision.hash_id);
        self.draft = Some(saved.unwrap_or(layout));
        true
    }

    /// Change one key of the draft (saved right away).
    pub fn edit_key(&mut self, layer: usize, index: usize, edit: KeyEdit) {
        if !self.start_editing() {
            return;
        }
        let Some(draft) = self.draft.as_mut() else { return };
        let Some(key) = draft.revision.layers.get_mut(layer).and_then(|l| l.keys.get_mut(index)) else {
            return;
        };
        editing::apply(key, &edit);
        // A per-key tapping term only counts with the layout's option on.
        if matches!(edit, KeyEdit::SetTappingTerm(Some(_))) {
            draft.revision.config.per_key_tapping_term = true;
        }
        self.save_draft();
    }

    /// Put one key back as it is on the keyboard.
    pub fn revert_key(&mut self, layer: usize, index: usize) {
        let original = self
            .layout
            .as_ref()
            .and_then(|l| l.layer(layer))
            .and_then(|l| l.keys.get(index))
            .cloned();
        if let (Some(orig), Some(draft)) = (original, self.draft.as_mut()) {
            if let Some(key) = draft.revision.layers.get_mut(layer).and_then(|l| l.keys.get_mut(index)) {
                *key = orig;
            }
            self.save_draft();
        }
    }

    /// Throw the draft away.
    pub fn revert_all_edits(&mut self) {
        if let Some(layout) = self.layout.clone() {
            if let Err(e) = self.ports.drafts.clear(&layout.revision.hash_id) {
                self.log(LogLevel::Error, LogEvent::RemoveDraftFailed { error: e.to_string() });
            }
            self.draft = Some(layout);
            self.log(LogLevel::Info, LogEvent::EditsReverted);
        }
    }

    /// (layer, key) pairs that differ from the keyboard's layout.
    pub fn edited_keys(&self) -> Vec<(usize, usize)> {
        match (&self.layout, &self.draft) {
            (Some(o), Some(d)) => editing::changed_keys(o, d),
            _ => Vec::new(),
        }
    }

    /// Unflashed changes by kind (keys, combos, layers, firmware settings).
    pub fn change_counts(&self) -> editing::ChangeCounts {
        match (&self.layout, &self.draft) {
            (Some(o), Some(d)) => editing::change_counts(o, d),
            _ => editing::ChangeCounts::default(),
        }
    }

    /// Unflashed changes: the sum of `change_counts`.
    pub fn edited_count(&self) -> usize {
        self.change_counts().total()
    }

    /// Set a layer's colour (`None` removes it). Invalid colours and missing
    /// layers are ignored. Saved right away.
    pub fn set_layer_color(&mut self, layer: usize, color: Option<String>) {
        let color = match color {
            None => None,
            Some(text) => match editing::normalize_color(&text) {
                Some(c) => Some(c),
                None => return,
            },
        };
        if !self.start_editing() {
            return;
        }
        let Some(draft) = self.draft.as_mut() else { return };
        let Some(l) = draft.revision.layers.get_mut(layer) else { return };
        l.color = color;
        self.save_draft();
    }

    /// Replace the draft's firmware settings (limits applied; saved right away).
    pub fn set_firmware_config(&mut self, config: FirmwareConfig) {
        if !self.start_editing() {
            return;
        }
        let Some(draft) = self.draft.as_mut() else { return };
        draft.revision.config = config.clamped();
        self.save_draft();
    }

    /// Add a combo to the draft (saved right away).
    pub fn add_combo(&mut self, combo: Combo) {
        self.edit_combos(|combos| combos.push(combo));
    }

    /// Replace the combo at `index` (ignored if there is none).
    pub fn replace_combo(&mut self, index: usize, combo: Combo) {
        self.edit_combos(|combos| {
            if let Some(slot) = combos.get_mut(index) {
                *slot = combo;
            }
        });
    }

    /// Remove the combo at `index` (ignored if there is none).
    pub fn remove_combo(&mut self, index: usize) {
        self.edit_combos(|combos| {
            if index < combos.len() {
                combos.remove(index);
            }
        });
    }

    /// Add a layer at the end (transparent keys, no colour). Saved right away.
    pub fn add_layer(&mut self, title: &str) -> Result<(), LayerError> {
        self.edit_layers(|l| layers::add_layer(l, title))
    }

    /// Rename a layer (an empty title means the default one). Saved right away.
    pub fn rename_layer(&mut self, layer: usize, title: &str) -> Result<(), LayerError> {
        self.edit_layers(|l| layers::rename_layer(l, layer, title))
    }

    /// Move layer `from` to index `to`, renumbering every reference. Saved right away.
    pub fn move_layer(&mut self, from: usize, to: usize) -> Result<(), LayerError> {
        self.edit_layers(|l| layers::move_layer(l, from, to))
    }

    /// Remove a layer; refused (with the list of uses) while something points at it.
    pub fn remove_layer(&mut self, layer: usize) -> Result<(), LayerError> {
        self.edit_layers(|l| layers::remove_layer(l, layer))
    }

    fn edit_layers(
        &mut self,
        change: impl FnOnce(&mut keyboard_forge_domain::Layout) -> Result<(), LayerError>,
    ) -> Result<(), LayerError> {
        if !self.start_editing() {
            return Err(LayerError::Missing);
        }
        let draft = self.draft.as_mut().ok_or(LayerError::Missing)?;
        change(draft)?;
        self.save_draft();
        Ok(())
    }

    fn edit_combos(&mut self, change: impl FnOnce(&mut Vec<Combo>)) {
        if !self.start_editing() {
            return;
        }
        let Some(draft) = self.draft.as_mut() else { return };
        change(&mut draft.revision.combos);
        self.save_draft();
    }

    pub(crate) fn save_draft(&mut self) {
        if let Some(d) = &self.draft {
            if let Err(e) = self.ports.drafts.save(d) {
                self.log(LogLevel::Error, LogEvent::SaveDraftFailed { error: e.to_string() });
            }
        }
    }

    /// Write the draft's five QMK source files into `dir`.
    pub fn export_qmk_sources(&mut self, dir: PathBuf) -> Result<(), String> {
        let model = self.connected.as_ref().map(|c| c.device.model).ok_or("No keyboard connected")?;
        if editing::qmk_order(model).is_none() {
            return Err(format!("Exporting to QMK isn't available for the {} yet", model.display_name()));
        }
        let draft = self.draft.as_ref().ok_or("Nothing to export")?;
        let sources = keyboard_forge_domain::generate(draft).map_err(|e| e.to_string())?;
        let files = [
            ("keymap.c", &sources.keymap_c),
            ("config.h", &sources.config_h),
            ("rules.mk", &sources.rules_mk),
            ("keymap.json", &sources.keymap_json),
            ("i18n.h", &sources.i18n_h),
        ];
        for (name, text) in files {
            self.ports.files.write_text(&dir.join(name), text).map_err(|e| e.to_string())?;
        }
        self.log(LogLevel::Info, LogEvent::SourcesExported { dir: dir.display().to_string() });
        Ok(())
    }

    /// Build the draft with QMK, then flash it (in the background).
    pub fn build_and_flash(&mut self) {
        if matches!(self.build, BuildStatus::Building(_)) {
            return;
        }
        let Some(model) = self.connected.as_ref().map(|c| c.device.model) else {
            self.build = BuildStatus::Failed(BuildFailure::Text("No keyboard connected".into()));
            return;
        };
        let Some(draft) = self.draft.as_ref() else { return };
        let sources = match keyboard_forge_domain::generate(draft) {
            Ok(s) => s,
            Err(e) => {
                self.build = BuildStatus::Failed(BuildFailure::Generator(e));
                return;
            }
        };
        self.built_draft = Some(draft.clone());
        let keyboard = editing::qmk_keyboard(model).unwrap_or("unknown").to_string();
        let builder = self.ports.builder.clone();
        let tx = self.inbox_tx.clone();
        self.build = BuildStatus::Building("Building the firmware with QMK (this can take a minute) ...".into());
        self.log(LogLevel::Info, LogEvent::BuildStarted { keyboard: keyboard.clone() });
        thread::spawn(move || {
            let log_tx = tx.clone();
            let mut log = move |line: String| {
                let _ = log_tx.send(Inbox::BuildLog(line));
            };
            let result = builder.build(&keyboard, &sources, &mut log).map_err(|e| e.to_string());
            let _ = tx.send(Inbox::FirmwareBuilt(result));
        });
    }

    /// Is a firmware builder (QMK) usable here? `Err` says why not.
    pub fn firmware_builder_status(&self) -> Result<String, String> {
        self.ports.builder.check()
    }

    pub(crate) fn on_build_log(&mut self, line: String) {
        if let BuildStatus::Building(_) = self.build {
            self.build = BuildStatus::Building(line);
        }
    }

    pub(crate) fn on_firmware_built(&mut self, result: Result<PathBuf, String>) {
        match result {
            Ok(file) => {
                self.build = BuildStatus::Idle;
                self.log(LogLevel::Info, LogEvent::FirmwareBuilt { file: file.display().to_string() });
                let device = self.connected.as_ref().map(|c| c.device.clone());
                let built_from = self.built_draft.take();
                self.start_flash_with(device, file);
                if let Some(f) = self.flash.as_mut() {
                    f.built_from = built_from;
                }
                self.ui_events.push(UiEvent::FlashStarted);
            }
            Err(e) => {
                self.log(LogLevel::Error, LogEvent::BuildFailed { error: e.clone() });
                self.build = BuildStatus::Failed(BuildFailure::Text(e));
            }
        }
    }

    /// Can the draft be exported for this keyboard?
    pub fn can_export_qmk(&self) -> bool {
        self.connected
            .as_ref()
            .is_some_and(|c| editing::qmk_order(c.device.model).is_some())
    }
}
