//! Vetro smerigliato in wgpu: sfondo procedurale -> mezza risoluzione -> blur
//! separabile (4 passate) -> quad arrotondato per ogni pannello che campiona il risultato.
use std::collections::HashMap;

use eframe::egui;

use crate::mode::{pane_fill, GlassMode};
use crate::style::{Theme, Tokens};
use egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};
use wgpu::util::DeviceExt;

const OFF_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

struct GlassRes {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    p_bg_off: wgpu::RenderPipeline,
    p_blur: wgpu::RenderPipeline,
    p_bg: wgpu::RenderPipeline,
    p_glass: wgpu::RenderPipeline,
    size: (u32, u32),
    tex: Option<[wgpu::Texture; 2]>,
    views: Option<[wgpu::TextureView; 2]>,
    groups: HashMap<u64, wgpu::BindGroup>,
}

fn pipeline(
    d: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    sh: &wgpu::ShaderModule,
    fs: &str,
    fmt: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs),
        layout: Some(layout),
        vertex: wgpu::VertexState { module: sh, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        fragment: Some(wgpu::FragmentState {
            module: sh,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format: fmt, blend, write_mask: wgpu::ColorWrites::ALL })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub fn install(rs: &egui_wgpu::RenderState) {
    let d = &rs.device;
    let sh = d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("glass"),
        source: wgpu::ShaderSource::Wgsl(include_str!("glass.wgsl").into()),
    });
    let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        ..Default::default()
    });
    let tf = rs.target_format;
    let res = GlassRes {
        p_bg_off: pipeline(d, &pl, &sh, "fs_bg", OFF_FORMAT, None),
        p_blur: pipeline(d, &pl, &sh, "fs_blur", OFF_FORMAT, None),
        p_bg: pipeline(d, &pl, &sh, "fs_bg", tf, None),
        p_glass: pipeline(d, &pl, &sh, "fs_glass", tf, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)),
        layout,
        sampler,
        size: (0, 0),
        tex: None,
        views: None,
        groups: HashMap::new(),
    };
    rs.renderer.write().callback_resources.insert(res);
}

impl GlassRes {
    fn group(&self, d: &wgpu::Device, u: [f32; 12], view: &wgpu::TextureView) -> wgpu::BindGroup {
        let buf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        })
    }
}

fn pass(enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, g: &wgpu::BindGroup) {
    let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    p.set_pipeline(pipe);
    p.set_bind_group(0, g, &[]);
    p.draw(0..3, 0..1);
}

/// Sfondo + blur: va disegnato per primo, a tutto schermo.
struct Backdrop {
    dark: bool,
    time: f32,
    blur: f32,
}

impl CallbackTrait for Backdrop {
    fn prepare(
        &self,
        d: &wgpu::Device,
        _q: &wgpu::Queue,
        sd: &ScreenDescriptor,
        enc: &mut wgpu::CommandEncoder,
        cr: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let r: &mut GlassRes = cr.get_mut().unwrap();
        let full = (sd.size_in_pixels[0], sd.size_in_pixels[1]);
        let half = ((full.0 / 2).max(1), (full.1 / 2).max(1));
        if r.size != half || r.tex.is_none() {
            let mk = || {
                d.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d { width: half.0, height: half.1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: OFF_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
            };
            let t = [mk(), mk()];
            r.views = Some([t[0].create_view(&Default::default()), t[1].create_view(&Default::default())]);
            r.tex = Some(t);
            r.size = half;
        }
        r.groups.clear();
        let dk = if self.dark { 1.0 } else { 0.0 };
        let views = r.views.clone().unwrap();
        let hres = [half.0 as f32, half.1 as f32];
        let u_bg = |res: [f32; 2]| [0., 0., 0., 0., 0., dk, self.time, 0., res[0], res[1], 0., 0.];
        // 1) sfondo a mezza risoluzione in A
        let g = r.group(d, u_bg(hres), &views[1]);
        pass(enc, &views[0], &r.p_bg_off, &g);
        // 2) blur: A->B orizzontale, B->A verticale, due volte (raggio crescente)
        let s = self.blur;
        for k in 0..2 {
            let sp = s * (1.0 + k as f32);
            let gh = r.group(d, [0., 0., 0., 0., 0., 0., 0., 0., hres[0], hres[1], sp, 0.], &views[0]);
            pass(enc, &views[1], &r.p_blur, &gh);
            let gv = r.group(d, [0., 0., 0., 0., 0., 0., 0., 0., hres[0], hres[1], 0., sp], &views[1]);
            pass(enc, &views[0], &r.p_blur, &gv);
        }
        // 3) gruppo per il disegno dello sfondo nitido sulla finestra
        let g = r.group(d, u_bg([full.0 as f32, full.1 as f32]), &views[0]);
        r.groups.insert(u64::MAX, g);
        Vec::new()
    }

    fn paint(&self, _i: egui::PaintCallbackInfo, rp: &mut wgpu::RenderPass<'static>, cr: &CallbackResources) {
        let r: &GlassRes = cr.get().unwrap();
        rp.set_pipeline(&r.p_bg);
        rp.set_bind_group(0, &r.groups[&u64::MAX], &[]);
        rp.draw(0..3, 0..1);
    }
}

/// Un pannello di vetro: campiona lo sfondo sfocato dentro un rettangolo arrotondato.
struct Pane {
    id: u64,
    rect_px: [f32; 4],
    radius_px: f32,
    alpha: f32,
}

impl CallbackTrait for Pane {
    fn prepare(
        &self,
        d: &wgpu::Device,
        _q: &wgpu::Queue,
        sd: &ScreenDescriptor,
        _e: &mut wgpu::CommandEncoder,
        cr: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let r: &mut GlassRes = cr.get_mut().unwrap();
        let v = r.views.as_ref().unwrap()[0].clone();
        let u = [
            self.rect_px[0], self.rect_px[1], self.rect_px[2], self.rect_px[3],
            self.radius_px, self.alpha, 0., 0.,
            sd.size_in_pixels[0] as f32, sd.size_in_pixels[1] as f32, 0., 0.,
        ];
        let g = r.group(d, u, &v);
        r.groups.insert(self.id, g);
        Vec::new()
    }

    fn paint(&self, _i: egui::PaintCallbackInfo, rp: &mut wgpu::RenderPass<'static>, cr: &CallbackResources) {
        let r: &GlassRes = cr.get().unwrap();
        rp.set_pipeline(&r.p_glass);
        rp.set_bind_group(0, &r.groups[&self.id], &[]);
        rp.draw(0..3, 0..1);
    }
}

/// API per la UI: tiene modo, tema e contatore degli id, e disegna sfondo e pannelli.
pub struct Glass {
    next: u64,
    pub theme: Theme,
    pub mode: GlassMode,
    /// Opacità dei pannelli disegnati ora (1 = pieni); serve alle dissolvenze.
    pub alpha: f32,
}

impl Glass {
    pub fn new(theme: Theme, mode: GlassMode) -> Self {
        Self { next: 0, theme, mode, alpha: 1.0 }
    }

    fn dark(&self) -> bool {
        self.theme == Theme::Dark
    }

    /// Sfondo a tutto schermo, da disegnare per primo in ogni frame. Con vetro
    /// spento è un riempimento pieno (nessuno shader).
    pub fn backdrop(&mut self, ui: &egui::Ui, time: f32) {
        self.next = 0;
        let rect = ui.ctx().content_rect();
        match self.mode {
            GlassMode::Blur => {
                ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                    rect,
                    Backdrop { dark: self.dark(), time, blur: 1.6 },
                ));
            }
            GlassMode::Solid => {
                let t = Tokens::of(self.theme);
                ui.painter().rect_filled(rect, 0.0, t.bg_top);
            }
        }
    }

    /// Pannello di vetro in `rect`. `tint` sostituisce la tinta del tema (solo con
    /// la sfocatura). `ppp` sono i pixel per punto (`ctx.pixels_per_point()`).
    pub fn pane(&mut self, painter: &egui::Painter, rect: egui::Rect, radius: f32, tint: Option<egui::Color32>, ppp: f32) {
        let t = Tokens::of(self.theme);
        let fill = pane_fill(self.mode, &t, tint);
        let al = self.alpha.clamp(0.0, 1.0);
        let shadow = egui::epaint::Shadow {
            offset: [0, 6],
            blur: t.shadow_blur,
            spread: 0,
            color: egui::Color32::from_black_alpha((t.shadow_alpha as f32 * al) as u8),
        };
        painter.add(shadow.as_shape(rect, radius));
        if fill.use_blur {
            self.next += 1;
            painter.add(egui_wgpu::Callback::new_paint_callback(
                rect.expand(1.0),
                Pane {
                    id: self.next,
                    rect_px: [rect.min.x * ppp, rect.min.y * ppp, rect.width() * ppp, rect.height() * ppp],
                    radius_px: radius * ppp,
                    alpha: al,
                },
            ));
        }
        painter.rect_filled(rect, radius, fill.color.gamma_multiply(al));
        painter.rect_stroke(rect, radius, egui::Stroke::new(1.0, t.glass_border.gamma_multiply(al)), egui::StrokeKind::Inside);
        if fill.use_blur {
            // riflesso sul bordo alto
            let top = egui::Rect::from_min_max(
                rect.min + egui::vec2(radius, 1.0),
                egui::pos2(rect.max.x - radius, rect.min.y + 2.0),
            );
            painter.rect_filled(top, 1.0, egui::Color32::from_white_alpha(((if self.dark() { 38.0 } else { 90.0 }) * al) as u8));
        }
    }
}
