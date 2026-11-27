//! wlr-layer-shell backend: one `wl_shm` buffer, surface created on show and destroyed on hide.

use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use keyboard_forge_presentation::overlay_picture::{self, KeyboardPicture};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, Region};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm, registry_handlers};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{wl_output, wl_shm, wl_surface};
use wayland_client::{delegate_noop, Connection, Dispatch, QueueHandle};
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::{self, WpFractionalScaleV1};
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;

use crate::behavior::{edges, OverlayConfig, Visibility};
use crate::render::{dimensions, render_into, SCALE_DEN};
use crate::Message;

/// Poll timeout when nothing is due: only a safety net, messages wake the loop through the pipe.
const IDLE: Duration = Duration::from_millis(1000);

struct State {
    registry: RegistryState,
    output: OutputState,
    shm: Shm,
    compositor: CompositorState,
    layer_shell: LayerShell,
    pool: SlotPool,
    config: OverlayConfig,
    visibility: Visibility,
    /// Present while the overlay is on screen.
    layer: Option<LayerSurface>,
    configured: bool,
    /// Picture of the latest view, rebuilt only when a `View` arrives.
    picture: Option<KeyboardPicture>,
    /// The surface shows something older than `picture` or than the output size / scale.
    dirty: bool,
    /// Logical width and scale (in 120ths) the surface was last sized with.
    sized: (u32, u32),
    viewporter: Option<WpViewporter>,
    fractional_manager: Option<WpFractionalScaleManagerV1>,
    /// Per-surface objects, destroyed with the layer surface.
    viewport: Option<WpViewport>,
    fractional: Option<WpFractionalScaleV1>,
    /// Last `preferred_scale` (120ths); kept across surfaces so a new one starts crisp.
    preferred120: Option<u32>,
    /// Integer scale the compositor reports for the surface (fallback without fractional-scale).
    surface_scale: i32,
    /// The output the surface is on (latest `wl_surface.enter`), used for the width.
    entered: Option<wl_output::WlOutput>,
    closed: bool,
}

pub fn run(config: OverlayConfig, rx: Receiver<Message>, wake: OwnedFd) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("connessione a Wayland: {e}"))?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn).map_err(|e| format!("registro Wayland: {e}"))?;
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).map_err(|e| format!("wl_compositor: {e}"))?;
    let layer_shell = LayerShell::bind(&globals, &qh).map_err(|_| "il compositor non offre zwlr_layer_shell_v1".to_string())?;
    let shm = Shm::bind(&globals, &qh).map_err(|e| format!("wl_shm: {e}"))?;
    let viewporter = globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ()).ok();
    let fractional_manager = globals.bind::<WpFractionalScaleManagerV1, _, _>(&qh, 1..=1, ()).ok();
    let pool = SlotPool::new(512 * 1024, &shm).map_err(|e| format!("buffer condiviso: {e}"))?;
    let mut state = State {
        registry: RegistryState::new(&globals),
        output: OutputState::new(&globals, &qh),
        shm,
        compositor,
        layer_shell,
        pool,
        config,
        visibility: Visibility::new(),
        layer: None,
        configured: false,
        picture: None,
        dirty: false,
        sized: (0, 0),
        viewporter,
        fractional_manager,
        viewport: None,
        fractional: None,
        preferred120: None,
        surface_scale: 1,
        entered: None,
        closed: false,
    };
    queue.roundtrip(&mut state).map_err(|e| format!("Wayland: {e}"))?;
    loop {
        let mut drain = [0u8; 64];
        // SAFETY: reads at most 64 bytes into a live buffer from an owned non-blocking fd.
        while unsafe { libc::read(wake.as_raw_fd(), drain.as_mut_ptr().cast(), drain.len()) } > 0 {}
        loop {
            match rx.try_recv() {
                Ok(Message::Layer(l)) => state.visibility.update(l),
                Ok(Message::Enabled(on)) => state.visibility.set_enabled(on),
                Ok(Message::Look(look)) => state.set_look(OverlayConfig::from(look)),
                Ok(Message::View(v)) => {
                    state.picture = v.as_ref().and_then(overlay_picture::build);
                    state.dirty = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
        state.sync(&qh, state.visibility.visible());
        queue.dispatch_pending(&mut state).map_err(|e| format!("Wayland: {e}"))?;
        queue.flush().map_err(|e| format!("Wayland: {e}"))?;
        if state.closed {
            return Err("superficie chiusa dal compositor".into());
        }
        if let Some(guard) = queue.prepare_read() {
            let mut pfds = [
                libc::pollfd { fd: guard.connection_fd().as_raw_fd(), events: libc::POLLIN, revents: 0 },
                libc::pollfd { fd: wake.as_raw_fd(), events: libc::POLLIN, revents: 0 },
            ];
            // SAFETY: two valid pollfds, count 2.
            unsafe { libc::poll(pfds.as_mut_ptr(), 2, IDLE.as_millis() as i32) };
            if pfds[0].revents & libc::POLLIN != 0 {
                guard.read().map_err(|e| format!("Wayland: {e}"))?;
            }
        }
        queue.dispatch_pending(&mut state).map_err(|e| format!("Wayland: {e}"))?;
    }
}

impl State {
    /// Logical width of the overlay and the scale to draw at, in 120ths. The width follows the
    /// output the surface is on (the first one before it has entered any).
    fn target(&self) -> (u32, u32) {
        let info = |o: &wl_output::WlOutput| self.output.info(o);
        let entered = self.entered.as_ref().and_then(info);
        let infos: Vec<_> = self.output.outputs().filter_map(|o| self.output.info(&o)).collect();
        let reference = entered.as_ref().or(infos.first());
        let out_w = reference
            .and_then(|i| i.logical_size.map(|s| s.0).or_else(|| i.modes.iter().find(|m| m.current).map(|m| m.dimensions.0 / i.scale_factor.max(1))))
            .filter(|w| *w > 0)
            .unwrap_or(1920);
        let scale120 = match (self.fractional.is_some() && self.viewport.is_some(), self.preferred120) {
            (true, Some(p)) => p,
            _ => {
                let int = if self.layer.is_some() && self.entered.is_some() {
                    self.surface_scale
                } else {
                    reference.map_or(1, |i| i.scale_factor)
                };
                int.max(1) as u32 * SCALE_DEN
            }
        };
        (((out_w as f32 * self.config.width_fraction).round() as u32).max(64), scale120)
    }

    /// Fractional path in use: viewport destination = logical size, buffer scale 1.
    fn fractional_active(&self) -> bool {
        self.fractional.is_some() && self.viewport.is_some() && self.preferred120.is_some()
    }

    /// Releases the layer surface and the objects that hang on it.
    fn drop_surface(&mut self) {
        if let Some(v) = self.viewport.take() {
            v.destroy();
        }
        if let Some(f) = self.fractional.take() {
            f.destroy();
        }
        self.layer = None;
        self.entered = None;
        self.surface_scale = 1;
    }

    /// New position, width or opacity: the surface is dropped and made again on the next sync,
    /// which re-applies anchors and margins (they cannot change under a configured buffer).
    fn set_look(&mut self, config: OverlayConfig) {
        if config == self.config {
            return;
        }
        self.config = config;
        self.drop_surface();
        self.configured = false;
        self.dirty = true;
        self.sized = (0, 0);
    }

    /// Brings the surface in line with the wanted visibility and content.
    fn sync(&mut self, qh: &QueueHandle<Self>, visible: bool) {
        if !(visible && self.picture.is_some()) {
            if self.layer.is_some() {
                self.drop_surface();
                self.configured = false;
            }
            return;
        }
        let target = self.target();
        if target != self.sized {
            self.dirty = true;
        }
        if self.layer.is_none() {
            self.create(qh);
        }
        if self.dirty && self.configured {
            self.draw();
        }
    }

    fn create(&mut self, qh: &QueueHandle<Self>) {
        let surface = self.compositor.create_surface(qh);
        // Empty input region: clicks go through.
        if let Ok(region) = Region::new(&self.compositor) {
            surface.set_input_region(Some(region.wl_region()));
        }
        if let (Some(vp), Some(fm)) = (&self.viewporter, &self.fractional_manager) {
            self.viewport = Some(vp.get_viewport(&surface, qh, ()));
            self.fractional = Some(fm.get_fractional_scale(&surface, qh, ()));
        }
        let layer = self.layer_shell.create_layer_surface(qh, surface, Layer::Overlay, Some("keyboard-forge-overlay"), None);
        let e = edges(self.config.position);
        let mut anchor = Anchor::empty();
        anchor.set(Anchor::TOP, e.top);
        anchor.set(Anchor::BOTTOM, e.bottom);
        anchor.set(Anchor::LEFT, e.left);
        anchor.set(Anchor::RIGHT, e.right);
        layer.set_anchor(anchor);
        let m = self.config.margin;
        layer.set_margin(m, m, m, m);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_exclusive_zone(0);
        let (lw, scale) = self.target();
        match &self.picture {
            Some(p) => {
                let (w, h) = dimensions(p, lw, scale).logical;
                layer.set_size(w, h);
            }
            None => layer.set_size(1, 1),
        }
        layer.commit();
        self.layer = Some(layer);
        self.configured = false;
        self.dirty = true;
    }

    fn draw(&mut self) {
        let (Some(layer), Some(picture)) = (&self.layer, &self.picture) else { return };
        let (lw, scale) = self.target();
        let dims = dimensions(picture, lw, scale);
        let (width, height) = dims.physical;
        // Slots released by the compositor are reused by the pool: no allocation per key press.
        let Ok((buffer, canvas)) = self.pool.create_buffer(width as i32, height as i32, width as i32 * 4, wl_shm::Format::Argb8888) else {
            return;
        };
        render_into(picture, width, height, self.config.opacity, canvas);
        let surface = layer.wl_surface();
        layer.set_size(dims.logical.0, dims.logical.1);
        match (&self.viewport, self.fractional_active()) {
            (Some(vp), true) => {
                vp.set_destination(dims.logical.0 as i32, dims.logical.1 as i32);
                surface.set_buffer_scale(1);
            }
            _ => surface.set_buffer_scale((scale / SCALE_DEN).max(1) as i32),
        }
        surface.damage_buffer(0, 0, width as i32, height as i32);
        if buffer.attach_to(surface).is_ok() {
            layer.commit();
            self.sized = (lw, scale);
            self.dirty = false;
        }
    }
}

impl CompositorHandler for State {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, factor: i32) {
        self.surface_scale = factor.max(1);
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, output: &wl_output::WlOutput) {
        self.entered = Some(output.clone());
    }
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, output: &wl_output::WlOutput) {
        if self.entered.as_ref() == Some(output) {
            self.entered = None;
        }
    }
}

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for State {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.closed = true;
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface, _: LayerSurfaceConfigure, _: u32) {
        self.configured = true;
        self.draw();
    }
}

impl ShmHandler for State {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

delegate_noop!(State: WpViewporter);
delegate_noop!(State: WpViewport);
delegate_noop!(State: WpFractionalScaleManagerV1);

impl Dispatch<WpFractionalScaleV1, ()> for State {
    fn event(state: &mut Self, _: &WpFractionalScaleV1, event: wp_fractional_scale_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            if state.preferred120 != Some(scale) {
                eprintln!("sovrimpressione: scala preferita {scale}/120 = {:.3}", scale as f32 / SCALE_DEN as f32);
                state.preferred120 = Some(scale);
                state.dirty = true;
            }
        }
    }
}

delegate_compositor!(State);
delegate_output!(State);
delegate_shm!(State);
delegate_layer!(State);
delegate_registry!(State);
