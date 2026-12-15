//! A made-up "busy screen" (chat + email) used to preview blur scenes. It runs through exactly the
//! same blur pipeline as the real veil, so previews are honest.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use screenveil_core::imaging::{blur_snapshot, SmallImage};
use screenveil_core::{BlurLevel, Rgba};
use tiny_skia::*;

use super::text::{self, Weight};
use super::{color, fill_ellipse, fill_rect, fill_rounded};

// Drawn on the 1920×1080 design canvas but rasterised at half size: previews are thumbnails, and
// the resolution-independent blur pipeline gives the same result much faster.
const W: u32 = 960;
const H: u32 = 540;

fn pixels() -> &'static Vec<u8> {
    static PIXELS: OnceLock<Vec<u8>> = OnceLock::new();
    PIXELS.get_or_init(render)
}

pub fn blurred(level: BlurLevel) -> Arc<SmallImage> {
    static CACHE: OnceLock<Mutex<HashMap<BlurLevel, Arc<SmallImage>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(img) = cache.lock().ok().and_then(|c| c.get(&level).cloned()) {
        return img;
    }
    let img = Arc::new(blur_snapshot(pixels(), W, H, W as usize * 4, level).unwrap_or(SmallImage { pixels: vec![200, 200, 220, 255], width: 1, height: 1 }));
    if let Ok(mut c) = cache.lock() {
        c.insert(level, img.clone());
    }
    img
}

fn render() -> Vec<u8> {
    let mut pm = Pixmap::new(W, H).expect("non-empty");
    let t = Transform::from_scale(W as f32 / 1920.0, H as f32 / 1080.0);
    let s = W as f32 / 1920.0;
    if let Some(shader) = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(1920.0, 1080.0),
        vec![GradientStop::new(0.0, color(Rgba::rgb(0xBF, 0xD3, 0xF7))), GradientStop::new(1.0, color(Rgba::rgb(0xF4, 0xC9, 0xDF)))],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        pm.fill_rect(Rect::from_xywh(0.0, 0.0, 1920.0, 1080.0).unwrap(), &Paint { shader, ..Default::default() }, t, None);
    }
    let dark = Rgba::rgb(0x33, 0x2B, 0x45);
    let muted = Rgba::rgb(0x8A, 0x84, 0x99);
    let label = |pm: &mut Pixmap, text_value: &str, x: f32, y: f32, size: f32, c: Rgba, bold: bool| {
        let weight = if bold { Weight::Semibold } else { Weight::Regular };
        text::draw_text(pm, weight, size * s, x * s, y * s, text_value, c);
    };

    // Chat window
    let (cx, cy, cw, ch) = (160.0, 110.0, 1000.0, 780.0);
    window(&mut pm, t, cx, cy, cw, ch);
    label(&mut pm, "Messages", cx + 20.0, cy + 11.0, 18.0, Rgba::rgb(0x55, 0x4C, 0x6B), true);
    fill_rect(&mut pm, cx, cy + 46.0, 260.0, ch - 46.0, Rgba::rgb(0xF4, 0xF2, 0xF8), t);
    let contacts = ["Maya", "Study group", "Lina", "Mom", "Jules"];
    let avatars = [Rgba::rgb(0xF4, 0x9A, 0xC1), Rgba::rgb(0x8E, 0xC5, 0xFC), Rgba::rgb(0xB7, 0x9C, 0xF2), Rgba::rgb(0xFF, 0xC8, 0x7A), Rgba::rgb(0x7E, 0xD9, 0xB0)];
    for (i, name) in contacts.iter().enumerate() {
        let y = cy + 76.0 + i as f32 * 78.0;
        fill_ellipse(&mut pm, cx + 22.0, y - 2.0, 44.0, 44.0, avatars[i], t);
        label(&mut pm, name, cx + 80.0, y + 2.0, 22.0, dark, true);
        label(&mut pm, "See you soon!", cx + 80.0, y + 30.0, 16.0, muted, false);
    }
    let messages = [("Can you keep a secret?", false), ("Of course! What is it?", true), ("I got the internship!!", false), ("OMG congratulations!", true), ("Dinner on Friday to celebrate?", false)];
    for (i, (msg, mine)) in messages.iter().enumerate() {
        let width = 26.0 + msg.chars().count() as f32 * 12.5;
        let x = if *mine { cx + cw - 40.0 - width } else { cx + 300.0 };
        let y = cy + 90.0 + i as f32 * 120.0;
        let bubble = if *mine { Rgba::rgb(0x4F, 0x8E, 0xF7) } else { Rgba::rgb(0xEE, 0xEB, 0xF4) };
        fill_rounded(&mut pm, x, y, width, 60.0, 24.0, bubble, t);
        label(&mut pm, msg, x + 20.0, y + 15.0, 22.0, if *mine { Rgba::rgb(255, 255, 255) } else { dark }, false);
    }

    // Email window
    let (mx, my, mw, mh) = (1040.0, 300.0, 760.0, 640.0);
    window(&mut pm, t, mx, my, mw, mh);
    label(&mut pm, "Inbox", mx + 20.0, my + 11.0, 18.0, Rgba::rgb(0x55, 0x4C, 0x6B), true);
    label(&mut pm, "Re: Exam results", mx + 40.0, my + 80.0, 30.0, dark, true);
    label(&mut pm, "From: Prof. Martin", mx + 40.0, my + 128.0, 18.0, muted, false);
    for (i, width) in [640.0, 600.0, 660.0, 420.0, 0.0, 650.0, 610.0, 520.0, 0.0, 300.0].iter().enumerate() {
        if *width > 0.0 {
            fill_rounded(&mut pm, mx + 40.0, my + 190.0 + i as f32 * 38.0, *width, 14.0, 7.0, Rgba::rgb(0xD9, 0xD5, 0xE3), t);
        }
    }

    // BGRA, like a real screen capture.
    pm.pixels().iter().flat_map(|p| [p.blue(), p.green(), p.red(), 255]).collect()
}

fn window(pm: &mut Pixmap, t: Transform, x: f32, y: f32, w: f32, h: f32) {
    fill_rounded(pm, x + 4.0, y + 10.0, w, h, 16.0, Rgba::argb(0x30, 0x2A, 0x1F, 0x45), t);
    fill_rounded(pm, x, y, w, h, 14.0, Rgba::rgb(255, 255, 255), t);
    fill_rounded(pm, x, y, w, 46.0, 14.0, Rgba::rgb(0xF7, 0xF5, 0xFB), t);
    fill_rect(pm, x, y + 14.0, w, 32.0, Rgba::rgb(0xF7, 0xF5, 0xFB), t);
}
