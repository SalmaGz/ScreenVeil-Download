//! Text for the veil and previews: Segoe UI from the Windows font folder, rasterised with ab_glyph
//! into coverage masks and composited onto tiny-skia pixmaps.

use std::sync::OnceLock;

use ab_glyph::{point, Font, FontArc, GlyphId, PxScale, ScaleFont};
use screenveil_core::Rgba;
use tiny_skia::Pixmap;

pub struct Fonts {
    /// Segoe UI Light — clock and big messages.
    pub light: Option<FontArc>,
    /// Segoe UI — everything else.
    pub regular: Option<FontArc>,
    pub semibold: Option<FontArc>,
    /// Segoe UI Symbol, for characters the main fonts don't have (✓, ★, arrows…).
    pub symbol: Option<FontArc>,
    /// Microsoft YaHei, for Chinese characters Segoe UI doesn't have.
    pub cjk: Option<FontArc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Light,
    Regular,
    Semibold,
}

fn load(file: &str) -> Option<FontArc> {
    let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    let path = std::path::Path::new(&windir).join("Fonts").join(file);
    let bytes = std::fs::read(&path).ok()?;
    FontArc::try_from_vec(bytes).ok()
}

pub fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let regular = load("segoeui.ttf");
        Fonts {
            light: load("segoeuil.ttf").or_else(|| regular.clone()),
            semibold: load("seguisb.ttf").or_else(|| regular.clone()),
            symbol: load("seguisym.ttf"),
            // The first face of a `.ttc` collection is what `try_from_vec` reads.
            cjk: load("msyh.ttc").or_else(|| load("simsun.ttc")),
            regular,
        }
    })
}

impl Fonts {
    fn get(&self, weight: Weight) -> Option<&FontArc> {
        match weight {
            Weight::Light => self.light.as_ref(),
            Weight::Regular => self.regular.as_ref(),
            Weight::Semibold => self.semibold.as_ref(),
        }
    }
}

/// Converts a WPF-style font size (em size in pixels) to ab_glyph's scale.
fn px_scale(font: &FontArc, em: f32) -> PxScale {
    let upem = font.units_per_em().unwrap_or(2048.0);
    PxScale::from(em * font.height_unscaled() / upem)
}

/// Picks the font that can draw `c` (main font first, then Segoe UI Symbol, then Microsoft YaHei).
fn glyph_font<'a>(main: &'a FontArc, c: char) -> (&'a FontArc, GlyphId) {
    let id = main.glyph_id(c);
    if id.0 == 0 && !c.is_whitespace() {
        if let Some(symbol) = fonts().symbol.as_ref() {
            let sid = symbol.glyph_id(c);
            if sid.0 != 0 {
                return (symbol, sid);
            }
        }
        if let Some(cjk) = fonts().cjk.as_ref() {
            let cid = cjk.glyph_id(c);
            if cid.0 != 0 {
                return (cjk, cid);
            }
        }
    }
    (main, id)
}

pub struct LineMetrics {
    pub ascent: f32,
    pub line_height: f32,
}

pub fn metrics(weight: Weight, em: f32) -> LineMetrics {
    match fonts().get(weight) {
        Some(font) => {
            let scaled = font.as_scaled(px_scale(font, em));
            LineMetrics { ascent: scaled.ascent(), line_height: scaled.height() + scaled.line_gap() }
        }
        None => LineMetrics { ascent: em * 0.8, line_height: em * 1.33 },
    }
}

pub fn measure(weight: Weight, em: f32, text: &str) -> f32 {
    let Some(main) = fonts().get(weight) else { return 0.0 };
    let mut width = 0.0;
    let mut last: Option<(GlyphId, bool)> = None;
    for c in text.chars() {
        let (font, id) = glyph_font(main, c);
        let scaled = font.as_scaled(px_scale(font, em));
        let is_main = std::ptr::eq(font, main);
        if let Some((prev, prev_main)) = last {
            if prev_main && is_main {
                width += scaled.kern(prev, id);
            }
        }
        width += scaled.h_advance(id);
        last = Some((id, is_main));
    }
    width
}

/// Greedy word wrap. Words longer than the line are split by character.
pub fn wrap(weight: Weight, em: f32, text: &str, max_width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split(' ') {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if measure(weight, em, &candidate) <= max_width || line.is_empty() && measure(weight, em, word) <= max_width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            if measure(weight, em, word) <= max_width {
                line = word.to_string();
            } else {
                for c in word.chars() {
                    let next = format!("{line}{c}");
                    if !line.is_empty() && measure(weight, em, &next) > max_width {
                        lines.push(std::mem::take(&mut line));
                        line.push(c);
                    } else {
                        line = next;
                    }
                }
            }
        }
        lines.push(line);
    }
    lines
}

/// An 8-bit coverage mask with a position on the target.
pub struct Mask {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Mask {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self { x, y, width: width.max(1), height: height.max(1), data: vec![0; (width.max(1) * height.max(1)) as usize] }
    }

    /// Draws one line of text; `(x, baseline)` are in target coordinates.
    pub fn draw_line(&mut self, weight: Weight, em: f32, x: f32, baseline: f32, text: &str, opacity: f32) {
        let Some(main) = fonts().get(weight) else { return };
        let mut caret = x;
        let mut last: Option<(GlyphId, bool)> = None;
        for c in text.chars() {
            let (font, id) = glyph_font(main, c);
            let scale = px_scale(font, em);
            let scaled = font.as_scaled(scale);
            let is_main = std::ptr::eq(font, main);
            if let Some((prev, prev_main)) = last {
                if prev_main && is_main {
                    caret += scaled.kern(prev, id);
                }
            }
            let glyph = id.with_scale_and_position(scale, point(caret, baseline));
            caret += scaled.h_advance(id);
            last = Some((id, is_main));
            let Some(outline) = font.outline_glyph(glyph) else { continue };
            let bounds = outline.px_bounds();
            let (ox, oy) = (bounds.min.x as i32 - self.x, bounds.min.y as i32 - self.y);
            let (w, h) = (self.width as i32, self.height as i32);
            let data = &mut self.data;
            outline.draw(|gx, gy, coverage| {
                let (px, py) = (ox + gx as i32, oy + gy as i32);
                if px >= 0 && py >= 0 && px < w && py < h {
                    let i = (py * w + px) as usize;
                    let v = (coverage * opacity * 255.0).round().clamp(0.0, 255.0) as u8;
                    data[i] = data[i].max(v);
                }
            });
        }
    }

    /// Soft copy for drop shadows (three box passes ≈ Gaussian with sigma ≈ radius).
    pub fn blurred(&self, radius: u32) -> Mask {
        let mut out = Mask { x: self.x, y: self.y, width: self.width, height: self.height, data: self.data.clone() };
        if radius == 0 {
            return out;
        }
        let (w, h, r) = (self.width as usize, self.height as usize, radius as usize);
        let mut temp = vec![0u8; w * h];
        for _ in 0..3 {
            blur_line(&out.data, &mut temp, w, h, r, true);
            blur_line(&temp, &mut out.data, w, h, r, false);
        }
        out
    }

    /// Composites `color` through this mask onto the target, source-over.
    pub fn composite(&self, target: &mut Pixmap, color: Rgba, opacity: f32, offset: (i32, i32)) {
        composite_mask(target, self, color, opacity, offset);
    }
}

fn blur_line(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize, horizontal: bool) {
    let window = (2 * r + 1) as u32;
    let (lines, len) = if horizontal { (h, w) } else { (w, h) };
    let idx = |line: usize, i: usize| if horizontal { line * w + i } else { i * w + line };
    for line in 0..lines {
        let get = |i: isize| if i < 0 || i >= len as isize { 0 } else { src[idx(line, i as usize)] as u32 };
        let mut sum: u32 = (-(r as isize)..=r as isize).map(get).sum();
        for i in 0..len {
            dst[idx(line, i)] = (sum / window) as u8;
            sum = sum + get(i as isize + r as isize + 1) - get(i as isize - r as isize);
        }
    }
}

pub fn composite_mask(target: &mut Pixmap, mask: &Mask, color: Rgba, opacity: f32, offset: (i32, i32)) {
    let (tw, th) = (target.width() as i32, target.height() as i32);
    let alpha = color.a as f32 / 255.0 * opacity.clamp(0.0, 1.0);
    let data = target.data_mut();
    for my in 0..mask.height as i32 {
        let ty = mask.y + my + offset.1;
        if ty < 0 || ty >= th {
            continue;
        }
        for mx in 0..mask.width as i32 {
            let tx = mask.x + mx + offset.0;
            if tx < 0 || tx >= tw {
                continue;
            }
            let coverage = mask.data[(my * mask.width as i32 + mx) as usize];
            if coverage == 0 {
                continue;
            }
            let a = coverage as f32 / 255.0 * alpha;
            let i = ((ty * tw + tx) * 4) as usize;
            let inv = 1.0 - a;
            data[i] = (color.r as f32 * a + data[i] as f32 * inv).round() as u8;
            data[i + 1] = (color.g as f32 * a + data[i + 1] as f32 * inv).round() as u8;
            data[i + 2] = (color.b as f32 * a + data[i + 2] as f32 * inv).round() as u8;
            data[i + 3] = (255.0 * a + data[i + 3] as f32 * inv).round() as u8;
        }
    }
}

/// Convenience: draws a single line of text directly onto a pixmap.
pub fn draw_text(target: &mut Pixmap, weight: Weight, em: f32, x: f32, top: f32, text: &str, color: Rgba) {
    let m = metrics(weight, em);
    let width = measure(weight, em, text).ceil() as u32 + 4;
    let mut mask = Mask::new(x.floor() as i32 - 2, top.floor() as i32, width + 4, m.line_height.ceil() as u32 + 4);
    mask.draw_line(weight, em, x, top + m.ascent, text, 1.0);
    mask.composite(target, color, 1.0, (0, 0));
}
