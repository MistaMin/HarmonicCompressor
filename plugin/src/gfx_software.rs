//! Portable software implementation of [`crate::gfx`] (`Canvas` and `Graphics`) for Windows, Linux,
//! and macOS builds with the `portable-gfx` feature.
//!
//! No system graphics library is used. Text uses the bundled open-licence Inter face from
//! `openplugin::dri::text` (SIL Open Font License 1.1) rasterised through its `GlyphCache`.

use std::sync::OnceLock;

use openplugin::dri::goodlookindri::scene::FontId;
use openplugin::dri::text::{self, GlyphCache};

use super::{Affine, Colour, El, Font, Gradient, IRect, Just, Path, Rect, Stroke};

// ---- fonts (bundled Inter, SIL OFL 1.1) ------------------------------------------------------------

struct SoftFace {
    id: FontId,
    ascent: f32,
    descent: f32,
}

fn soft_face(bold: bool) -> &'static SoftFace {
    static PLAIN: OnceLock<SoftFace> = OnceLock::new();
    static BOLD: OnceLock<SoftFace> = OnceLock::new();
    let init = |bytes: &'static [u8]| {
        let id = text::register(bytes).unwrap_or(FontId::DEFAULT);
        let f = text::face_of(id);
        let (ascent, descent) = f
            .horizontal_line_metrics(1.0)
            .map_or((0.96, 0.25), |m| (m.ascent.abs(), m.descent.abs()));
        SoftFace { id, ascent, descent }
    };
    if bold {
        BOLD.get_or_init(|| init(text::bundled::INTER_BOLD))
    } else {
        PLAIN.get_or_init(|| init(text::bundled::INTER_REGULAR))
    }
}

fn font_em(font: Font) -> f32 {
    let face = soft_face(font.bold);
    font.height / (face.ascent + face.descent)
}

fn font_ascent(font: Font) -> f32 {
    let face = soft_face(font.bold);
    face.ascent / (face.ascent + face.descent) * font.height
}

#[derive(Clone, Copy)]
struct ShapedGlyph {
    ch: char,
    advance: f32,
    whitespace: bool,
}

fn shape_soft(text: &str, font: Font) -> Vec<ShapedGlyph> {
    let face = soft_face(font.bold);
    let f = text::face_of(face.id);
    let em = font_em(font);
    let mut out: Vec<ShapedGlyph> = Vec::with_capacity(text.len());
    let mut prev: Option<char> = None;
    for ch in text.chars() {
        let kern = prev.and_then(|p| f.horizontal_kern(p, ch, em)).unwrap_or(0.0);
        if kern != 0.0
            && let Some(last) = out.last_mut()
        {
            last.advance += kern * font.hscale;
        }
        let adv = f.metrics(ch, em).advance_width * font.hscale;
        let whitespace = matches!(ch, ' ' | '\t' | '\u{a0}');
        out.push(ShapedGlyph { ch, advance: adv, whitespace });
        prev = Some(ch);
    }
    out
}

fn effective_length(glyphs: &[ShapedGlyph]) -> f32 {
    let total: f32 = glyphs.iter().map(|g| g.advance).sum();
    let trailing: f32 = glyphs.iter().rev().take_while(|g| g.whitespace).map(|g| g.advance).sum();
    total - trailing
}

fn curtail(mut glyphs: Vec<ShapedGlyph>, width: f32, font: Font) -> Vec<ShapedGlyph> {
    let ellipsis = shape_soft("\u{2026}", font);
    let ellipsis_len = effective_length(&ellipsis);
    let mut length: f32 = glyphs.iter().map(|g| g.advance).sum();
    let mut keep = 0;
    for i in (0..glyphs.len()).rev() {
        length -= glyphs[i].advance;
        if width >= ellipsis_len + length {
            keep = i;
            break;
        }
    }
    glyphs.truncate(keep);
    glyphs.extend(ellipsis);
    glyphs
}

/// Lookup table for lifting light-on-dark glyph coverage (`c^(1/1.45)`), avoiding `powf` per pixel.
fn gamma_lift_table() -> &'static [u8; 256] {
    static LUT: OnceLock<[u8; 256]> = OnceLock::new();
    LUT.get_or_init(|| {
        std::array::from_fn(|i| {
            if i == 0 {
                0
            } else if i == 255 {
                255
            } else {
                (((i as f32 / 255.0).powf(1.0 / 1.45)) * 255.0 + 0.5) as u8
            }
        })
    })
}

#[inline]
fn luma(r: u32, g: u32, b: u32) -> u32 {
    2 * r + 5 * g + b
}

// ---- clipping, fills and blending ------------------------------------------------------------------

/// Device-pixel clip rectangle (`x0..x1`, `y0..y1`), top-left origin.
#[derive(Clone, Copy, Debug)]
struct ClipRect {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl ClipRect {
    fn intersect(self, o: ClipRect) -> Option<ClipRect> {
        let r = ClipRect {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        };
        (r.x1 > r.x0 && r.y1 > r.y0).then_some(r)
    }

    /// Integer pixel bounds covering every pixel touched by this clip rect inside `0..w`, `0..h`.
    fn int_bounds(self, w: usize, h: usize) -> (usize, usize, usize, usize) {
        let ix0 = (self.x0.floor().max(0.0) as usize).min(w);
        let iy0 = (self.y0.floor().max(0.0) as usize).min(h);
        let ix1 = (self.x1.ceil().max(0.0) as usize).min(w);
        let iy1 = (self.y1.ceil().max(0.0) as usize).min(h);
        (ix0, iy0, ix1, iy1)
    }

    #[inline]
    fn cov_x(self, x: usize) -> f32 {
        let xf = x as f32;
        ((xf + 1.0).min(self.x1) - xf.max(self.x0)).clamp(0.0, 1.0)
    }

    #[inline]
    fn cov_y(self, y: usize) -> f32 {
        let yf = y as f32;
        ((yf + 1.0).min(self.y1) - yf.max(self.y0)).clamp(0.0, 1.0)
    }
}

/// Ensures no two clip rectangles overlap so multi-rect damage repaints touch each pixel once.
fn disjoint_clips(rects: &[IRect], w: usize, h: usize) -> Vec<ClipRect> {
    let bounds = ClipRect { x0: 0.0, y0: 0.0, x1: w as f32, y1: h as f32 };
    let mut out: Vec<ClipRect> = Vec::with_capacity(rects.len());
    for r in rects {
        let Some(cand) = ClipRect {
            x0: r.x as f32,
            y0: r.y as f32,
            x1: r.right() as f32,
            y1: r.bottom() as f32,
        }
        .intersect(bounds) else {
            continue;
        };
        // Subtract any already-accepted rect from `pending` (for disjoint damage regions, no split occurs).
        let mut pending = vec![cand];
        for &existing in &out {
            let mut next = Vec::with_capacity(pending.len());
            for p in pending {
                let Some(ov) = p.intersect(existing) else {
                    next.push(p);
                    continue;
                };
                if ov.y0 > p.y0 {
                    next.push(ClipRect { x0: p.x0, y0: p.y0, x1: p.x1, y1: ov.y0 });
                }
                if ov.y1 < p.y1 {
                    next.push(ClipRect { x0: p.x0, y0: ov.y1, x1: p.x1, y1: p.y1 });
                }
                if ov.x0 > p.x0 {
                    next.push(ClipRect { x0: p.x0, y0: ov.y0, x1: ov.x0, y1: ov.y1 });
                }
                if ov.x1 < p.x1 {
                    next.push(ClipRect { x0: ov.x1, y0: ov.y0, x1: p.x1, y1: ov.y1 });
                }
            }
            pending = next;
        }
        out.extend(pending);
    }
    out
}

#[derive(Clone, Copy)]
enum Fill {
    Colour(Colour),
    Gradient(Gradient),
}

/// Straight-alpha RGBA in 0..255 (`[r, g, b, a]`) with `a` in 0..1.
#[derive(Clone, Copy)]
struct Rgba {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

impl Rgba {
    #[inline]
    fn from_colour(c: Colour) -> Self {
        Rgba {
            r: c.red() as f32,
            g: c.green() as f32,
            b: c.blue() as f32,
            a: c.alpha() as f32 / 255.0,
        }
    }

    #[inline]
    fn to_opaque_u32(self) -> u32 {
        0xff00_0000
            | ((self.r + 0.5) as u32 & 255) << 16
            | ((self.g + 0.5) as u32 & 255) << 8
            | ((self.b + 0.5) as u32 & 255)
    }
}

/// A fill resolved into device-pixel coordinates.
#[derive(Clone, Copy)]
enum Paint {
    Solid(Rgba),
    Linear {
        c1: Rgba,
        dr: f32,
        dg: f32,
        db: f32,
        da: f32,
        x1: f32,
        y1: f32,
        ux: f32,
        uy: f32,
    },
}

impl Paint {
    fn resolve(fill: Fill, ctm: Affine) -> Self {
        match fill {
            Fill::Colour(c) => Paint::Solid(Rgba::from_colour(c)),
            Fill::Gradient(g) => {
                let c1 = Rgba::from_colour(g.c1);
                if g.c1 == g.c2 {
                    return Paint::Solid(c1);
                }
                let (x1, y1) = ctm.apply(g.x1, g.y1);
                let (x2, y2) = ctm.apply(g.x2, g.y2);
                let (dx, dy) = (x2 - x1, y2 - y1);
                let len2 = dx * dx + dy * dy;
                if len2 <= 1e-10 {
                    return Paint::Solid(c1);
                }
                let c2 = Rgba::from_colour(g.c2);
                Paint::Linear {
                    c1,
                    dr: c2.r - c1.r,
                    dg: c2.g - c1.g,
                    db: c2.b - c1.b,
                    da: c2.a - c1.a,
                    x1,
                    y1,
                    ux: dx / len2,
                    uy: dy / len2,
                }
            }
        }
    }

    /// Colour along a scanline when the gradient is constant in `x` (`Solid` or vertical `Linear`).
    #[inline]
    fn row_constant(&self, py: f32) -> Option<Rgba> {
        match *self {
            Paint::Solid(c) => Some(c),
            Paint::Linear { c1, dr, dg, db, da, y1, ux, uy, .. } if ux.abs() < 1e-7 => {
                let t = ((py - y1) * uy).clamp(0.0, 1.0);
                Some(Rgba { r: c1.r + dr * t, g: c1.g + dg * t, b: c1.b + db * t, a: c1.a + da * t })
            }
            _ => None,
        }
    }

    #[inline]
    fn at(&self, px: f32, py: f32) -> Rgba {
        match *self {
            Paint::Solid(c) => c,
            Paint::Linear { c1, dr, dg, db, da, x1, y1, ux, uy } => {
                let t = ((px - x1) * ux + (py - y1) * uy).clamp(0.0, 1.0);
                Rgba { r: c1.r + dr * t, g: c1.g + dg * t, b: c1.b + db * t, a: c1.a + da * t }
            }
        }
    }
}

/// Source-over blend into an opaque main-canvas pixel (`0xffRRGGBB` or `0x00RRGGBB`).
#[inline]
fn blend_opaque(dst: &mut u32, src: Rgba, cov: f32) {
    let a = src.a * cov;
    if a <= 0.0 {
        return;
    }
    if a >= 0.9995 {
        *dst = src.to_opaque_u32();
        return;
    }
    let inv = 1.0 - a;
    let d = *dst;
    let r = (((d >> 16) & 255) as f32 * inv + src.r * a + 0.5) as u32;
    let g = (((d >> 8) & 255) as f32 * inv + src.g * a + 0.5) as u32;
    let b = ((d & 255) as f32 * inv + src.b * a + 0.5) as u32;
    *dst = 0xff00_0000 | (r.min(255) << 16) | (g.min(255) << 8) | b.min(255);
}

/// Premultiplied Porter-Duff Source-Over into a transparency-layer pixel (`0xAARRGGBB`, premultiplied).
#[inline]
fn blend_premul(dst: &mut u32, src: Rgba, cov: f32) {
    let a = src.a * cov;
    if a <= 0.0 {
        return;
    }
    if a >= 0.9995 {
        *dst = src.to_opaque_u32();
        return;
    }
    let inv = 1.0 - a;
    let d = *dst;
    let da = (d >> 24) as f32;
    let dr = ((d >> 16) & 255) as f32;
    let dg = ((d >> 8) & 255) as f32;
    let db = (d & 255) as f32;
    let oa = (a * 255.0 + da * inv + 0.5) as u32;
    let or = (src.r * a + dr * inv + 0.5) as u32;
    let og = (src.g * a + dg * inv + 0.5) as u32;
    let ob = (src.b * a + db * inv + 0.5) as u32;
    *dst = (oa.min(255) << 24) | (or.min(255) << 16) | (og.min(255) << 8) | ob.min(255);
}

/// Active raster target: either the opaque main canvas or the top premultiplied transparency layer.
struct Target<'a> {
    pixels: &'a mut [u32],
    width: usize,
    height: usize,
    ox: usize,
    oy: usize,
    premul: bool,
}

impl Target<'_> {
    #[inline]
    fn blend_at(&mut self, x: usize, y: usize, src: Rgba, cov: f32) {
        let lx = x.wrapping_sub(self.ox);
        let ly = y.wrapping_sub(self.oy);
        if lx < self.width && ly < self.height {
            let dst = &mut self.pixels[ly * self.width + lx];
            if self.premul {
                blend_premul(dst, src, cov);
            } else {
                blend_opaque(dst, src, cov);
            }
        }
    }

    /// Blends a horizontal run `[x0..x1)` on scanline `y` with uniform colour `src` and coverage `cov`.
    #[inline]
    fn blend_span_solid(&mut self, x0: usize, x1: usize, y: usize, src: Rgba, cov: f32) {
        if x1 <= x0 || y < self.oy || y >= self.oy + self.height {
            return;
        }
        let lx0 = x0.saturating_sub(self.ox);
        let lx1 = x1.saturating_sub(self.ox).min(self.width);
        if lx1 <= lx0 {
            return;
        }
        let a = src.a * cov;
        if a <= 0.0 {
            return;
        }
        let row = &mut self.pixels[(y - self.oy) * self.width + lx0..(y - self.oy) * self.width + lx1];
        if a >= 0.9995 {
            row.fill(src.to_opaque_u32());
            return;
        }
        let inv = 1.0 - a;
        let (sr, sg, sb) = (src.r * a, src.g * a, src.b * a);
        if self.premul {
            let sa = a * 255.0;
            for dst in row.iter_mut() {
                let d = *dst;
                let oa = (sa + (d >> 24) as f32 * inv + 0.5) as u32;
                let or = (sr + ((d >> 16) & 255) as f32 * inv + 0.5) as u32;
                let og = (sg + ((d >> 8) & 255) as f32 * inv + 0.5) as u32;
                let ob = (sb + (d & 255) as f32 * inv + 0.5) as u32;
                *dst = (oa.min(255) << 24) | (or.min(255) << 16) | (og.min(255) << 8) | ob.min(255);
            }
        } else {
            for dst in row.iter_mut() {
                let d = *dst;
                let r = (((d >> 16) & 255) as f32 * inv + sr + 0.5) as u32;
                let g = (((d >> 8) & 255) as f32 * inv + sg + 0.5) as u32;
                let b = ((d & 255) as f32 * inv + sb + 0.5) as u32;
                *dst = 0xff00_0000 | (r.min(255) << 16) | (g.min(255) << 8) | b.min(255);
            }
        }
    }
}

// ---- signed distance helpers -----------------------------------------------------------------------

#[inline]
fn sd_round(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    let (ox, oy) = (qx.max(0.0), qy.max(0.0));
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

/// Signed distance to an axis-aligned ellipse; exact for circles (`a == b`), first-order Euclidean otherwise.
#[inline]
fn sd_ellipse(px: f32, py: f32, cx: f32, cy: f32, a: f32, b: f32) -> f32 {
    let (dx, dy) = (px - cx, py - cy);
    if (a - b).abs() < 1e-4 {
        return dx.hypot(dy) - a;
    }
    let (nx, ny) = (dx / a.max(1e-4), dy / b.max(1e-4));
    let k0 = nx.hypot(ny);
    if k0 < 1e-6 {
        return -a.min(b);
    }
    let k1 = (nx / a.max(1e-4)).hypot(ny / b.max(1e-4));
    k0 * (k0 - 1.0) / k1
}

/// Exact 1D pixel-interval coverage of a stroke of half-width `hw` at signed distance `d` from centreline.
#[inline]
fn stroke_cov(d: f32, hw: f32) -> f32 {
    ((d + 0.5).min(hw) - (d - 0.5).max(-hw)).clamp(0.0, 1.0)
}

/// Coverage of a positive distance `d >= 0` from a capsule centreline of half-width `hw`.
#[inline]
fn capsule_cov(d: f32, hw: f32) -> f32 {
    if hw >= 0.5 {
        (hw + 0.5 - d).clamp(0.0, 1.0)
    } else {
        (hw + 0.5 - d).clamp(0.0, 2.0 * hw)
    }
}

// ---- reusable scratch buffers ----------------------------------------------------------------------

#[derive(Default)]
struct Scratch {
    /// Analytic scanline rasteriser buffers for one row.
    area: Vec<f32>,
    delta: Vec<f32>,
    edges: Vec<Edge>,
    /// Union coverage buffer for stroked paths (1 byte per device pixel, cleared sparsely per span).
    stroke_cov: Vec<u8>,
    stroke_min: Vec<usize>,
    stroke_max: Vec<usize>,
}

#[derive(Clone, Copy)]
struct Edge {
    y0: f32,
    y1: f32,
    x0: f32,
    inv_slope: f32, // (x1 - x0) / (y1 - y0)
    dir: f32,       // +1.0 or -1.0
}

// ---- Canvas ----------------------------------------------------------------------------------------

/// Software-rasterised offscreen sRGB bitmap (`0xAARRGGBB`, top row first).
pub struct Canvas {
    pixels: Vec<u32>,
    pub width: usize,
    pub height: usize,
    glyphs: GlyphCache,
    scratch: Scratch,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        Canvas {
            pixels: vec![0u32; w * h],
            width: w,
            height: h,
            glyphs: GlyphCache::default(),
            scratch: Scratch::default(),
        }
    }

    /// Premultiplied `0xAARRGGBB`, top row first.
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    /// The editor's whole picture is opaque, so the frame is the pixels without the alpha byte.
    pub fn opaque_pixels(&mut self) -> &[u32] {
        for p in self.pixels.iter_mut() {
            *p &= 0x00ff_ffff;
        }
        &self.pixels
    }

    /// The pixels of `r` (device pixels), row by row.
    pub fn copy_out(&self, r: IRect) -> Vec<u32> {
        let mut out = Vec::with_capacity((r.w * r.h).max(0) as usize);
        for y in r.y.max(0)..r.bottom().min(self.height as i32) {
            let row = y as usize * self.width;
            out.extend_from_slice(&self.pixels[row + r.x.max(0) as usize..row + r.right().min(self.width as i32) as usize]);
        }
        out
    }

    /// Puts back what `copy_out` took from `r`, opaque.
    pub fn copy_in(&mut self, r: IRect, px: &[u32]) {
        let w = (r.right().min(self.width as i32) - r.x.max(0)).max(0) as usize;
        for (i, y) in (r.y.max(0)..r.bottom().min(self.height as i32)).enumerate() {
            let row = y as usize * self.width + r.x.max(0) as usize;
            for (d, s) in self.pixels[row..row + w].iter_mut().zip(&px[i * w..(i + 1) * w]) {
                *d = *s | 0xff00_0000;
            }
        }
    }

    /// A `Graphics` drawing at `scale` device pixels per unit.
    pub fn graphics(&mut self, scale: f32) -> Graphics<'_> {
        self.pixels.fill(0);
        let clip = vec![ClipRect { x0: 0.0, y0: 0.0, x1: self.width as f32, y1: self.height as f32 }];
        let mut g = Graphics::new(self, clip);
        g.add_transform(Affine::scale(scale));
        g
    }

    /// The same, repainting only inside `rects` (device pixels, origin top left) and keeping every
    /// other pixel of the last frame.
    pub fn graphics_within(&mut self, scale: f32, rects: &[IRect]) -> Graphics<'_> {
        let clip = disjoint_clips(rects, self.width, self.height);
        let mut g = Graphics::new(self, clip);
        g.add_transform(Affine::scale(scale));
        g
    }
}

// ---- Graphics --------------------------------------------------------------------------------------

#[derive(Clone)]
struct SavedState {
    ctm: Affine,
    clips: Vec<ClipRect>,
    fill: Fill,
    font: Font,
}

struct Layer {
    ox: usize,
    oy: usize,
    width: usize,
    height: usize,
    opacity: f32,
    pixels: Vec<u32>,
}

/// Immediate-mode software `Graphics` matching the macOS CoreGraphics backend's API.
pub struct Graphics<'a> {
    canvas: &'a mut Canvas,
    ctm: Affine,
    clips: Vec<ClipRect>,
    fill: Fill,
    font: Font,
    stack: Vec<SavedState>,
    layers: Vec<Layer>,
}

impl<'a> Graphics<'a> {
    fn new(canvas: &'a mut Canvas, clips: Vec<ClipRect>) -> Self {
        Graphics {
            canvas,
            ctm: Affine::IDENTITY,
            clips,
            fill: Fill::Colour(Colour(0xff00_0000)),
            font: Font::new(15.0, false),
            stack: Vec::new(),
            layers: Vec::new(),
        }
    }

    /// Average isotropic scale factor of the current transform.
    #[inline]
    fn scale_xy(&self) -> (f32, f32) {
        (self.ctm.m00.hypot(self.ctm.m10), self.ctm.m01.hypot(self.ctm.m11))
    }

    #[inline]
    fn is_axis_aligned(&self) -> bool {
        self.ctm.m01 == 0.0 && self.ctm.m10 == 0.0 && self.ctm.m00 >= 0.0 && self.ctm.m11 >= 0.0
    }

    /// Active raster target (the top transparency layer if one is open, else the main canvas).
    fn target(&mut self) -> Target<'_> {
        if let Some(layer) = self.layers.last_mut() {
            Target {
                pixels: &mut layer.pixels,
                width: layer.width,
                height: layer.height,
                ox: layer.ox,
                oy: layer.oy,
                premul: true,
            }
        } else {
            Target {
                pixels: &mut self.canvas.pixels,
                width: self.canvas.width,
                height: self.canvas.height,
                ox: 0,
                oy: 0,
                premul: false,
            }
        }
    }

    pub fn add_transform(&mut self, t: Affine) {
        self.ctm = t.followed_by(self.ctm);
    }

    pub fn set_origin(&mut self, x: i32, y: i32) {
        self.ctm = Affine::translation(x as f32, y as f32).followed_by(self.ctm);
    }

    fn rect_to_device(&self, r: Rect) -> ClipRect {
        if self.is_axis_aligned() {
            let (x0, y0) = self.ctm.apply(r.x, r.y);
            let (x1, y1) = self.ctm.apply(r.right(), r.bottom());
            ClipRect { x0, y0, x1, y1 }
        } else {
            let pts = [
                self.ctm.apply(r.x, r.y),
                self.ctm.apply(r.right(), r.y),
                self.ctm.apply(r.right(), r.bottom()),
                self.ctm.apply(r.x, r.bottom()),
            ];
            let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
            for (x, y) in pts {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
            ClipRect { x0, y0, x1, y1 }
        }
    }

    pub fn reduce_clip_region(&mut self, r: IRect) {
        let dev = self.rect_to_device(r.to_float());
        let mut next = Vec::with_capacity(self.clips.len());
        for &c in &self.clips {
            if let Some(inter) = c.intersect(dev) {
                next.push(inter);
            }
        }
        self.clips = next;
    }

    pub fn clip_intersects(&self, r: IRect) -> bool {
        if self.clips.is_empty() || r.w <= 0 || r.h <= 0 {
            return false;
        }
        let dev = self.rect_to_device(r.to_float());
        self.clips.iter().any(|c| c.intersect(dev).is_some())
    }

    pub fn save_state(&mut self) {
        self.stack.push(SavedState {
            ctm: self.ctm,
            clips: self.clips.clone(),
            fill: self.fill,
            font: self.font,
        });
    }

    pub fn restore_state(&mut self) {
        if let Some(s) = self.stack.pop() {
            self.ctm = s.ctm;
            self.clips = s.clips;
            self.fill = s.fill;
            self.font = s.font;
        }
    }

    pub fn begin_transparency_layer(&mut self, opacity: f32) {
        self.save_state();
        let (pw, ph, pox, poy) = if let Some(top) = self.layers.last() {
            (top.width, top.height, top.ox, top.oy)
        } else {
            (self.canvas.width, self.canvas.height, 0, 0)
        };
        let (mut x0, mut y0, mut x1, mut y1) = (pox + pw, poy + ph, pox, poy);
        for c in &self.clips {
            let (cx0, cy0, cx1, cy1) = c.int_bounds(self.canvas.width, self.canvas.height);
            x0 = x0.min(cx0.max(pox));
            y0 = y0.min(cy0.max(poy));
            x1 = x1.max(cx1.min(pox + pw));
            y1 = y1.max(cy1.min(poy + ph));
        }
        let (lw, lh) = if x1 > x0 && y1 > y0 { (x1 - x0, y1 - y0) } else { (0, 0) };
        self.layers.push(Layer {
            ox: x0,
            oy: y0,
            width: lw,
            height: lh,
            opacity: opacity.clamp(0.0, 1.0),
            pixels: vec![0u32; lw * lh],
        });
    }

    pub fn end_transparency_layer(&mut self) {
        if let Some(layer) = self.layers.pop()
            && layer.width > 0
            && layer.height > 0
            && layer.opacity > 0.0
        {
            let op = layer.opacity;
            let target = self.target();
            for ly in 0..layer.height {
                let py = layer.oy + ly;
                if py < target.oy || py >= target.oy + target.height {
                    continue;
                }
                let src_row = &layer.pixels[ly * layer.width..(ly + 1) * layer.width];
                let dst_base = (py - target.oy) * target.width;
                for (lx, &sp) in src_row.iter().enumerate() {
                    if sp == 0 {
                        continue;
                    }
                    let px = layer.ox + lx;
                    if px < target.ox || px >= target.ox + target.width {
                        continue;
                    }
                    let sa = (sp >> 24) as f32 / 255.0 * op;
                    let sr = ((sp >> 16) & 255) as f32 * op;
                    let sg = ((sp >> 8) & 255) as f32 * op;
                    let sb = (sp & 255) as f32 * op;
                    let inv = 1.0 - sa;
                    let dst = &mut target.pixels[dst_base + (px - target.ox)];
                    let d = *dst;
                    if target.premul {
                        let oa = (sa * 255.0 + (d >> 24) as f32 * inv + 0.5) as u32;
                        let or = (sr + ((d >> 16) & 255) as f32 * inv + 0.5) as u32;
                        let og = (sg + ((d >> 8) & 255) as f32 * inv + 0.5) as u32;
                        let ob = (sb + (d & 255) as f32 * inv + 0.5) as u32;
                        *dst = (oa.min(255) << 24) | (or.min(255) << 16) | (og.min(255) << 8) | ob.min(255);
                    } else {
                        let r = (sr + ((d >> 16) & 255) as f32 * inv + 0.5) as u32;
                        let g = (sg + ((d >> 8) & 255) as f32 * inv + 0.5) as u32;
                        let b = (sb + (d & 255) as f32 * inv + 0.5) as u32;
                        *dst = 0xff00_0000 | (r.min(255) << 16) | (g.min(255) << 8) | b.min(255);
                    }
                }
            }
        }
        self.restore_state();
    }

    pub fn set_colour(&mut self, c: Colour) {
        self.fill = Fill::Colour(c);
    }

    pub fn set_gradient_fill(&mut self, g: Gradient) {
        self.fill = Fill::Gradient(g);
    }

    pub fn set_font(&mut self, f: Font) {
        self.font = f;
    }

    // ---- rectangles & lines ----

    pub fn fill_rect(&mut self, r: Rect) {
        if r.w <= 0.0 || r.h <= 0.0 || self.clips.is_empty() {
            return;
        }
        if !self.is_axis_aligned() {
            let mut p = Path::new();
            p.start_new_sub_path(r.x, r.y);
            p.line_to(r.right(), r.y);
            p.line_to(r.right(), r.bottom());
            p.line_to(r.x, r.bottom());
            p.close_sub_path();
            self.fill_path(&p);
            return;
        }
        self.fill_device_rect(self.rect_to_device(r));
    }

    pub fn fill_all(&mut self, c: Colour) {
        self.save_state();
        self.set_colour(c);
        self.fill_rect(Rect::new(-1.0e5, -1.0e5, 2.0e5, 2.0e5));
        self.restore_state();
    }

    pub fn draw_horizontal_line(&mut self, y: i32, left: f32, right: f32) {
        if left < right {
            self.fill_rect(Rect::new(left, y as f32, right - left, 1.0));
        }
    }

    pub fn draw_vertical_line(&mut self, x: i32, top: f32, bottom: f32) {
        if top < bottom {
            self.fill_rect(Rect::new(x as f32, top, 1.0, bottom - top));
        }
    }

    pub fn draw_rect(&mut self, r: Rect, t: f32) {
        self.fill_rect(Rect::new(r.x, r.y, r.w, t));
        self.fill_rect(Rect::new(r.x, r.bottom() - t, r.w, t));
        self.fill_rect(Rect::new(r.x, r.y + t, t, r.h - 2.0 * t));
        self.fill_rect(Rect::new(r.right() - t, r.y + t, t, r.h - 2.0 * t));
    }

    pub fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32) {
        if thickness <= 0.0 || self.clips.is_empty() {
            return;
        }
        let (ax, ay) = self.ctm.apply(x1, y1);
        let (bx, by) = self.ctm.apply(x2, y2);
        let (dx, dy) = (bx - ax, by - ay);
        let len = dx.hypot(dy);
        if len <= 1e-6 {
            return;
        }
        let (sx, sy) = self.scale_xy();
        let hw = thickness * 0.5 * 0.5 * (sx + sy);
        // Fast path for horizontal or vertical lines.
        if dy.abs() < 1e-5 {
            let (lx, rx) = if ax < bx { (ax, bx) } else { (bx, ax) };
            self.fill_device_rect(ClipRect { x0: lx, y0: ay - hw, x1: rx, y1: ay + hw });
            return;
        }
        if dx.abs() < 1e-5 {
            let (ty, by_) = if ay < by { (ay, by) } else { (by, ay) };
            self.fill_device_rect(ClipRect { x0: ax - hw, y0: ty, x1: ax + hw, y1: by_ });
            return;
        }
        let (ux, uy) = (dx / len, dy / len);
        let pad = hw + 1.0;
        let bb = ClipRect {
            x0: ax.min(bx) - pad,
            y0: ay.min(by) - pad,
            x1: ax.max(bx) + pad,
            y1: ay.max(by) + pad,
        };
        let paint = Paint::resolve(self.fill, self.ctm);
        let clips = self.clips.clone();
        let (cw, ch) = (self.canvas.width, self.canvas.height);
        let (top_x, top_y, bot_x, bot_y) = if ay <= by { (ax, ay, bx, by) } else { (bx, by, ax, ay) };
        let inv_dy = 1.0 / (bot_y - top_y).max(1e-6);
        let mut target = self.target();
        for c in clips {
            let Some(b) = c.intersect(bb) else { continue };
            let (ix0, iy0, ix1, iy1) = b.int_bounds(cw, ch);
            for y in iy0..iy1 {
                let cy = c.cov_y(y);
                if cy <= 0.0 {
                    continue;
                }
                let py = y as f32 + 0.5;
                // Narrow horizontal range on this scanline around the line's x-intercept.
                let t0 = ((py - pad - top_y) * inv_dy).clamp(0.0, 1.0);
                let t1 = ((py + pad - top_y) * inv_dy).clamp(0.0, 1.0);
                let xa = top_x + (bot_x - top_x) * t0;
                let xb = top_x + (bot_x - top_x) * t1;
                let rx0 = ((xa.min(xb) - pad).floor().max(0.0) as usize).max(ix0);
                let rx1 = ((xa.max(xb) + pad).ceil().max(0.0) as usize).min(ix1);
                for x in rx0..rx1 {
                    let cx_clip = c.cov_x(x);
                    if cx_clip <= 0.0 {
                        continue;
                    }
                    let px = x as f32 + 0.5;
                    let (vx, vy) = (px - ax, py - ay);
                    let u = vx * ux + vy * uy;
                    let v = -vx * uy + vy * ux;
                    let cu = ((u + 0.5).min(len) - (u - 0.5).max(0.0)).clamp(0.0, 1.0);
                    let cv = stroke_cov(v, hw);
                    let cov = cu * cv * cx_clip * cy;
                    if cov > 0.0 {
                        target.blend_at(x, y, paint.at(px, py), cov);
                    }
                }
            }
        }
    }

    fn fill_device_rect(&mut self, dev: ClipRect) {
        let paint = Paint::resolve(self.fill, self.ctm);
        let clips = self.clips.clone();
        let (cw, ch) = (self.canvas.width, self.canvas.height);
        let mut target = self.target();
        for c in clips {
            let Some(b) = c.intersect(dev) else { continue };
            let (ix0, iy0, ix1, iy1) = b.int_bounds(cw, ch);
            let full_x0 = (b.x0.ceil() as usize).clamp(ix0, ix1);
            let full_x1 = (b.x1.floor() as usize).clamp(full_x0, ix1);
            for y in iy0..iy1 {
                let cy = b.cov_y(y);
                if cy <= 0.0 {
                    continue;
                }
                let py = y as f32 + 0.5;
                if let Some(col) = paint.row_constant(py) {
                    for x in ix0..full_x0 {
                        let cov = b.cov_x(x) * cy;
                        if cov > 0.0 {
                            target.blend_at(x, y, col, cov);
                        }
                    }
                    if full_x0 < full_x1 {
                        target.blend_span_solid(full_x0, full_x1, y, col, cy);
                    }
                    for x in full_x1..ix1 {
                        let cov = b.cov_x(x) * cy;
                        if cov > 0.0 {
                            target.blend_at(x, y, col, cov);
                        }
                    }
                } else {
                    for x in ix0..ix1 {
                        let cov = b.cov_x(x) * cy;
                        if cov > 0.0 {
                            target.blend_at(x, y, paint.at(x as f32 + 0.5, py), cov);
                        }
                    }
                }
            }
        }
    }

    // ---- rounded rectangles & ellipses ----

    pub fn fill_rounded_rectangle(&mut self, r: Rect, corner: f32) {
        if r.w <= 0.0 || r.h <= 0.0 || self.clips.is_empty() {
            return;
        }
        let dev = self.rect_to_device(r);
        let (hx, hy) = ((dev.x1 - dev.x0) * 0.5, (dev.y1 - dev.y0) * 0.5);
        let (cx, cy) = (dev.x0 + hx, dev.y0 + hy);
        let (sx, sy) = self.scale_xy();
        let rad = (corner * 0.5 * (sx + sy)).clamp(0.0, hx.min(hy));
        if rad <= 0.05 {
            self.fill_device_rect(dev);
            return;
        }
        let paint = Paint::resolve(self.fill, self.ctm);
        let clips = self.clips.clone();
        let (cw, ch) = (self.canvas.width, self.canvas.height);
        let bb = ClipRect { x0: dev.x0 - 1.0, y0: dev.y0 - 1.0, x1: dev.x1 + 1.0, y1: dev.y1 + 1.0 };
        // Flat interior span where coverage is guaranteed 1.0 (skips per-pixel sqrt on large panels).
        let flat_y0 = (dev.y0 + rad + 1.0).ceil() as usize;
        let flat_y1 = (dev.y1 - rad - 1.0).floor().max(0.0) as usize;
        let flat_x0 = (dev.x0 + 1.0).ceil() as usize;
        let flat_x1 = (dev.x1 - 1.0).floor().max(0.0) as usize;
        let mut target = self.target();
        for c in clips {
            let Some(b) = c.intersect(bb) else { continue };
            let (ix0, iy0, ix1, iy1) = b.int_bounds(cw, ch);
            let clip_fx0 = (c.x0.ceil() as usize).clamp(ix0, ix1);
            let clip_fx1 = (c.x1.floor() as usize).clamp(clip_fx0, ix1);
            for y in iy0..iy1 {
                let cy_clip = c.cov_y(y);
                if cy_clip <= 0.0 {
                    continue;
                }
                let py = y as f32 + 0.5;
                let row_col = paint.row_constant(py);
                let in_flat_y = y >= flat_y0 && y < flat_y1;
                if in_flat_y {
                    let fx0 = flat_x0.max(clip_fx0).min(ix1);
                    let fx1 = flat_x1.min(clip_fx1).max(fx0);
                    for x in ix0..fx0 {
                        let cov = (0.5 - sd_round(x as f32 + 0.5, py, cx, cy, hx, hy, rad)).clamp(0.0, 1.0) * c.cov_x(x) * cy_clip;
                        if cov > 0.0 {
                            target.blend_at(x, y, row_col.unwrap_or_else(|| paint.at(x as f32 + 0.5, py)), cov);
                        }
                    }
                    if fx0 < fx1 {
                        if let Some(col) = row_col {
                            target.blend_span_solid(fx0, fx1, y, col, cy_clip);
                        } else {
                            for x in fx0..fx1 {
                                target.blend_at(x, y, paint.at(x as f32 + 0.5, py), cy_clip);
                            }
                        }
                    }
                    for x in fx1..ix1 {
                        let cov = (0.5 - sd_round(x as f32 + 0.5, py, cx, cy, hx, hy, rad)).clamp(0.0, 1.0) * c.cov_x(x) * cy_clip;
                        if cov > 0.0 {
                            target.blend_at(x, y, row_col.unwrap_or_else(|| paint.at(x as f32 + 0.5, py)), cov);
                        }
                    }
                } else {
                    for x in ix0..ix1 {
                        let cov = (0.5 - sd_round(x as f32 + 0.5, py, cx, cy, hx, hy, rad)).clamp(0.0, 1.0) * c.cov_x(x) * cy_clip;
                        if cov > 0.0 {
                            target.blend_at(x, y, row_col.unwrap_or_else(|| paint.at(x as f32 + 0.5, py)), cov);
                        }
                    }
                }
            }
        }
    }

    pub fn draw_rounded_rectangle(&mut self, r: Rect, corner: f32, thickness: f32) {
        if r.w <= 0.0 || r.h <= 0.0 || thickness <= 0.0 || self.clips.is_empty() {
            return;
        }
        let dev = self.rect_to_device(r);
        let (hx, hy) = ((dev.x1 - dev.x0) * 0.5, (dev.y1 - dev.y0) * 0.5);
        let (cx, cy) = (dev.x0 + hx, dev.y0 + hy);
        let (sx, sy) = self.scale_xy();
        let sc = 0.5 * (sx + sy);
        let rad = (corner * sc).clamp(0.0, hx.min(hy));
        let hw = thickness * 0.5 * sc;
        let pad = hw + 1.0;
        let bb = ClipRect { x0: dev.x0 - pad, y0: dev.y0 - pad, x1: dev.x1 + pad, y1: dev.y1 + pad };
        let paint = Paint::resolve(self.fill, self.ctm);
        let clips = self.clips.clone();
        let (cw, ch) = (self.canvas.width, self.canvas.height);
        // Hollow interior: skip rows/cols well inside the stroke so large frames stay O(perimeter).
        let hole_y0 = (dev.y0 + pad).ceil() as usize;
        let hole_y1 = (dev.y1 - pad).floor().max(0.0) as usize;
        let hole_x0 = (dev.x0 + pad).ceil() as usize;
        let hole_x1 = (dev.x1 - pad).floor().max(0.0) as usize;
        let mut target = self.target();
        for c in clips {
            let Some(b) = c.intersect(bb) else { continue };
            let (ix0, iy0, ix1, iy1) = b.int_bounds(cw, ch);
            for y in iy0..iy1 {
                let cy_clip = c.cov_y(y);
                if cy_clip <= 0.0 {
                    continue;
                }
                let py = y as f32 + 0.5;
                let row_col = paint.row_constant(py);
                let has_hole = y >= hole_y0 && y < hole_y1 && hole_x0 < hole_x1;
                if has_hole {
                    let lx1 = hole_x0.min(ix1);
                    let rx0 = hole_x1.max(ix0);
                    for x in ix0..lx1 {
                        let d = sd_round(x as f32 + 0.5, py, cx, cy, hx, hy, rad);
                        let cov = stroke_cov(d, hw) * c.cov_x(x) * cy_clip;
                        if cov > 0.0 {
                            target.blend_at(x, y, row_col.unwrap_or_else(|| paint.at(x as f32 + 0.5, py)), cov);
                        }
                    }
                    for x in rx0..ix1 {
                        let d = sd_round(x as f32 + 0.5, py, cx, cy, hx, hy, rad);
                        let cov = stroke_cov(d, hw) * c.cov_x(x) * cy_clip;
                        if cov > 0.0 {
                            target.blend_at(x, y, row_col.unwrap_or_else(|| paint.at(x as f32 + 0.5, py)), cov);
                        }
                    }
                } else {
                    for x in ix0..ix1 {
                        let d = sd_round(x as f32 + 0.5, py, cx, cy, hx, hy, rad);
                        let cov = stroke_cov(d, hw) * c.cov_x(x) * cy_clip;
                        if cov > 0.0 {
                            target.blend_at(x, y, row_col.unwrap_or_else(|| paint.at(x as f32 + 0.5, py)), cov);
                        }
                    }
                }
            }
        }
    }

    pub fn fill_ellipse(&mut self, r: Rect) {
        if r.w <= 0.0 || r.h <= 0.0 || self.clips.is_empty() {
            return;
        }
        let dev = self.rect_to_device(r);
        let (a, b_rad) = ((dev.x1 - dev.x0) * 0.5, (dev.y1 - dev.y0) * 0.5);
        let (cx, cy) = (dev.x0 + a, dev.y0 + b_rad);
        let bb = ClipRect { x0: dev.x0 - 1.0, y0: dev.y0 - 1.0, x1: dev.x1 + 1.0, y1: dev.y1 + 1.0 };
        let paint = Paint::resolve(self.fill, self.ctm);
        let clips = self.clips.clone();
        let (cw, ch) = (self.canvas.width, self.canvas.height);
        let mut target = self.target();
        for c in clips {
            let Some(cb) = c.intersect(bb) else { continue };
            let (ix0, iy0, ix1, iy1) = cb.int_bounds(cw, ch);
            for y in iy0..iy1 {
                let cy_clip = c.cov_y(y);
                if cy_clip <= 0.0 {
                    continue;
                }
                let py = y as f32 + 0.5;
                let row_col = paint.row_constant(py);
                for x in ix0..ix1 {
                    let px = x as f32 + 0.5;
                    let cov = (0.5 - sd_ellipse(px, py, cx, cy, a, b_rad)).clamp(0.0, 1.0) * c.cov_x(x) * cy_clip;
                    if cov > 0.0 {
                        target.blend_at(x, y, row_col.unwrap_or_else(|| paint.at(px, py)), cov);
                    }
                }
            }
        }
    }

    pub fn draw_ellipse(&mut self, r: Rect, thickness: f32) {
        if r.w <= 0.0 || r.h <= 0.0 || thickness <= 0.0 || self.clips.is_empty() {
            return;
        }
        let dev = self.rect_to_device(r);
        let (a, b_rad) = ((dev.x1 - dev.x0) * 0.5, (dev.y1 - dev.y0) * 0.5);
        let (cx, cy) = (dev.x0 + a, dev.y0 + b_rad);
        let (sx, sy) = self.scale_xy();
        let hw = thickness * 0.5 * 0.5 * (sx + sy);
        let pad = hw + 1.0;
        let bb = ClipRect { x0: dev.x0 - pad, y0: dev.y0 - pad, x1: dev.x1 + pad, y1: dev.y1 + pad };
        let paint = Paint::resolve(self.fill, self.ctm);
        let clips = self.clips.clone();
        let (cw, ch) = (self.canvas.width, self.canvas.height);
        let mut target = self.target();
        for c in clips {
            let Some(cb) = c.intersect(bb) else { continue };
            let (ix0, iy0, ix1, iy1) = cb.int_bounds(cw, ch);
            for y in iy0..iy1 {
                let cy_clip = c.cov_y(y);
                if cy_clip <= 0.0 {
                    continue;
                }
                let py = y as f32 + 0.5;
                let row_col = paint.row_constant(py);
                for x in ix0..ix1 {
                    let px = x as f32 + 0.5;
                    let cov = stroke_cov(sd_ellipse(px, py, cx, cy, a, b_rad), hw) * c.cov_x(x) * cy_clip;
                    if cov > 0.0 {
                        target.blend_at(x, y, row_col.unwrap_or_else(|| paint.at(px, py)), cov);
                    }
                }
            }
        }
    }

    // ---- paths (analytic scanline fill + scanline-narrowed union stroke) ----

    pub fn fill_path(&mut self, path: &Path) {
        self.fill_path_transformed(path, Affine::IDENTITY);
    }

    pub fn fill_path_transformed(&mut self, path: &Path, t: Affine) {
        if path.is_empty() || self.clips.is_empty() {
            return;
        }
        let xf = t.followed_by(self.ctm);
        let paint = Paint::resolve(self.fill, self.ctm);
        let clips = self.clips.clone();
        let (cw, ch) = (self.canvas.width, self.canvas.height);

        // Collect directed non-horizontal edges in device pixels.
        let mut edges = std::mem::take(&mut self.canvas.scratch.edges);
        edges.clear();
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        let mut push_edge = |a: (f32, f32), b: (f32, f32)| {
            min_x = min_x.min(a.0).min(b.0);
            max_x = max_x.max(a.0).max(b.0);
            min_y = min_y.min(a.1).min(b.1);
            max_y = max_y.max(a.1).max(b.1);
            let dy = b.1 - a.1;
            if dy.abs() < 1e-6 {
                return;
            }
            if dy > 0.0 {
                edges.push(Edge { y0: a.1, y1: b.1, x0: a.0, inv_slope: (b.0 - a.0) / dy, dir: 1.0 });
            } else {
                edges.push(Edge { y0: b.1, y1: a.1, x0: b.0, inv_slope: (a.0 - b.0) / -dy, dir: -1.0 });
            }
        };
        let mut start: Option<(f32, f32)> = None;
        let mut cur: Option<(f32, f32)> = None;
        for &el in &path.els {
            match el {
                El::Move(x, y) => {
                    if let (Some(s), Some(c)) = (start, cur)
                        && (c.0 != s.0 || c.1 != s.1)
                    {
                        push_edge(c, s);
                    }
                    let p = xf.apply(x, y);
                    start = Some(p);
                    cur = Some(p);
                }
                El::Line(x, y) => {
                    let p = xf.apply(x, y);
                    if let Some(c) = cur {
                        push_edge(c, p);
                    } else {
                        start = Some(p);
                    }
                    cur = Some(p);
                }
                El::Close => {
                    if let (Some(s), Some(c)) = (start, cur) {
                        push_edge(c, s);
                        cur = Some(s);
                    }
                }
            }
        }
        if let (Some(s), Some(c)) = (start, cur)
            && (c.0 != s.0 || c.1 != s.1)
        {
            push_edge(c, s);
        }
        if edges.is_empty() {
            self.canvas.scratch.edges = edges;
            return;
        }
        edges.sort_unstable_by(|a, b| a.y0.total_cmp(&b.y0));
        let bb = ClipRect { x0: min_x, y0: min_y, x1: max_x, y1: max_y };

        let mut area = std::mem::take(&mut self.canvas.scratch.area);
        let mut delta = std::mem::take(&mut self.canvas.scratch.delta);
        {
            let mut target = self.target();
            let mut active: Vec<Edge> = Vec::with_capacity(64);
            for c in clips {
                let Some(cb) = c.intersect(bb) else { continue };
                let (ix0, iy0, ix1, iy1) = cb.int_bounds(cw, ch);
                if ix1 <= ix0 || iy1 <= iy0 {
                    continue;
                }
                let row_w = ix1 - ix0;
                area.resize(row_w, 0.0);
                delta.resize(row_w + 1, 0.0);
                active.clear();
                let mut next_edge = 0usize;
                let iy0_f = iy0 as f32;
                while next_edge < edges.len() && edges[next_edge].y0 < iy0_f {
                    if edges[next_edge].y1 > iy0_f {
                        active.push(edges[next_edge]);
                    }
                    next_edge += 1;
                }

                let ix0_f = ix0 as f32;
                let ix1_f = ix1 as f32;
                for y in iy0..iy1 {
                    let cy_clip = c.cov_y(y);
                    let yf = y as f32;
                    let y_next = yf + 1.0;
                    while next_edge < edges.len() && edges[next_edge].y0 < y_next {
                        if edges[next_edge].y1 > yf {
                            active.push(edges[next_edge]);
                        }
                        next_edge += 1;
                    }
                    active.retain(|e| e.y1 > yf);
                    if active.is_empty() || cy_clip <= 0.0 {
                        continue;
                    }
                    area[..row_w].fill(0.0);
                    delta[..row_w + 1].fill(0.0);
                    for e in &active {
                        let sy0 = e.y0.max(yf);
                        let sy1 = e.y1.min(y_next);
                        let dy = sy1 - sy0;
                        if dy <= 0.0 {
                            continue;
                        }
                        let sx0 = e.x0 + (sy0 - e.y0) * e.inv_slope;
                        let sx1 = e.x0 + (sy1 - e.y0) * e.inv_slope;
                        let (xa, xb) = if sx0 <= sx1 { (sx0, sx1) } else { (sx1, sx0) };
                        if xb <= ix0_f {
                            delta[0] += e.dir * dy;
                            continue;
                        }
                        if xa >= ix1_f {
                            continue;
                        }
                        let ca = xa.floor() as i32;
                        let cb_col = xb.floor() as i32;
                        if ca == cb_col {
                            let col = ca as usize - ix0;
                            let x_mid = 0.5 * (xa + xb) - ca as f32;
                            let ddy = e.dir * dy;
                            area[col] += (1.0 - x_mid) * ddy;
                            delta[col + 1] += ddy;
                        } else {
                            let inv_dx = 1.0 / (xb - xa);
                            // Portion entirely left of `ix0`: contributes full `dir * sub_dy` to `delta[0]`.
                            if xa < ix0_f {
                                let sub_dy = (ix0_f - xa) * inv_dx * dy;
                                delta[0] += e.dir * sub_dy;
                            }
                            let c_start = ca.max(ix0 as i32);
                            let c_end = cb_col.min(ix1 as i32 - 1);
                            for col_i in c_start..=c_end {
                                let left = xa.max(col_i as f32);
                                let right = xb.min((col_i + 1) as f32);
                                if right <= left {
                                    continue;
                                }
                                let sub_dy = (right - left) * inv_dx * dy;
                                let ddy = e.dir * sub_dy;
                                let x_mid = 0.5 * (left + right) - col_i as f32;
                                let idx = col_i as usize - ix0;
                                area[idx] += (1.0 - x_mid) * ddy;
                                delta[idx + 1] += ddy;
                            }
                        }
                    }

                    let py = yf + 0.5;
                    let row_col = paint.row_constant(py);
                    let mut winding = 0.0f32;
                    let mut x = 0usize;
                    while x < row_w {
                        winding += delta[x];
                        let cov = (winding + area[x]).abs().min(1.0);
                        if cov <= 0.0 {
                            x += 1;
                            continue;
                        }
                        // Coalesce interior solid runs where coverage == 1.0 and clip x-coverage == 1.0.
                        if cov >= 0.9995
                            && let Some(col) = row_col
                            && c.cov_x(ix0 + x) >= 0.9995
                        {
                            let run_start = x;
                            x += 1;
                            while x < row_w {
                                let w_next = winding + delta[x];
                                if (w_next + area[x]).abs() < 0.9995 || c.cov_x(ix0 + x) < 0.9995 {
                                    break;
                                }
                                winding = w_next;
                                x += 1;
                            }
                            target.blend_span_solid(ix0 + run_start, ix0 + x, y, col, cy_clip);
                            continue;
                        }
                        let gx = ix0 + x;
                        let final_cov = cov * c.cov_x(gx) * cy_clip;
                        if final_cov > 0.0 {
                            target.blend_at(gx, y, row_col.unwrap_or_else(|| paint.at(gx as f32 + 0.5, py)), final_cov);
                        }
                        x += 1;
                    }
                }
            }
        }
        self.canvas.scratch.edges = edges;
        self.canvas.scratch.area = area;
        self.canvas.scratch.delta = delta;
    }

    pub fn stroke_path(&mut self, path: &Path, s: Stroke) {
        if path.is_empty() || s.width <= 0.0 || self.clips.is_empty() {
            return;
        }
        let (sx, sy) = self.scale_xy();
        let hw = s.width * 0.5 * 0.5 * (sx + sy);
        let pad = hw + 1.0;
        let paint = Paint::resolve(self.fill, self.ctm);
        let clips = self.clips.clone();
        let (cw, ch) = (self.canvas.width, self.canvas.height);

        // Extract device-space segments with endpoint cap flags.
        struct Seg {
            a: (f32, f32),
            b: (f32, f32),
            round_a: bool,
            round_b: bool,
        }
        let mut segs: Vec<Seg> = Vec::with_capacity(path.els.len());
        let mut sub_start: Option<(f32, f32)> = None;
        let mut cur: Option<(f32, f32)> = None;
        let mut sub_first_seg = 0usize;
        let finish_open = |segs: &mut Vec<Seg>, first_idx: usize, rounded: bool| {
            if !rounded && first_idx < segs.len() {
                segs[first_idx].round_a = false; // butt start cap
                if let Some(last) = segs.last_mut() {
                    last.round_b = false; // butt end cap
                }
            }
        };
        for &el in &path.els {
            match el {
                El::Move(x, y) => {
                    finish_open(&mut segs, sub_first_seg, s.rounded);
                    let p = self.ctm.apply(x, y);
                    sub_start = Some(p);
                    cur = Some(p);
                    sub_first_seg = segs.len();
                }
                El::Line(x, y) => {
                    let p = self.ctm.apply(x, y);
                    if let Some(c) = cur {
                        if (p.0 - c.0).hypot(p.1 - c.1) > 1e-5 {
                            segs.push(Seg { a: c, b: p, round_a: true, round_b: true });
                        }
                    } else {
                        sub_start = Some(p);
                    }
                    cur = Some(p);
                }
                El::Close => {
                    if let (Some(st), Some(c)) = (sub_start, cur) {
                        if (st.0 - c.0).hypot(st.1 - c.1) > 1e-5 {
                            segs.push(Seg { a: c, b: st, round_a: true, round_b: true });
                        }
                        cur = Some(st);
                    }
                    sub_first_seg = segs.len();
                }
            }
        }
        finish_open(&mut segs, sub_first_seg, s.rounded);
        if segs.is_empty() {
            return;
        }

        // Compute union bounds of active clips so we skip segments outside the clip.
        let (mut cx0, mut cy0, mut cx1, mut cy1) = (cw, ch, 0usize, 0usize);
        for c in &clips {
            let (ix0, iy0, ix1, iy1) = c.int_bounds(cw, ch);
            cx0 = cx0.min(ix0);
            cy0 = cy0.min(iy0);
            cx1 = cx1.max(ix1);
            cy1 = cy1.max(iy1);
        }
        if cx1 <= cx0 || cy1 <= cy0 {
            return;
        }

        // Lazily size the union coverage buffer (cleared sparsely during compositing).
        let mut cov_buf = std::mem::take(&mut self.canvas.scratch.stroke_cov);
        let mut row_min = std::mem::take(&mut self.canvas.scratch.stroke_min);
        let mut row_max = std::mem::take(&mut self.canvas.scratch.stroke_max);
        let needed = cw * ch;
        if cov_buf.len() < needed {
            cov_buf.resize(needed, 0);
        }
        if row_min.len() < ch {
            row_min.resize(ch, cw);
            row_max.resize(ch, 0);
        }

        let mut dirty_y0 = ch;
        let mut dirty_y1 = 0usize;

        for &Seg { a, b, round_a, round_b } in &segs {
            let sy0 = ((a.1.min(b.1) - pad).floor().max(0.0) as usize).max(cy0);
            let sy1 = ((a.1.max(b.1) + pad).ceil().max(0.0) as usize).min(cy1);
            if sy1 <= sy0 {
                continue;
            }
            let sx0_all = ((a.0.min(b.0) - pad).floor().max(0.0) as usize).max(cx0);
            let sx1_all = ((a.0.max(b.0) + pad).ceil().max(0.0) as usize).min(cx1);
            if sx1_all <= sx0_all {
                continue;
            }
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len2 = dx * dx + dy * dy;
            let len = len2.sqrt();
            let inv_len2 = 1.0 / len2;
            let inv_len = 1.0 / len;
            let (ux, uy) = (dx * inv_len, dy * inv_len);
            let (top_x, top_y, bot_x, bot_y) = if a.1 <= b.1 { (a.0, a.1, b.0, b.1) } else { (b.0, b.1, a.0, a.1) };
            let span_y = bot_y - top_y;
            let inv_span_y = if span_y > 1e-4 { 1.0 / span_y } else { 0.0 };

            dirty_y0 = dirty_y0.min(sy0);
            dirty_y1 = dirty_y1.max(sy1);

            for y in sy0..sy1 {
                let py = y as f32 + 0.5;
                let (rx0, rx1) = if inv_span_y > 0.0 {
                    let t0 = ((py - pad - top_y) * inv_span_y).clamp(0.0, 1.0);
                    let t1 = ((py + pad - top_y) * inv_span_y).clamp(0.0, 1.0);
                    let xa = top_x + (bot_x - top_x) * t0;
                    let xb = top_x + (bot_x - top_x) * t1;
                    (
                        ((xa.min(xb) - pad).floor().max(0.0) as usize).max(sx0_all),
                        ((xa.max(xb) + pad).ceil().max(0.0) as usize).min(sx1_all),
                    )
                } else {
                    (sx0_all, sx1_all)
                };
                if rx1 <= rx0 {
                    continue;
                }
                row_min[y] = row_min[y].min(rx0);
                row_max[y] = row_max[y].max(rx1);
                let row = &mut cov_buf[y * cw + rx0..y * cw + rx1];
                let wy = py - a.1;
                if round_a && round_b {
                    for (offset, cell) in row.iter_mut().enumerate() {
                        let wx = (rx0 + offset) as f32 + 0.5 - a.0;
                        let t = ((wx * dx + wy * dy) * inv_len2).clamp(0.0, 1.0);
                        let d = (wx - dx * t).hypot(wy - dy * t);
                        let cov = capsule_cov(d, hw);
                        if cov > 0.0 {
                            let q = (cov * 255.0 + 0.5) as u8;
                            if q > *cell {
                                *cell = q;
                            }
                        }
                    }
                } else {
                    for (offset, cell) in row.iter_mut().enumerate() {
                        let px = (rx0 + offset) as f32 + 0.5;
                        let wx = px - a.0;
                        let u = wx * ux + wy * uy;
                        let v = (-wx * uy + wy * ux).abs();
                        let cov = if u < 0.0 {
                            if round_a {
                                capsule_cov(wx.hypot(wy), hw)
                            } else {
                                (u + 0.5).clamp(0.0, 1.0) * stroke_cov(v, hw)
                            }
                        } else if u > len {
                            if round_b {
                                capsule_cov((px - b.0).hypot(py - b.1), hw)
                            } else {
                                (len + 0.5 - u).clamp(0.0, 1.0) * stroke_cov(v, hw)
                            }
                        } else {
                            let cu_a = if round_a { 1.0 } else { (u + 0.5).clamp(0.0, 1.0) };
                            let cu_b = if round_b { 1.0 } else { (len + 0.5 - u).clamp(0.0, 1.0) };
                            cu_a.min(cu_b) * stroke_cov(v, hw)
                        };
                        if cov > 0.0 {
                            let q = (cov * 255.0 + 0.5) as u8;
                            if q > *cell {
                                *cell = q;
                            }
                        }
                    }
                }
            }
        }

        // Composite touched spans against active clips and clear `cov_buf` on the fly.
        if dirty_y0 < dirty_y1 {
            let mut target = self.target();
            for y in dirty_y0..dirty_y1 {
                let (x0, x1) = (row_min[y], row_max[y]);
                if x1 <= x0 {
                    continue;
                }
                row_min[y] = cw;
                row_max[y] = 0;
                let py = y as f32 + 0.5;
                let row_col = paint.row_constant(py);
                let row = &mut cov_buf[y * cw + x0..y * cw + x1];
                if clips.len() == 1 {
                    let c = clips[0];
                    let cy_clip = c.cov_y(y);
                    if cy_clip > 0.0 {
                        for (offset, cell) in row.iter_mut().enumerate() {
                            let q = *cell;
                            if q != 0 {
                                *cell = 0;
                                let x = x0 + offset;
                                let cov = (q as f32 / 255.0) * c.cov_x(x) * cy_clip;
                                if cov > 0.0 {
                                    target.blend_at(x, y, row_col.unwrap_or_else(|| paint.at(x as f32 + 0.5, py)), cov);
                                }
                            }
                        }
                    } else {
                        row.fill(0);
                    }
                } else {
                    for (offset, cell) in row.iter_mut().enumerate() {
                        let q = *cell;
                        if q != 0 {
                            *cell = 0;
                            let x = x0 + offset;
                            let mut cc = 0.0f32;
                            for c in &clips {
                                cc += c.cov_x(x) * c.cov_y(y);
                            }
                            let cov = (q as f32 / 255.0) * cc.min(1.0);
                            if cov > 0.0 {
                                target.blend_at(x, y, row_col.unwrap_or_else(|| paint.at(x as f32 + 0.5, py)), cov);
                            }
                        }
                    }
                }
            }
        }

        self.canvas.scratch.stroke_cov = cov_buf;
        self.canvas.scratch.stroke_min = row_min;
        self.canvas.scratch.stroke_max = row_max;
    }

    // ---- text ----

    fn draw_glyphs(&mut self, glyphs: &[ShapedGlyph], xs: &[f32], font: Font, baseline: f32, origin: (f32, f32)) {
        let Fill::Colour(col) = self.fill else { return };
        if glyphs.is_empty() || self.clips.is_empty() {
            return;
        }
        let rgba = Rgba::from_colour(col);
        if rgba.a <= 0.0 {
            return;
        }
        let face = soft_face(font.bold);
        let (sx, sy) = self.scale_xy();
        let px_size = text::quantise(font_em(font) * sy);
        if px_size < 0.5 {
            return;
        }
        let hscale = font.hscale * (sx / sy.max(1e-6));
        let lut = gamma_lift_table();
        let src_luma = luma(col.red(), col.green(), col.blue());
        let clips = self.clips.clone();
        let (cw, ch) = (self.canvas.width, self.canvas.height);

        // Build per-glyph placements first so we don't borrow `canvas.glyphs` and `canvas.pixels` together.
        let mut placements: Vec<(char, f32, f32)> = Vec::with_capacity(glyphs.len());
        for (g, &x) in glyphs.iter().zip(xs) {
            if !g.whitespace {
                let (dx, dy) = self.ctm.apply(origin.0 + x, origin.1 + baseline);
                placements.push((g.ch, dx, dy));
            }
        }

        // Ensure every glyph is cached before taking `&mut pixels`.
        for &(ch, _, _) in &placements {
            let _ = self.canvas.glyphs.get_in(face.id, ch, px_size);
        }

        // Borrow `glyphs` immutably and pixel target mutably by splitting `self.canvas` / `self.layers`.
        let glyphs_cache = &mut self.canvas.glyphs;
        let (dst_pixels, dst_w, dst_h, dst_ox, dst_oy, premul) = if let Some(layer) = self.layers.last_mut() {
            (layer.pixels.as_mut_slice(), layer.width, layer.height, layer.ox, layer.oy, true)
        } else {
            (self.canvas.pixels.as_mut_slice(), cw, ch, 0, 0, false)
        };

        let mut blit_pixel = |px: usize, py: usize, raw_cov: u8| {
            let lx = px.wrapping_sub(dst_ox);
            let ly = py.wrapping_sub(dst_oy);
            if lx >= dst_w || ly >= dst_h || raw_cov == 0 {
                return;
            }
            let cc = if clips.len() == 1 {
                clips[0].cov_x(px) * clips[0].cov_y(py)
            } else {
                clips.iter().map(|c| c.cov_x(px) * c.cov_y(py)).sum::<f32>().min(1.0)
            };
            if cc <= 0.0 {
                return;
            }
            let dst = &mut dst_pixels[ly * dst_w + lx];
            let d = *dst;
            let dst_luma = if premul {
                let da = d >> 24;
                let unp = |ch: u32| (ch * 255).checked_div(da).unwrap_or(0);
                luma(unp((d >> 16) & 255), unp((d >> 8) & 255), unp(d & 255))
            } else {
                luma((d >> 16) & 255, (d >> 8) & 255, d & 255)
            };
            let lifted = if src_luma > dst_luma { lut[raw_cov as usize] } else { raw_cov };
            let cov = (lifted as f32 / 255.0) * cc;
            if premul {
                blend_premul(dst, rgba, cov);
            } else {
                blend_opaque(dst, rgba, cov);
            }
        };

        for (glyph_ch, gx, gy) in placements {
            let g = glyphs_cache.get_in(face.id, glyph_ch, px_size);
            if g.width == 0 || g.height == 0 {
                continue;
            }
            let oy = gy.round() as i32 - g.top;
            if (hscale - 1.0).abs() < 0.005 {
                let ox = gx.round() as i32 + g.left;
                for row in 0..g.height {
                    let py = oy + row as i32;
                    if py < 0 || py as usize >= ch {
                        continue;
                    }
                    let src = &g.coverage[row * g.width..(row + 1) * g.width];
                    for (col_i, &c_val) in src.iter().enumerate() {
                        if c_val == 0 {
                            continue;
                        }
                        let px = ox + col_i as i32;
                        if px >= 0 && (px as usize) < cw {
                            blit_pixel(px as usize, py as usize, c_val);
                        }
                    }
                }
            } else {
                // Box-filter horizontally by `hscale` so squeezed fitted labels stay sharp and keep their cap height.
                let inv_h = 1.0 / hscale.max(0.1);
                let base_x = gx.round() as i32;
                let s_left = (g.left as f32 * hscale).floor() as i32;
                let s_right = ((g.left + g.width as i32) as f32 * hscale).ceil() as i32;
                for row in 0..g.height {
                    let py = oy + row as i32;
                    if py < 0 || py as usize >= ch {
                        continue;
                    }
                    let src = &g.coverage[row * g.width..(row + 1) * g.width];
                    for dx in s_left..s_right {
                        let px = base_x + dx;
                        if px < 0 || px as usize >= cw {
                            continue;
                        }
                        let u0 = (dx as f32 * inv_h - g.left as f32).clamp(0.0, g.width as f32);
                        let u1 = ((dx + 1) as f32 * inv_h - g.left as f32).clamp(0.0, g.width as f32);
                        if u1 <= u0 {
                            continue;
                        }
                        let mut acc = 0.0f32;
                        let i0 = u0.floor() as usize;
                        let i1 = (u1.ceil() as usize).min(g.width);
                        for (i, &s_val) in src[i0..i1].iter().enumerate() {
                            let idx = (i0 + i) as f32;
                            let w = u1.min(idx + 1.0) - u0.max(idx);
                            acc += s_val as f32 * w;
                        }
                        let val = (acc / (u1 - u0) + 0.5).clamp(0.0, 255.0) as u8;
                        if val > 0 {
                            blit_pixel(px as usize, py as usize, val);
                        }
                    }
                }
            }
        }
    }

    pub fn draw_text(&mut self, text: &str, area: Rect, just: Just) {
        if text.is_empty() {
            return;
        }
        let font = self.font;
        let mut glyphs = shape_soft(text, font);
        if effective_length(&glyphs) > area.w + 0.005 {
            glyphs = curtail(glyphs, area.w, font);
        }
        let mut x = 0.0f32;
        let mut xs: Vec<f32> = glyphs
            .iter()
            .map(|g| {
                let at = x;
                x += g.advance;
                at
            })
            .collect();
        let include_ws = just != Just::Centred;
        let (mut left, mut right) = (f32::INFINITY, f32::NEG_INFINITY);
        for (g, &gx) in glyphs.iter().zip(&xs) {
            if include_ws || !g.whitespace {
                left = left.min(gx);
                right = right.max(gx + g.advance);
            }
        }
        if !left.is_finite() {
            return;
        }
        let bw = right - left;
        let dx = match just {
            Just::Centred => (area.w - bw) * 0.5 - left,
            Just::CentredRight => area.w - right,
            Just::CentredLeft => -left,
        };
        for gx in &mut xs {
            *gx += dx;
        }
        let dy = (area.h - font.height) * 0.5 + font_ascent(font);
        self.draw_glyphs(&glyphs, &xs, font, dy, (area.x, area.y));
    }

    pub fn draw_text_i(&mut self, text: &str, x: i32, y: i32, w: i32, h: i32, just: Just) {
        self.draw_text(text, IRect::new(x, y, w, h).to_float(), just);
    }

    pub fn draw_fitted_text(&mut self, text: &str, area: IRect, just: Just, min_scale: f32) {
        if text.is_empty() || area.w <= 0 || area.h <= 0 {
            return;
        }
        let (width, height) = (area.w as f32, area.h as f32);
        let trimmed = text.trim();
        let mut font = self.font;
        let glyphs = shape_soft(trimmed, font);
        let required = effective_length(&glyphs);
        let glyphs = if required <= width {
            glyphs
        } else if required * min_scale < width {
            font.hscale *= width / (required + 0.01);
            shape_soft(trimmed, font)
        } else {
            font.hscale *= min_scale;
            let g = shape_soft(trimmed, font);
            if effective_length(&g) > width + 0.005 { curtail(g, width, font) } else { g }
        };
        let len = effective_length(&glyphs);
        let too_long = width + 0.005 < len;
        let anchor = if too_long {
            0.0
        } else {
            match just {
                Just::Centred => (width - len) / 2.0,
                Just::CentredRight => width - len,
                Just::CentredLeft => 0.0,
            }
        };
        let mut x = anchor;
        let xs: Vec<f32> = glyphs
            .iter()
            .map(|g| {
                let at = x;
                x += g.advance;
                at
            })
            .collect();
        let baseline = (height - font.height) / 2.0 + font_ascent(font);
        self.draw_glyphs(&glyphs, &xs, font, baseline, (area.x as f32, area.y as f32));
    }

    pub fn text_width(text: &str, font: Font) -> f32 {
        let glyphs = shape_soft(text, font);
        glyphs.iter().map(|g| g.advance).sum()
    }
}

impl Drop for Graphics<'_> {
    fn drop(&mut self) {
        while !self.layers.is_empty() {
            self.end_transparency_layer();
        }
        while !self.stack.is_empty() {
            self.restore_state();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(p: u32) -> [u8; 3] {
        [(p >> 16) as u8, (p >> 8) as u8, p as u8]
    }

    #[test]
    fn bundled_inter_is_loaded_and_covers_plugin_symbols() {
        let f = Font::new(10.0, true);
        let em = font_em(f);
        assert!(em > 7.5 && em < 9.5, "em={em}");
        assert!(Graphics::text_width("THRESHOLD", f) > 20.0);
        assert!(Graphics::text_width("\u{221e}:1", f) > 5.0);
        assert!(Graphics::text_width("100 \u{b5}s", f) > 10.0);
        assert!(Graphics::text_width("\u{2026}", f) > 2.0);
        // Every non-fitted editor label fits its box with Inter.
        for (text, size, bold, box_w) in [
            ("HARMONIC COMPRESSOR", 16.0, true, 248.0),
            ("0 dBu = -18 dBFS  /  ADAA + MULTIRATE", 8.5, true, 248.0),
            ("dBu / dBFS", 8.0, true, 56.0),
            ("GR dB", 8.0, true, 34.0),
            ("0dBu/-18", 8.3, true, 57.0),
            ("-42 / -60", 8.0, false, 57.0),
            ("+18/0", 8.0, false, 41.0),
            ("0/-18", 8.0, true, 41.0),
            ("-42/-60", 8.0, false, 41.0),
            ("-60 dBFS", 8.7, true, 84.0),
            ("36 dB GR", 8.6, true, 84.0),
            ("dBu/FS", 8.0, true, 42.0),
            ("MAKEUP", 8.0, true, 44.0),
            ("THR -42 dBu (-60)", 8.0, true, 125.0),
        ] {
            let w = Graphics::text_width(text, Font::new(size, bold));
            assert!(w <= box_w, "{text:?} at {size}pt is {w:.1} > box {box_w}");
        }
    }

    #[test]
    fn popup_menu_and_fractional_resize_render_cleanly() {
        use crate::editor::HcEditor;
        use openplugin::core::{Editor, EditorHost};

        let mut e = HcEditor::new(EditorHost::detached());
        e.resize(800, 543);
        let full = e.render(1.5);
        assert_eq!((full.width, full.height), (1200, 814));
        // Open the Harmonics module and its popup menu, hover an item, and render at 1.5x.
        e.set_module_open(1, true);
        e.mouse_move(1052.0 * (800.0 / 1120.0), 22.0 * (800.0 / 1120.0));
        e.mouse_down(1052.0 * (800.0 / 1120.0), 22.0 * (800.0 / 1120.0), 1);
        e.mouse_up(1052.0 * (800.0 / 1120.0), 22.0 * (800.0 / 1120.0));
        e.mouse_move(1052.0 * (800.0 / 1120.0), 70.0 * (800.0 / 1120.0));
        let with_menu = e.render(1.5).pixels.to_vec();
        e.invalidate();
        let whole = e.render(1.5).pixels.to_vec();
        assert_eq!(with_menu, whole, "partial repaint with popup at 1.5x matches whole repaint");
    }

    #[test]
    fn gradient_clip_and_transparency_layer_blend_cleanly() {
        let mut cv = Canvas::new(40, 20);
        {
            let mut g = cv.graphics(1.0);
            g.fill_all(Colour(0xff00_0000));
            g.set_gradient_fill(super::super::gradient(Colour(0xffff_0000), 0.0, 0.0, Colour(0xff00_00ff), 40.0, 0.0));
            g.fill_rect(Rect::new(0.0, 0.0, 40.0, 20.0));
            // Transparency layer: two overlapping opaque white rects at layer opacity 0.5 must blend once (not twice).
            g.save_state();
            g.reduce_clip_region(IRect::new(10, 4, 20, 12));
            g.begin_transparency_layer(0.5);
            g.set_colour(Colour(0xffff_ffff));
            g.fill_rect(Rect::new(0.0, 0.0, 40.0, 20.0));
            g.fill_rect(Rect::new(0.0, 0.0, 40.0, 20.0));
            g.end_transparency_layer();
            g.restore_state();
        }
        let px = cv.opaque_pixels();
        // Outside clip on left is pure red; on right is pure blue.
        assert!(rgb(px[10 * 40 + 1])[0] > 235 && rgb(px[10 * 40 + 1])[2] < 20);
        assert!(rgb(px[10 * 40 + 38])[2] > 235 && rgb(px[10 * 40 + 38])[0] < 20);
        // Inside transparency layer at centre (x=20, mid-gradient 128,0,128 blended 50% with white -> ~191,128,191).
        let mid = rgb(px[10 * 40 + 20]);
        assert!((mid[1] as i32 - 128).abs() <= 2, "double-blended layer? mid={mid:?}");
    }

    #[test]
    fn translucent_stroke_does_not_double_blend_at_joints() {
        let mut cv = Canvas::new(40, 40);
        {
            let mut g = cv.graphics(1.0);
            g.fill_all(Colour(0xff00_0000));
            let mut p = Path::new();
            p.start_new_sub_path(5.0, 20.0);
            p.line_to(20.0, 20.0);
            p.line_to(35.0, 20.0);
            g.set_colour(Colour(0x80ff_ffff));
            g.stroke_path(&p, Stroke::curved_rounded(6.0));
        }
        let px = cv.opaque_pixels();
        let on_seg = rgb(px[20 * 40 + 12])[0];
        let on_joint = rgb(px[20 * 40 + 20])[0];
        assert_eq!(on_seg, on_joint, "joint should match segment brightness (no double-blend)");
        assert!((on_seg as i32 - 128).abs() <= 2, "expected ~128, got {on_seg}");
    }

    #[test]
    fn path_fill_matches_expected_triangle_area() {
        let mut cv = Canvas::new(40, 40);
        {
            let mut g = cv.graphics(1.0);
            g.fill_all(Colour(0xff00_0000));
            let mut p = Path::new();
            p.start_new_sub_path(4.0, 4.0);
            p.line_to(36.0, 4.0);
            p.line_to(4.0, 36.0);
            p.close_sub_path();
            g.set_colour(Colour(0xffff_ffff));
            g.fill_path(&p);
        }
        let px = cv.opaque_pixels();
        // Exact triangle area = 0.5 * 32 * 32 = 512 pixels.
        let sum: f64 = px.iter().map(|&p| (p & 255) as f64 / 255.0).sum();
        assert!((sum - 512.0).abs() < 0.5, "triangle area sum={sum}");
    }
}
