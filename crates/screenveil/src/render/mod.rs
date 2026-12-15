//! Renders a privacy scene. The same code draws the real full-screen veil and every dashboard
//! preview, so what you see in the dashboard is what appears on screen. Text is laid out on a
//! 1920×1080 design canvas and scaled to fit.
//!
//! Two looks exist: a blur of the screen and the laptop's own wallpaper.

pub mod sample;
pub mod text;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use screenveil_core::imaging::{BlurProfile, SmallImage};
use screenveil_core::{ImageFit, PrivacyScene, Rgba, SceneStyle};
use tiny_skia::*;

use crate::win::system::ClockText;
use text::{Mask, Weight};

pub const DESIGN_W: f32 = 1920.0;
pub const DESIGN_H: f32 = 1080.0;

/// Everything a scene needs besides the scene itself.
pub struct RenderContext<'a> {
    pub width: u32,
    pub height: u32,
    /// Display scaling for things sized in device-independent pixels (taskbar, hint, centered pictures).
    pub scale: f32,
    /// Previews use a built-in sample picture for blur scenes and smaller image decodes.
    pub preview: bool,
    /// The blurred screen snapshot (BGRA, like a screen capture) for blur scenes on the real veil.
    pub snapshot: Option<&'a SmallImage>,
    pub clock: &'a ClockText,
    /// Keep twinkling stars separate so the overlay can animate them.
    pub animate: bool,
}

/// One twinkling star or sparkle, in device pixels.
#[derive(Debug, Clone)]
pub struct Twinkle {
    pub sparkle: bool,
    pub cx: f32,
    pub cy: f32,
    pub size: f32,
    pub color: Rgba,
    pub opacity: f32,
    pub period: f32,
    pub delay: f32,
}

impl Twinkle {
    pub fn opacity_at(&self, t: f32) -> f32 {
        if t < self.delay {
            return self.opacity;
        }
        let phase = ((t - self.delay) / self.period) % 2.0;
        let p = if phase < 1.0 { phase } else { 2.0 - phase };
        let eased = (p * std::f32::consts::FRAC_PI_2).sin();
        self.opacity * (1.0 - 0.8 * eased)
    }

    pub fn bounds(&self) -> IntRect {
        let half = self.size / 2.0 + 2.0;
        IntRect::from_ltrb(
            (self.cx - half).floor() as i32,
            (self.cy - half).floor() as i32,
            (self.cx + half).ceil() as i32,
            (self.cy + half).ceil() as i32,
        )
        .unwrap_or_else(|| IntRect::from_xywh(0, 0, 1, 1).unwrap())
    }

    pub fn draw(&self, target: &mut Pixmap, t: f32, transform: Transform) {
        let opacity = self.opacity_at(t);
        let size = if self.sparkle { self.size * 0.6 } else { self.size };
        fill_ellipse(target, self.cx - size / 2.0, self.cy - size / 2.0, size, size, self.color.with_alpha((opacity * 255.0) as u8), transform);
    }
}

/// A rendered scene, split so the overlay can redraw small parts cheaply.
pub struct SceneLayers {
    /// Background and static decorations.
    pub base: Pixmap,
    pub twinkles: Vec<Twinkle>,
    /// The text block (already shadowed), positioned on the canvas.
    pub text: Option<(Pixmap, i32, i32)>,
    /// What shows around the content during a Curtain transition.
    pub background: Rgba,
}

impl SceneLayers {
    /// Draws the region `rect` (canvas coordinates) at time `t` into `out` (sized like `rect`).
    pub fn compose(&self, rect: IntRect, t: f32, out: &mut Pixmap) {
        let shift = Transform::from_translate(-rect.x() as f32, -rect.y() as f32);
        out.fill(Color::TRANSPARENT);
        out.draw_pixmap(-rect.x(), -rect.y(), self.base.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        for twinkle in &self.twinkles {
            if twinkle.bounds().intersect(&rect).is_some() {
                twinkle.draw(out, t, shift);
            }
        }
        if let Some((layer, x, y)) = &self.text {
            out.draw_pixmap(x - rect.x(), y - rect.y(), layer.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
    }

    pub fn flatten(&self, t: f32) -> Pixmap {
        let mut out = Pixmap::new(self.base.width(), self.base.height()).expect("non-empty");
        self.compose(IntRect::from_xywh(0, 0, self.base.width(), self.base.height()).unwrap(), t, &mut out);
        out
    }
}

/// Renders a scene. Never fails: anything that goes wrong falls back to a plain color.
pub fn render(scene: &PrivacyScene, ctx: &RenderContext) -> SceneLayers {
    let (w, h) = (ctx.width.max(1), ctx.height.max(1));
    let primary = Rgba::parse_or(&scene.primary_color, Rgba::rgb(0xFD, 0xE2, 0xEC));
    let mut base = Pixmap::new(w, h).expect("non-empty");
    base.fill(color(primary.with_alpha(255)));

    draw_background(&mut base, scene, ctx, primary);
    if scene.style == SceneStyle::Desktop {
        draw_taskbar(&mut base, ctx);
    }
    let text = draw_text_block(scene, ctx);
    SceneLayers { base, twinkles: Vec::new(), text, background: primary.with_alpha(255) }
}

pub fn color(c: Rgba) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, c.a)
}

pub fn paint(c: Rgba) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(c));
    p.anti_alias = true;
    p
}

pub fn fill_rect(target: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, c: Rgba, transform: Transform) {
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        target.fill_rect(rect, &paint(c), transform, None);
    }
}

pub fn fill_ellipse(target: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, c: Rgba, transform: Transform) {
    if let Some(path) = Rect::from_xywh(x, y, w, h).and_then(PathBuilder::from_oval) {
        target.fill_path(&path, &paint(c), FillRule::Winding, transform, None);
    }
}

pub fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

pub fn fill_rounded(target: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba, transform: Transform) {
    if let Some(path) = rounded_rect(x, y, w, h, r) {
        target.fill_path(&path, &paint(c), FillRule::Winding, transform, None);
    }
}

/// Uniform (fit inside) placement of the 1920×1080 design canvas.
pub fn design_fit(w: u32, h: u32) -> (f32, f32, f32) {
    let s = (w as f32 / DESIGN_W).min(h as f32 / DESIGN_H);
    (s, (w as f32 - DESIGN_W * s) / 2.0, (h as f32 - DESIGN_H * s) / 2.0)
}


// ------------------------------------------------------------------------------------ background

fn draw_background(base: &mut Pixmap, scene: &PrivacyScene, ctx: &RenderContext, primary: Rgba) {
    let (w, h) = (base.width(), base.height());
    match scene.style {
        // Looks from older versions that are no longer offered (normally removed on load).
        SceneStyle::Solid => {}
        SceneStyle::Gradient | SceneStyle::Image => draw_gradient(base, scene),
        SceneStyle::Blur => {
            let profile = BlurProfile::for_level(scene.blur_level);
            let sample;
            let source = if ctx.preview {
                sample = sample::blurred(scene.blur_level);
                Some(&*sample)
            } else {
                ctx.snapshot
            };
            if let Some(small) = source {
                draw_smooth_snapshot(base, small, ctx.preview);
            }
            let tint = scene.tint_opacity.max(profile.minimum_tint).clamp(0.0, 1.0);
            fill_rect(base, 0.0, 0.0, w as f32, h as f32, primary.with_alpha((tint * 255.0) as u8), Transform::identity());
        }
        SceneStyle::Desktop => {
            let decode = if ctx.preview { 640 } else { w.min(3840) };
            match crate::win::system::wallpaper_path().and_then(|p| load_image(&p, decode)) {
                Some(image) => draw_image(base, &image, ImageFit::Fill, ctx.scale),
                None => draw_gradient(base, scene),
            }
        }
    }
}

fn draw_gradient(base: &mut Pixmap, scene: &PrivacyScene) {
    let (w, h) = (base.width() as f32, base.height() as f32);
    let a = Rgba::parse_or(&scene.primary_color, Rgba::rgb(0xFD, 0xE2, 0xEC));
    let b = Rgba::parse_or(&scene.secondary_color, Rgba::rgb(0xD9, 0xCC, 0xF7));
    let radians = scene.gradient_angle.to_radians() as f32;
    let (dx, dy) = (radians.cos() / 2.0, radians.sin() / 2.0);
    // Like WPF's relative gradients: defined on the unit square, stretched over the canvas.
    let unit = Transform::from_scale(w, h);
    let full = Rect::from_xywh(0.0, 0.0, w, h).unwrap();
    if let Some(shader) = LinearGradient::new(
        Point::from_xy(0.5 - dx, 0.5 - dy),
        Point::from_xy(0.5 + dx, 0.5 + dy),
        vec![GradientStop::new(0.0, color(a)), GradientStop::new(1.0, color(b))],
        SpreadMode::Pad,
        unit,
    ) {
        base.fill_rect(full, &Paint { shader, anti_alias: false, ..Default::default() }, Transform::identity(), None);
    }
    // A gentle glow keeps flat gradients from looking dull.
    if let Some(shader) = RadialGradient::new(
        Point::from_xy(0.3, 0.25),
        Point::from_xy(0.3, 0.25),
        0.7,
        vec![GradientStop::new(0.0, Color::from_rgba8(255, 255, 255, 0x38)), GradientStop::new(1.0, Color::from_rgba8(255, 255, 255, 0))],
        SpreadMode::Pad,
        unit,
    ) {
        base.fill_rect(full, &Paint { shader, anti_alias: false, ..Default::default() }, Transform::identity(), None);
    }
}

fn draw_image(base: &mut Pixmap, image: &Pixmap, fit: ImageFit, scale: f32) {
    let (w, h) = (base.width() as f32, base.height() as f32);
    let (iw, ih) = (image.width() as f32, image.height() as f32);
    let (dw, dh) = match fit {
        ImageFit::Fill => {
            let s = (w / iw).max(h / ih);
            (iw * s, ih * s)
        }
        ImageFit::Fit => {
            let s = (w / iw).min(h / ih);
            (iw * s, ih * s)
        }
        ImageFit::Stretch => (w, h),
        ImageFit::Center => (iw * scale, ih * scale),
    };
    let transform = Transform::from_row(dw / iw, 0.0, 0.0, dh / ih, (w - dw) / 2.0, (h - dh) / 2.0);
    let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
    base.draw_pixmap(0, 0, image.as_ref(), &paint, transform, None);
}

/// Stretches the tiny blurred snapshot over the screen without blocky artifacts: first ×4 with a
/// second soft blur, then smoothly up to full size.
pub fn draw_smooth_snapshot(base: &mut Pixmap, small: &SmallImage, fill: bool) {
    let rgba: Vec<u8> = small.pixels.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    let Some(src) = rgba_to_pixmap(&rgba, small.width, small.height) else { return };
    let Some(mut mid) = Pixmap::new(small.width * 4, small.height * 4) else { return };
    let quality = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
    mid.draw_pixmap(0, 0, src.as_ref(), &quality, Transform::from_scale(4.0, 4.0), None);
    // Edge-clamped blur: pad by repeating edges so borders don't darken.
    blur_opaque(&mut mid, 3);
    let (w, h) = (base.width() as f32, base.height() as f32);
    let (mw, mh) = (mid.width() as f32, mid.height() as f32);
    let (sx, sy) = if fill {
        let s = (w / mw).max(h / mh);
        (s, s)
    } else {
        (w / mw, h / mh)
    };
    let transform = Transform::from_row(sx, 0.0, 0.0, sy, (w - mw * sx) / 2.0, (h - mh * sy) / 2.0);
    base.draw_pixmap(0, 0, mid.as_ref(), &quality, transform, None);
}

/// Box blur for opaque images, clamping at the edges.
fn blur_opaque(pixmap: &mut Pixmap, radius: u32) {
    let (w, h) = (pixmap.width(), pixmap.height());
    let mut bytes = pixmap.data().to_vec();
    if screenveil_core::imaging::box_blur(&mut bytes, w, h, radius, 3).is_ok() {
        pixmap.data_mut().copy_from_slice(&bytes);
    }
}

/// Straight-alpha RGBA bytes to a (premultiplied) pixmap.
pub fn rgba_to_pixmap(rgba: &[u8], w: u32, h: u32) -> Option<Pixmap> {
    let mut data = Vec::with_capacity(rgba.len());
    for p in rgba.chunks_exact(4) {
        let a = p[3] as u16;
        data.extend_from_slice(&[(p[0] as u16 * a / 255) as u8, (p[1] as u16 * a / 255) as u8, (p[2] as u16 * a / 255) as u8, p[3]]);
    }
    Pixmap::from_vec(data, IntSize::from_wh(w, h)?)
}

/// Pixmap to straight-alpha RGBA bytes (for egui textures).
pub fn pixmap_to_rgba(pixmap: &Pixmap) -> Vec<u8> {
    pixmap.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }).collect()
}

type ImageKey = (PathBuf, u32, std::time::SystemTime);

/// Decodes a picture, at most `max_width` wide, with a small cache.
pub fn load_image(path: &Path, max_width: u32) -> Option<Arc<Pixmap>> {
    static CACHE: Mutex<Vec<(ImageKey, Arc<Pixmap>)>> = Mutex::new(Vec::new());
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    let key = (path.to_path_buf(), max_width, modified);
    if let Some((_, img)) = CACHE.lock().ok()?.iter().find(|(k, _)| *k == key) {
        return Some(img.clone());
    }
    let decoded = match image::ImageReader::open(path).and_then(|r| r.with_guessed_format()).map_err(|e| e.to_string()).and_then(|r| r.decode().map_err(|e| e.to_string())) {
        Ok(img) => img,
        Err(e) => {
            crate::log::error(&format!("Loading image '{}' failed", path.display()), &e);
            return None;
        }
    };
    let decoded = if max_width > 0 && decoded.width() > max_width {
        let height = (decoded.height() as u64 * max_width as u64 / decoded.width() as u64).max(1) as u32;
        decoded.resize_exact(max_width, height, image::imageops::FilterType::Triangle)
    } else {
        decoded
    };
    let rgba = decoded.to_rgba8();
    let pixmap = Arc::new(rgba_to_pixmap(rgba.as_raw(), rgba.width(), rgba.height())?);
    if let Ok(mut cache) = CACHE.lock() {
        if cache.len() >= 8 {
            cache.remove(0);
        }
        cache.push((key, pixmap.clone()));
    }
    Some(pixmap)
}

// ---------------------------------------------------------------------------------- foreground

fn draw_taskbar(base: &mut Pixmap, ctx: &RenderContext) {
    let s = ctx.scale;
    let (w, h) = (base.width() as f32, base.height() as f32);
    let bar_h = 48.0 * s;
    let top = h - bar_h;
    fill_rect(base, 0.0, top, w, bar_h, Rgba::argb(0xE6, 0x1F, 0x1E, 0x27), Transform::identity());
    let colors = ["#4CC2FF", "#F7C948", "#9B8CFF", "#FF8FB8", "#5ED39A", "#8AA4C8"];
    let icon = 24.0 * s;
    let step = icon + 16.0 * s;
    let mut x = (w - step * colors.len() as f32) / 2.0 + 8.0 * s;
    for hex in colors {
        let c = Rgba::parse_or(hex, Rgba::rgb(128, 128, 128));
        fill_rounded(base, x, top + (bar_h - icon) / 2.0, icon, icon, 6.0 * s, c.with_alpha(230), Transform::identity());
        x += step;
    }
    let em = 12.0 * s;
    let line = text::metrics(Weight::Regular, em).line_height;
    for (i, label) in [&ctx.clock.time, &ctx.clock.short_date].into_iter().enumerate() {
        let tw = text::measure(Weight::Regular, em, label);
        let y = top + (bar_h - line * 2.0) / 2.0 + line * i as f32;
        text::draw_text(base, Weight::Regular, em, w - 18.0 * s - tw, y, label, Rgba::rgb(255, 255, 255));
    }
}

struct TextLine {
    text: String,
    weight: Weight,
    em: f32,
    opacity: f32,
    margin_top: f32,
}

/// The clock and messages, centered on the design canvas (Uniform fit), with a soft shadow on busy backgrounds.
fn draw_text_block(scene: &PrivacyScene, ctx: &RenderContext) -> Option<(Pixmap, i32, i32)> {
    let has_message = !scene.message.trim().is_empty();
    let has_sub = !scene.sub_message.trim().is_empty();
    if !has_message && !has_sub && !scene.show_clock {
        return None;
    }
    let (s, ox, oy) = design_fit(ctx.width, ctx.height);
    let mut lines: Vec<TextLine> = Vec::new();
    if scene.show_clock {
        lines.push(TextLine { text: ctx.clock.time.clone(), weight: Weight::Light, em: 150.0, opacity: 1.0, margin_top: 0.0 });
        lines.push(TextLine { text: ctx.clock.long_date.clone(), weight: Weight::Regular, em: 26.0, opacity: 0.8, margin_top: -6.0 });
    }
    let after_clock = if scene.show_clock { 52.0 } else { 0.0 };
    if has_message {
        for (i, l) in text::wrap(Weight::Light, 62.0, scene.message.trim(), 1500.0).into_iter().enumerate() {
            lines.push(TextLine { text: l, weight: Weight::Light, em: 62.0, opacity: 1.0, margin_top: if i == 0 { after_clock } else { 0.0 } });
        }
    }
    if has_sub {
        let top = if has_message { 18.0 } else { after_clock };
        for (i, l) in text::wrap(Weight::Regular, 27.0, scene.sub_message.trim(), 1300.0).into_iter().enumerate() {
            lines.push(TextLine { text: l, weight: Weight::Regular, em: 27.0, opacity: 0.75, margin_top: if i == 0 { top } else { 0.0 } });
        }
    }

    // Lay out in design units.
    let total: f32 = lines.iter().map(|l| l.margin_top + text::metrics(l.weight, l.em).line_height).sum();
    let widest = lines.iter().map(|l| text::measure(l.weight, l.em, &l.text)).fold(0.0, f32::max);
    let shadow = matches!(scene.style, SceneStyle::Desktop | SceneStyle::Blur);
    let pad = if shadow { 60.0 } else { 8.0 };
    let block_left = ox + (DESIGN_W - widest) / 2.0 * s - pad * s;
    let block_top = oy + (DESIGN_H - total) / 2.0 * s - pad * s;
    let (bw, bh) = (((widest + pad * 2.0) * s).ceil() as u32 + 2, ((total + pad * 2.0) * s).ceil() as u32 + 2);
    let (bx, by) = (block_left.floor() as i32, block_top.floor() as i32);

    let foreground = Rgba::parse_or(&scene.text_color, Rgba::rgb(0x5B, 0x4B, 0x8A));
    let mut layer = Pixmap::new(bw.max(1), bh.max(1))?;
    // Each opacity level gets its own mask so lines can be composited with the right strength.
    let mut masks: Vec<(f32, Mask)> = Vec::new();
    let mut y = (DESIGN_H - total) / 2.0;
    for line in &lines {
        y += line.margin_top;
        let m = text::metrics(line.weight, line.em * s);
        let width = text::measure(line.weight, line.em * s, &line.text);
        let x = ox + (DESIGN_W * s - width) / 2.0 - bx as f32;
        let top = oy + y * s - by as f32;
        let mask = match masks.iter_mut().find(|(o, _)| *o == line.opacity) {
            Some((_, m)) => m,
            None => {
                masks.push((line.opacity, Mask::new(0, 0, bw, bh)));
                &mut masks.last_mut().unwrap().1
            }
        };
        mask.draw_line(line.weight, line.em * s, x, top + m.ascent, &line.text, 1.0);
        y += text::metrics(line.weight, line.em).line_height;
    }
    if shadow {
        let shadow_color = if foreground.is_light() { Rgba::rgb(0, 0, 0) } else { Rgba::rgb(255, 255, 255) };
        let radius = (8.0 * s).round().max(1.0) as u32;
        for (opacity, mask) in &masks {
            mask.blurred(radius).composite(&mut layer, shadow_color, 0.35 * opacity, (0, 0));
        }
    }
    for (opacity, mask) in &masks {
        mask.composite(&mut layer, foreground, *opacity, (0, 0));
    }
    Some((layer, bx, by))
}

/// The small "Press Ctrl + Alt + H to unveil" pill at the bottom of the veil.
pub fn render_hint(text_value: &str, scale: f32) -> Pixmap {
    let em = 14.0 * scale;
    let m = text::metrics(Weight::Regular, em);
    let tw = text::measure(Weight::Regular, em, text_value);
    let (pw, ph) = ((tw + 36.0 * scale).ceil(), (m.line_height + 18.0 * scale).ceil());
    let mut pill = Pixmap::new(pw as u32, ph as u32).expect("non-empty");
    fill_rounded(&mut pill, 0.0, 0.0, pw, ph, 18.0 * scale, Rgba::argb(0x80, 0x1E, 0x16, 0x30), Transform::identity());
    text::draw_text(&mut pill, Weight::Regular, em, 18.0 * scale, 9.0 * scale, text_value, Rgba::rgb(255, 255, 255));
    pill
}

/// Stable cache key for a scene's look (everything that changes pixels).
pub fn look_key(scene: &PrivacyScene) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(scene).unwrap_or_default().hash(&mut hasher);
    if let Some(path) = &scene.image_path {
        std::fs::metadata(path).and_then(|m| m.modified()).ok().hash(&mut hasher);
    }
    hasher.finish()
}

