//! Use cases: load the connected keyboard's layout from Oryx, sign in for
//! private layouts.

use std::thread;

use keyboard_forge_domain::{Layout, LogLevel};

use crate::log::{LocalSource, LogEvent};
use crate::app::{Inbox, Forge, UiEvent};
use crate::ports::{Account, LayoutError, LayoutRequest};
use crate::state::LayoutStatus;

impl Forge {
    /// Fetch the layout the keyboard runs, in the background.
    pub fn request_layout(&mut self) {
        let Some(c) = self.connected.as_ref() else { return };
        let Some(fw) = c.firmware.clone() else { return };
        // The local reference wins over Oryx: what was flashed from Forge,
        // else the copy of Oryx's layout saved earlier.
        let mut flashed = self.ports.drafts.load_flashed(&fw.revision_id);
        if flashed.is_some() {
            // A mark saved with the copy must match the keyboard's: if not,
            // the keyboard was flashed again from outside Forge.
            if let Some(saved) = self.ports.drafts.load_flashed_mark(&fw.revision_id) {
                if fw.forge_mark.as_deref() != Some(saved.as_str()) {
                    flashed = None;
                    if let Err(e) = self.ports.drafts.clear_flashed(&fw.revision_id) {
                        self.log(LogLevel::Error, LogEvent::DropFlashedCopyFailed { error: e.to_string() });
                    }
                    self.log(
                        LogLevel::Info,
                        LogEvent::FlashedFromOutside,
                    );
                }
            }
        }
        let (local, what) = match flashed {
            Some(l) => (Some(l), LocalSource::FlashedFromForge),
            None => (self.ports.drafts.load_base(&fw.revision_id), LocalSource::SavedFromOryx),
        };
        if let Some(layout) = local {
            self.log(LogLevel::Info, LogEvent::LayoutLoadedLocal { source: what });
            self.show_layout(fw.revision_id, layout);
            return;
        }
        let Some(c) = self.connected.as_mut() else { return };
        c.layout_status = LayoutStatus::Loading;
        let request = LayoutRequest {
            layout_id: fw.layout_id.clone(),
            revision_id: fw.revision_id.clone(),
            geometry: c.device.model.id().to_string(),
            auth_token: self.account.as_ref().map(|a| a.token.clone()),
        };
        let source = self.ports.layouts.clone();
        let tx = self.inbox_tx.clone();
        thread::spawn(move || {
            let result = source.fetch(&request);
            let _ = tx.send(Inbox::LayoutFetched { revision_id: request.revision_id, result });
        });
    }

    pub(crate) fn apply_layout(&mut self, revision_id: String, result: Result<Layout, LayoutError>) {
        let Some(c) = self.connected.as_mut() else { return };
        if c.firmware.as_ref().map(|f| f.revision_id.as_str()) != Some(revision_id.as_str()) {
            return; // an answer for a keyboard we no longer show
        }
        match result {
            Ok(layout) => {
                if let Err(e) = self.ports.drafts.save_base(&layout) {
                    self.log(LogLevel::Error, LogEvent::KeepLocalCopyFailed { error: e.to_string() });
                }
                self.show_layout(revision_id, layout);
            }
            Err(LayoutError::Private) => {
                c.layout_status = LayoutStatus::NeedsSignIn;
                self.log(LogLevel::Info, LogEvent::LayoutPrivate);
                self.ui_events.push(UiEvent::NeedsSignIn);
            }
            Err(e) => {
                let text = e.to_string();
                c.layout_status = LayoutStatus::Failed(text.clone());
                self.log(LogLevel::Error, LogEvent::LayoutLoadFailed { error: text });
            }
        }
    }

    /// Show `layout` for the connected keyboard. `request_layout` already
    /// chose the flashed copy over Oryx's layout, so it isn't looked up again.
    fn show_layout(&mut self, revision_id: String, layout: Layout) {
        let Some(c) = self.connected.as_mut() else { return };
        c.layout_status = LayoutStatus::Loaded;
        let keys = c.device.model.key_count().unwrap_or(0);
        let layers = layout.layer_count();
        self.log(LogLevel::Info, LogEvent::LayoutLoaded { title: layout.title.to_string(), layers });
        self.layout = Some(layout);
        self.load_heatmap(&revision_id, layers, keys);
    }

    /// Exchange the code phrase from Oryx for a token (in the background).
    pub fn sign_in(&mut self, phrase: String) {
        let auth = self.ports.auth.clone();
        let tx = self.inbox_tx.clone();
        thread::spawn(move || {
            let result = auth.sign_in(phrase.trim()).map_err(|e| e.to_string());
            let _ = tx.send(Inbox::SignedIn(result));
        });
    }

    pub(crate) fn on_signed_in(&mut self, result: Result<Account, String>) {
        match result {
            Ok(account) => {
                if let Err(e) = self.ports.accounts.save(&account) {
                    self.log(LogLevel::Error, LogEvent::SaveSignInFailed { error: e.to_string() });
                }
                let name = account.username.clone();
                self.log(LogLevel::Info, LogEvent::SignedIn { name: name.clone() });
                self.account = Some(account);
                self.ui_events.push(UiEvent::SignedIn(name));
                self.request_layout();
            }
            Err(e) => {
                self.log(LogLevel::Warning, LogEvent::AuthFailed { error: e.clone() });
                self.ui_events.push(UiEvent::SignInFailed(e));
            }
        }
    }

    pub fn sign_out(&mut self) {
        self.account = None;
        if let Err(e) = self.ports.accounts.clear() {
            self.log(LogLevel::Error, LogEvent::ForgetSignInFailed { error: e.to_string() });
        }
    }
}
