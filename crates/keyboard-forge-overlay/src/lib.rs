//! Overlay with the keyboard of the active layer, drawn where the settings say (bottom centre by default).
//!
//! Runs in its own thread with its own connection to the display server; the core feeds it
//! through a `LayerPublisher`. Nothing here may take the application down: every failure is
//! logged once and the thread ends. Wayland only (layer-shell); X11 comes later.

pub mod behavior;
pub mod render;
mod wayland;

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::mpsc::{channel, Sender};

use keyboard_forge_application::ports::{ActiveLayer, LayerPublisher, LiveView};

use keyboard_forge_domain::OverlayAppearance;

pub use behavior::{OverlayConfig, Visibility};

/// What the core tells the overlay thread.
pub(crate) enum Message {
    Layer(Option<ActiveLayer>),
    View(Option<LiveView>),
    Enabled(bool),
    Look(OverlayAppearance),
}

/// Sends the layer and the live view to the overlay thread.
pub struct OverlayPublisher {
    tx: Sender<Message>,
    /// Write end of the pipe that wakes the overlay thread out of its `poll`.
    wake: OwnedFd,
}

impl OverlayPublisher {
    fn send(&self, m: Message) {
        // The thread may have ended (no Wayland, no layer-shell): nothing to do.
        if self.tx.send(m).is_ok() {
            // SAFETY: one byte from a live buffer to an owned, non-blocking fd; a full pipe
            // (EAGAIN) already means a wake-up is pending.
            let _ = unsafe { libc::write(self.wake.as_raw_fd(), [1u8].as_ptr().cast(), 1) };
        }
    }
}

impl LayerPublisher for OverlayPublisher {
    fn publish(&mut self, layer: Option<&ActiveLayer>) {
        self.send(Message::Layer(layer.cloned()));
    }

    fn publish_view(&mut self, view: Option<&LiveView>) {
        self.send(Message::View(view.cloned()));
    }

    fn publish_overlay_enabled(&mut self, enabled: bool) {
        self.send(Message::Enabled(enabled));
    }

    fn publish_overlay_appearance(&mut self, look: OverlayAppearance) {
        self.send(Message::Look(look));
    }
}

/// Starts the overlay thread. Without `WAYLAND_DISPLAY` nothing starts and `None` is returned.
pub fn spawn(config: OverlayConfig) -> Option<OverlayPublisher> {
    if std::env::var_os("WAYLAND_DISPLAY").is_none_or(|v| v.is_empty()) {
        eprintln!("Sovrimpressione: WAYLAND_DISPLAY non impostata, disattivata");
        return None;
    }
    let mut fds = [0; 2];
    // SAFETY: `fds` has room for the two descriptors `pipe2` writes.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) } != 0 {
        eprintln!("Sovrimpressione: pipe non creata");
        return None;
    }
    // SAFETY: both descriptors are fresh and owned by nobody else.
    let (wake_rx, wake) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
    let (tx, rx) = channel();
    let spawned = std::thread::Builder::new().name("overlay".into()).spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| wayland::run(config, rx, wake_rx)));
        match result {
            Ok(Ok(())) => {}
            Ok(Err(e)) => eprintln!("Sovrimpressione disattivata: {e}"),
            Err(_) => eprintln!("Sovrimpressione disattivata: errore interno"),
        }
    });
    match spawned {
        Ok(_) => Some(OverlayPublisher { tx, wake }),
        Err(e) => {
            eprintln!("Sovrimpressione: thread non avviato ({e})");
            None
        }
    }
}
