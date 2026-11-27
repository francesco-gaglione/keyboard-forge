//! Draws the keyboard picture on the CPU: dark translucent rounded panel, the layer name on top
//! and one rounded tile per key. Own rasteriser (signed distance for the shapes, `ab_glyph` for
//! the text); no egui, no GPU.

use ab_glyph::{point, Font, FontRef, GlyphId, PxScale, ScaleFont};
use keyboard_forge_presentation::overlay_picture::{KeyboardPicture, PictureKey};

const DEJAVU: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans.ttf");
const SYMBOLS: &[u8] = include_bytes!("../../../assets/fonts/NotoSansSymbols-Regular.ttf");

const PANEL: [u8; 3] = [16, 16, 20];
const TILE: [u8; 3] = [66, 68, 80];
const TEXT: [u8; 3] = [238, 238, 242];
const TEXT_FADED: [u8; 3] = [150, 150, 160];

/// Premultiplied ARGB8888, little endian (the `wl_shm` `Argb8888` byte order).
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// Scale denominator of `wp_fractional_scale_v1`: scales are given in 120ths.
pub const SCALE_DEN: u32 = 120;

/// Sizes of the picture: the logical size (surface and viewport destination, integers) and the
/// buffer size in physical pixels, `round(logical * scale)` as the fractional-scale protocol says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dimensions {
    pub logical: (u32, u32),
    pub physical: (u32, u32),
}

/// Logical length to physical pixels at `scale120` (in 120ths), rounded half up.
pub fn to_physical(logical: u32, scale120: u32) -> u32 {
    (u64::from(logical) * u64::from(scale120.max(1)) + u64::from(SCALE_DEN) / 2).div_euclid(u64::from(SCALE_DEN)) as u32
}

/// Sizes of the picture for a logical `logical_width` at `scale120`. The layout is computed on
/// the physical width, so fonts, radii and gaps are rasterised at their real size.
pub fn dimensions(pic: &KeyboardPicture, logical_width: u32, scale120: u32) -> Dimensions {
    let scale120 = scale120.max(1);
    let lw = logical_width.max(1);
    let pw = to_physical(lw, scale120);
    let m = Metrics::new(pw as f32);
    let ph = m.pad * 2.0 + m.title + m.gap_title + pic.aspect * m.board_w;
    // Whole logical pixels for the height, then the physical height that goes with them.
    let lh = (ph.ceil() as u32 * SCALE_DEN).div_ceil(scale120).max(1);
    Dimensions { logical: (lw, lh), physical: (pw, to_physical(lh, scale120)) }
}

struct Metrics {
    pad: f32,
    title: f32,
    gap_title: f32,
    board_w: f32,
    gap: f32,
    radius: f32,
}

impl Metrics {
    fn new(w: f32) -> Self {
        let pad = w * 0.03;
        Self { pad, title: w * 0.05, gap_title: w * 0.015, board_w: w - 2.0 * pad, gap: (w * 0.005).max(1.0), radius: w * 0.04 }
    }
}

struct Fonts {
    main: FontRef<'static>,
    fallback: FontRef<'static>,
}

impl Fonts {
    fn new() -> Self {
        Self {
            main: FontRef::try_from_slice(DEJAVU).expect("embedded font"),
            fallback: FontRef::try_from_slice(SYMBOLS).expect("embedded font"),
        }
    }

    /// DejaVu first; Noto Sans Symbols for what DejaVu lacks (arrows, ⌘...).
    fn pick(&self, c: char) -> (&FontRef<'static>, GlyphId) {
        let id = self.main.glyph_id(c);
        if id.0 == 0 {
            let alt = self.fallback.glyph_id(c);
            if alt.0 != 0 {
                return (&self.fallback, alt);
            }
        }
        (&self.main, id)
    }

    fn width(&self, text: &str, size: f32) -> f32 {
        text.chars()
            .map(|c| {
                let (f, id) = self.pick(c);
                f.as_scaled(PxScale::from(size)).h_advance(id)
            })
            .sum()
    }

    /// (ascent + descent) / 2 at `size`: distance from the vertical centre to the baseline.
    fn mid(&self, size: f32) -> f32 {
        let sf = self.main.as_scaled(PxScale::from(size));
        (sf.ascent() + sf.descent()) / 2.0
    }
}

/// Integer pixel rectangle `x0..x1`, `y0..y1`.
#[derive(Clone, Copy)]
struct Clip {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

struct Canvas<'a> {
    w: i32,
    h: i32,
    px: &'a mut [u8],
}

impl Canvas<'_> {
    /// `colour` over the pixel with opacity `a` (premultiplied destination).
    fn over(&mut self, x: i32, y: i32, c: [u8; 3], a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a <= 0.0 {
            return;
        }
        let o = ((y * self.w + x) * 4) as usize;
        let inv = 1.0 - a;
        let p = &mut self.px[o..o + 4];
        p[0] = (f32::from(c[2]) * a + f32::from(p[0]) * inv).round().min(255.0) as u8;
        p[1] = (f32::from(c[1]) * a + f32::from(p[1]) * inv).round().min(255.0) as u8;
        p[2] = (f32::from(c[0]) * a + f32::from(p[2]) * inv).round().min(255.0) as u8;
        p[3] = (255.0 * a + f32::from(p[3]) * inv).round().min(255.0) as u8;
    }

    /// Rounded rectangle, antialiased; `inset` shrinks it (used for outlines).
    fn rrect(&mut self, r: [f32; 4], radius: f32, c: [u8; 3], a: f32, ring: Option<f32>) {
        let cover = |x: f32, y: f32, [rx, ry, rw, rh]: [f32; 4], rad: f32| {
            let (cx, cy) = (rx + rw / 2.0, ry + rh / 2.0);
            let rad = rad.min(rw / 2.0).min(rh / 2.0).max(0.0);
            let (qx, qy) = ((x - cx).abs() - (rw / 2.0 - rad), (y - cy).abs() - (rh / 2.0 - rad));
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad;
            (0.5 - d).clamp(0.0, 1.0)
        };
        let inner = ring.map(|s| [r[0] + s, r[1] + s, r[2] - 2.0 * s, r[3] - 2.0 * s]);
        for y in (r[1].floor() as i32 - 1)..=((r[1] + r[3]).ceil() as i32 + 1) {
            for x in (r[0].floor() as i32 - 1)..=((r[0] + r[2]).ceil() as i32 + 1) {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let mut k = cover(fx, fy, r, radius);
                if let (Some(i), Some(s)) = (inner, ring) {
                    k = (k - cover(fx, fy, i, radius - s)).max(0.0);
                }
                self.over(x, y, c, a * k);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// Text centred on `cx`, with its vertical middle at `cy`, clipped to `clip`.
    fn text(&mut self, fonts: &Fonts, text: &str, size: f32, cx: f32, cy: f32, c: [u8; 3], clip: Clip) {
        let scale = PxScale::from(size);
        let mut x = cx - fonts.width(text, size) / 2.0;
        let baseline = cy + fonts.mid(size);
        for ch in text.chars() {
            let (font, id) = fonts.pick(ch);
            let adv = font.as_scaled(scale).h_advance(id);
            if let Some(o) = font.outline_glyph(id.with_scale_and_position(scale, point(x, baseline))) {
                let b = o.px_bounds();
                let (bx, by) = (b.min.x as i32, b.min.y as i32);
                o.draw(|gx, gy, v| {
                    let (px, py) = (bx + gx as i32, by + gy as i32);
                    if px >= clip.x0 && px < clip.x1 && py >= clip.y0 && py < clip.y1 {
                        self.over(px, py, c, v);
                    }
                });
            }
            x += adv;
        }
    }
}

/// Black or white text, whichever contrasts more with the background.
pub fn text_color(bg: [u8; 3]) -> [u8; 3] {
    let lin = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let lum = 0.2126 * lin(bg[0]) + 0.7152 * lin(bg[1]) + 0.0722 * lin(bg[2]);
    if lum > 0.179 { [20, 20, 24] } else { [255, 255, 255] }
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let f = |i: usize| (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t).round() as u8;
    [f(0), f(1), f(2)]
}

/// Largest font size, at most `base`, with which `text` fits in `avail` (never below 35% of `base`).
fn fit(fonts: &Fonts, text: &str, base: f32, avail: f32) -> f32 {
    let w = fonts.width(text, base);
    if w <= avail || w <= 0.0 {
        base
    } else {
        (base * avail / w).max(base * 0.35)
    }
}

/// Draws the whole picture into `canvas` (`width * height * 4` bytes, overwritten).
/// `opacity` is the panel opacity (tiles and text stay opaque on it).
pub fn render_into(pic: &KeyboardPicture, width: u32, height: u32, opacity: f32, canvas: &mut [u8]) {
    let n = (width * height * 4) as usize;
    let canvas = &mut canvas[..n];
    canvas.fill(0);
    let fonts = Fonts::new();
    let m = Metrics::new(width as f32);
    let mut cv = Canvas { w: width as i32, h: height as i32, px: canvas };
    cv.rrect([0.0, 0.0, width as f32, height as f32], m.radius, PANEL, opacity.clamp(0.0, 1.0), None);

    let full = Clip { x0: 0, y0: 0, x1: width as i32, y1: height as i32 };
    let title_size = fit(&fonts, &pic.title, m.title * 0.9, m.board_w);
    cv.text(&fonts, &pic.title, title_size, width as f32 / 2.0, m.pad + m.title / 2.0, pic.layer_color, full);

    let (ox, oy) = (m.pad, m.pad + m.title + m.gap_title);
    // Pressed keys last, so that their outline is never covered by a neighbour.
    for key in pic.keys.iter().filter(|k| !k.pressed).chain(pic.keys.iter().filter(|k| k.pressed)) {
        draw_key(&mut cv, &fonts, key, pic.layer_color, &m, ox, oy);
    }
}

fn draw_key(cv: &mut Canvas, fonts: &Fonts, k: &PictureKey, layer_color: [u8; 3], m: &Metrics, ox: f32, oy: f32) {
    let g = m.gap / 2.0;
    let rect = [ox + k.x * m.board_w + g, oy + k.y * m.board_w + g, k.w * m.board_w - m.gap, k.h * m.board_w - m.gap];
    let radius = rect[2].min(rect[3]) * 0.2;
    let (fill, label) = if k.pressed {
        let base = k.tint.unwrap_or(layer_color);
        let fill = mix(base, [255, 255, 255], 0.55);
        cv.rrect(rect, radius, fill, 1.0, None);
        cv.rrect(rect, radius, [255, 255, 255], 1.0, Some((rect[2].min(rect[3]) * 0.07).max(1.5)));
        (fill, text_color(fill))
    } else {
        let (base_a, tint_a, label) = if k.faded { (0.35, 0.12, TEXT_FADED) } else { (0.95, 0.30, TEXT) };
        cv.rrect(rect, radius, TILE, base_a, None);
        if let Some(t) = k.tint {
            cv.rrect(rect, radius, t, tint_a, None);
        }
        (TILE, label)
    };
    let _ = fill;
    let clip = Clip {
        x0: rect[0].floor() as i32,
        y0: rect[1].floor() as i32,
        x1: (rect[0] + rect[2]).ceil() as i32,
        y1: (rect[1] + rect[3]).ceil() as i32,
    };
    let (cx, avail) = (rect[0] + rect[2] / 2.0, rect[2] * 0.9);
    let base = rect[3] * 0.42;
    match k.hold.as_deref().filter(|h| !h.is_empty()) {
        Some(hold) => {
            let ms = fit(fonts, &k.main, base * 0.9, avail);
            let hs = fit(fonts, hold, base * 0.6, avail);
            cv.text(fonts, &k.main, ms, cx, rect[1] + rect[3] * 0.36, label, clip);
            cv.text(fonts, hold, hs, cx, rect[1] + rect[3] * 0.74, label, clip);
        }
        None => {
            let ms = fit(fonts, &k.main, base, avail);
            cv.text(fonts, &k.main, ms, cx, rect[1] + rect[3] / 2.0, label, clip);
        }
    }
}

/// Allocating convenience wrapper (tests, tools): the picture at `logical_width` and `scale120`.
pub fn render(pic: &KeyboardPicture, logical_width: u32, scale120: u32, opacity: f32) -> Image {
    let (width, height) = dimensions(pic, logical_width, scale120).physical;
    let mut data = vec![0u8; (width * height * 4) as usize];
    render_into(pic, width, height, opacity, &mut data);
    Image { width, height, data }
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyboard_forge_domain::KeyKind;

    fn key(x: f32, main: &str, pressed: bool) -> PictureKey {
        PictureKey { x, y: 0.0, w: 0.2, h: 0.2, main: main.into(), hold: None, kind: KeyKind::Normal, tint: None, faded: false, pressed }
    }
    fn pic(keys: Vec<PictureKey>) -> KeyboardPicture {
        KeyboardPicture { title: "Navigazione".into(), layer_color: [200, 60, 60], aspect: 0.3, keys }
    }
    fn alpha(img: &Image, x: u32, y: u32) -> u8 {
        img.data[((y * img.width + x) * 4 + 3) as usize]
    }
    fn rgb(img: &Image, x: u32, y: u32) -> [u8; 3] {
        let o = ((y * img.width + x) * 4) as usize;
        [img.data[o + 2], img.data[o + 1], img.data[o]]
    }

    #[test]
    fn corner_transparent_panel_translucent() {
        let img = render(&pic(vec![key(0.1, "A", false)]), 400, 120, 0.85);
        assert_eq!(alpha(&img, 0, 0), 0);
        let a = alpha(&img, img.width / 2, img.height - 3);
        assert!((i32::from(a) - 217).abs() <= 2, "alpha {a}");
        assert_eq!(img.data.len(), (img.width * img.height * 4) as usize);
    }

    #[test]
    fn physical_size_rounds_like_the_viewport() {
        for (scale120, expect) in [(120, 400), (150, 500), (180, 600), (240, 800)] {
            assert_eq!(to_physical(400, scale120), expect);
            let d = dimensions(&pic(vec![]), 400, scale120);
            assert_eq!(d.logical.0, 400);
            assert_eq!(d.physical.0, expect);
            assert_eq!(d.physical.1, to_physical(d.logical.1, scale120));
            let img = render(&pic(vec![]), 400, scale120, 0.85);
            assert_eq!((img.width, img.height), d.physical);
        }
        // Odd sizes at 1.25: 333 * 1.25 = 416.25 -> 416; 3 * 1.25 = 3.75 -> 4.
        assert_eq!(to_physical(333, 150), 416);
        assert_eq!(to_physical(3, 150), 4);
        assert_eq!(to_physical(1, 150), 1);
    }

    #[test]
    fn logical_layout_is_the_same_at_every_scale() {
        let heights: Vec<f32> = [120, 150, 180, 240].iter().map(|s| dimensions(&pic(vec![]), 400, *s).logical.1 as f32).collect();
        for h in &heights {
            assert!((h - heights[0]).abs() <= 2.0, "{heights:?}");
        }
        let tall = KeyboardPicture { aspect: 0.6, ..pic(vec![]) };
        assert!(dimensions(&tall, 400, 120).logical.1 > dimensions(&pic(vec![]), 400, 120).logical.1);
    }

    #[test]
    fn pressed_key_is_brighter_than_resting() {
        let (rest, down) = (render(&pic(vec![key(0.1, "", false)]), 400, 120, 0.85), render(&pic(vec![key(0.1, "", true)]), 400, 120, 0.85));
        let m = Metrics::new(400.0);
        let (x, y) = ((m.pad + (0.1 + 0.02) * m.board_w) as u32, (m.pad + m.title + m.gap_title + 0.02 * m.board_w) as u32);
        let sum = |c: [u8; 3]| u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]);
        assert!(sum(rgb(&down, x, y)) > sum(rgb(&rest, x, y)) + 150);
    }

    #[test]
    fn label_changes_pixels_and_long_label_stays_in_the_tile() {
        let blank = render(&pic(vec![key(0.1, "", false)]), 400, 120, 0.85);
        let long = render(&pic(vec![key(0.1, "WWWWWWWWWWWWWWWW", false)]), 400, 120, 0.85);
        assert_ne!(blank.data, long.data);
        // Left of the tile (still inside the board) nothing is drawn by the label.
        let m = Metrics::new(400.0);
        let y = (m.pad + m.title + m.gap_title + 0.1 * m.board_w) as u32;
        let x = (m.pad + 0.1 * m.board_w) as u32 - 4;
        assert_eq!(rgb(&blank, x, y), rgb(&long, x, y));
    }

    #[test]
    fn symbols_fall_back_to_noto() {
        let f = Fonts::new();
        let (_, id) = f.pick('⌘');
        assert_ne!(id.0, 0);
    }

    #[test]
    fn text_has_contrast_with_background() {
        assert_eq!(text_color([255, 255, 0]), [20, 20, 24]);
        assert_eq!(text_color([10, 20, 80]), [255, 255, 255]);
    }
}
