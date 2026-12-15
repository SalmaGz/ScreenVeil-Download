//! Turns a screen snapshot into an unreadable, soft blur entirely in memory.
//!
//! Buffers are 32-bit, 4 bytes per pixel. Only the first three channels are averaged, so the
//! functions work the same for BGRA and RGBA; the fourth channel is always written as 255.

use crate::models::BlurLevel;

/// How each blur level is produced. The snapshot is reduced to roughly `target_width` pixels wide
/// (independent of monitor resolution), box-blurred, then smoothly upscaled. Even "Slight" shrinks
/// normal-size text to ~2 px tall, which makes it unreadable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlurProfile {
    pub target_width: u32,
    pub radius: u32,
    pub passes: u32,
    pub minimum_tint: f64,
}

impl BlurProfile {
    pub fn for_level(level: BlurLevel) -> Self {
        let (target_width, radius, passes, minimum_tint) = match level {
            BlurLevel::Slight => (280, 1, 2, 0.0),
            BlurLevel::Medium => (170, 2, 3, 0.0),
            BlurLevel::Strong => (96, 2, 3, 0.0),
            BlurLevel::Complete => (40, 3, 3, 0.9),
        };
        Self { target_width, radius, passes, minimum_tint }
    }

    /// Downscale factor for a source image of the given width.
    pub fn factor_for(&self, source_width: u32) -> u32 {
        ((source_width as f64 / self.target_width as f64).round() as u32).max(1)
    }
}

/// A small, tightly packed 4-bytes-per-pixel image.
#[derive(Debug, Clone, PartialEq)]
pub struct SmallImage {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PixelError {
    Empty,
    BadFactor,
    BufferTooSmall,
}

/// Averages blocks of pixels so the result is `factor` times smaller.
pub fn downscale(source: &[u8], width: u32, height: u32, stride: usize, factor: u32) -> Result<SmallImage, PixelError> {
    if width == 0 || height == 0 {
        return Err(PixelError::Empty);
    }
    if factor < 1 {
        return Err(PixelError::BadFactor);
    }
    let (w, h) = (width as usize, height as usize);
    if stride < w * 4 || source.len() < stride * (h - 1) + w * 4 {
        return Err(PixelError::BufferTooSmall);
    }

    let out_w = (w / factor as usize).max(1);
    let out_h = (h / factor as usize).max(1);
    let mut result = vec![0u8; out_w * out_h * 4];
    let mut sums = vec![0u64; out_w * 3];
    let mut counts = vec![0u64; out_w];
    let column_start: Vec<usize> = (0..=out_w).map(|ox| ox * w / out_w).collect();

    for oy in 0..out_h {
        sums.iter_mut().for_each(|v| *v = 0);
        counts.iter_mut().for_each(|v| *v = 0);
        let y0 = oy * h / out_h;
        let y1 = (oy + 1) * h / out_h;
        for y in y0..y1 {
            let row = &source[y * stride..y * stride + w * 4];
            for ox in 0..out_w {
                let (x0, x1) = (column_start[ox], column_start[ox + 1]);
                let (mut c0, mut c1, mut c2) = (0u64, 0u64, 0u64);
                for px in row[x0 * 4..x1 * 4].chunks_exact(4) {
                    c0 += px[0] as u64;
                    c1 += px[1] as u64;
                    c2 += px[2] as u64;
                }
                let s = ox * 3;
                sums[s] += c0;
                sums[s + 1] += c1;
                sums[s + 2] += c2;
                counts[ox] += (x1 - x0) as u64;
            }
        }
        for ox in 0..out_w {
            let count = counts[ox].max(1);
            let s = ox * 3;
            let d = (oy * out_w + ox) * 4;
            result[d] = (sums[s] / count) as u8;
            result[d + 1] = (sums[s + 1] / count) as u8;
            result[d + 2] = (sums[s + 2] / count) as u8;
            result[d + 3] = 255;
        }
    }

    Ok(SmallImage { pixels: result, width: out_w as u32, height: out_h as u32 })
}

/// In-place separable box blur. Three passes closely approximate a Gaussian blur.
/// The buffer must be tightly packed (stride = width * 4).
pub fn box_blur(pixels: &mut [u8], width: u32, height: u32, radius: u32, passes: u32) -> Result<(), PixelError> {
    if radius < 1 || passes < 1 || width < 1 || height < 1 {
        return Ok(());
    }
    let (w, h, r) = (width as usize, height as usize, radius as usize);
    if pixels.len() < w * h * 4 {
        return Err(PixelError::BufferTooSmall);
    }
    let mut temp = vec![0u8; w * h * 4];
    for _ in 0..passes {
        blur_axis(pixels, &mut temp, w, h, r, true);
        blur_axis(&temp, pixels, w, h, r, false);
    }
    Ok(())
}

/// One running-sum pass along rows (`horizontal`) or columns. Edges are clamped.
fn blur_axis(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize, horizontal: bool) {
    let window = (r * 2 + 1) as u32;
    let (lines, len) = if horizontal { (h, w) } else { (w, h) };
    let index = |line: usize, i: usize| if horizontal { (line * w + i) * 4 } else { (i * w + line) * 4 };
    for line in 0..lines {
        for c in 0..3 {
            let mut sum: u32 = 0;
            for k in -(r as isize)..=(r as isize) {
                sum += src[index(line, k.clamp(0, len as isize - 1) as usize) + c] as u32;
            }
            for i in 0..len {
                dst[index(line, i) + c] = (sum / window) as u8;
                let add = (i + r + 1).min(len - 1);
                let remove = i.saturating_sub(r);
                sum = sum + src[index(line, add) + c] as u32 - src[index(line, remove) + c] as u32;
            }
        }
        for i in 0..len {
            dst[index(line, i) + 3] = 255;
        }
    }
}

/// The full blur pipeline: shrink, then blur. The caller stretches the result back up smoothly.
pub fn blur_snapshot(source: &[u8], width: u32, height: u32, stride: usize, level: BlurLevel) -> Result<SmallImage, PixelError> {
    let profile = BlurProfile::for_level(level);
    let mut small = downscale(source, width, height, stride, profile.factor_for(width))?;
    box_blur(&mut small.pixels, small.width, small.height, profile.radius, profile.passes)?;
    Ok(small)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, b: u8, g: u8, r: u8) -> Vec<u8> {
        (0..w * h).flat_map(|_| [b, g, r, 255]).collect()
    }

    fn checkerboard(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let v = if (x + y) % 2 == 0 { 255 } else { 0 };
                out.extend_from_slice(&[v, v, v, 255]);
            }
        }
        out
    }

    fn contrast(img: &SmallImage) -> u8 {
        let values: Vec<u8> = img.pixels.chunks_exact(4).map(|p| p[0]).collect();
        values.iter().max().unwrap() - values.iter().min().unwrap()
    }

    #[test]
    fn downscale_produces_expected_size() {
        let img = downscale(&solid(100, 60, 10, 20, 30), 100, 60, 400, 4).unwrap();
        assert_eq!((img.width, img.height), (25, 15));
        assert_eq!(img.pixels.len(), 25 * 15 * 4);
    }

    #[test]
    fn downscale_preserves_uniform_color() {
        let img = downscale(&solid(64, 64, 10, 20, 30), 64, 64, 256, 8).unwrap();
        assert!(img.pixels.chunks_exact(4).all(|p| p == [10, 20, 30, 255]));
    }

    #[test]
    fn downscale_averages_detail_away() {
        let img = downscale(&checkerboard(64, 64), 64, 64, 256, 8).unwrap();
        assert!(img.pixels.chunks_exact(4).all(|p| (p[0] as i32 - 127).abs() <= 1));
    }

    #[test]
    fn downscale_handles_non_divisible_sizes_and_padding() {
        let (w, h, stride) = (37u32, 23u32, 37 * 4 + 12);
        let mut src = vec![0u8; stride * h as usize];
        for y in 0..h as usize {
            for x in 0..w as usize {
                let i = y * stride + x * 4;
                src[i..i + 4].copy_from_slice(&[50, 60, 70, 255]);
            }
            // Padding bytes are garbage and must be ignored.
            for p in &mut src[y * stride + w as usize * 4..(y + 1) * stride] {
                *p = 0xEE;
            }
        }
        let img = downscale(&src, w, h, stride, 5).unwrap();
        assert_eq!((img.width, img.height), (7, 4));
        assert!(img.pixels.chunks_exact(4).all(|p| p == [50, 60, 70, 255]));
    }

    #[test]
    fn downscale_never_returns_an_empty_image() {
        let img = downscale(&solid(3, 2, 1, 2, 3), 3, 2, 12, 50).unwrap();
        assert_eq!((img.width, img.height), (1, 1));
    }

    #[test]
    fn downscale_rejects_bad_input() {
        assert_eq!(downscale(&[], 0, 1, 0, 1), Err(PixelError::Empty));
        assert_eq!(downscale(&[0; 8], 2, 2, 8, 1), Err(PixelError::BufferTooSmall));
        assert_eq!(downscale(&[0; 16], 2, 2, 8, 0), Err(PixelError::BadFactor));
    }

    #[test]
    fn blur_keeps_uniform_images_uniform() {
        let mut px = solid(20, 10, 40, 80, 120);
        box_blur(&mut px, 20, 10, 3, 3).unwrap();
        assert!(px.chunks_exact(4).all(|p| p == [40, 80, 120, 255]));
    }

    #[test]
    fn blur_flattens_contrast() {
        let mut img = SmallImage { pixels: checkerboard(32, 32), width: 32, height: 32 };
        let before = contrast(&img);
        box_blur(&mut img.pixels, 32, 32, 2, 3).unwrap();
        assert!(contrast(&img) < before / 4);
    }

    #[test]
    fn blur_profiles_shrink_text_below_readable_size() {
        // 12 px text on a 1920 px wide screen must end up well under 3 px tall.
        for level in BlurLevel::ALL {
            let profile = BlurProfile::for_level(level);
            let factor = profile.factor_for(1920);
            assert!(12.0 / factor as f64 <= 2.5, "{level:?}");
            // 4K screens are reduced to the same size as 1080p ones.
            assert!((3840 / profile.factor_for(3840)).abs_diff(1920 / factor) <= 30, "{level:?}");
        }
    }

    #[test]
    fn stronger_levels_blur_more() {
        let widths: Vec<u32> = BlurLevel::ALL.iter().map(|l| BlurProfile::for_level(*l).target_width).collect();
        assert!(widths.windows(2).all(|w| w[0] > w[1]));
        assert!(BlurProfile::for_level(BlurLevel::Complete).minimum_tint > 0.5);
    }
}
