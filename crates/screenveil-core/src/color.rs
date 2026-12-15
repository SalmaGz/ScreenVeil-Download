//! Parses and formats `#RGB`, `#RRGGBB` and `#AARRGGBB` colors.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rgba {
    pub a: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { a: 255, r, g, b }
    }

    pub const fn argb(a: u8, r: u8, g: u8, b: u8) -> Self {
        Self { a, r, g, b }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// Parses a hex color, returning `None` for anything that isn't one.
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.trim().trim_start_matches('#');
        if hex.is_empty() || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        let nibble = |i: usize| u8::from_str_radix(&hex[i..i + 1], 16).ok().map(|v| v * 17);
        match hex.len() {
            3 => Some(Self::rgb(nibble(0)?, nibble(1)?, nibble(2)?)),
            6 => Some(Self::rgb(byte(0)?, byte(2)?, byte(4)?)),
            8 => Some(Self::argb(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
            _ => None,
        }
    }

    /// Parses `text`, or returns `fallback` when it isn't a color.
    pub fn parse_or(text: &str, fallback: Rgba) -> Self {
        Self::parse(text).unwrap_or(fallback)
    }

    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            format!("#{:02X}{:02X}{:02X}{:02X}", self.a, self.r, self.g, self.b)
        }
    }

    /// Returns a canonical hex string, or `fallback` when the text isn't a color.
    pub fn normalize(text: &str, fallback: &str) -> String {
        Self::parse(text).map(Self::to_hex).unwrap_or_else(|| fallback.to_string())
    }

    /// Relative luminance (0 = black, 1 = white).
    pub fn luminance(self) -> f64 {
        fn channel(v: u8) -> f64 {
            let c = v as f64 / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }

    pub fn is_light(self) -> bool {
        self.luminance() > 0.45
    }

    pub fn lerp(self, other: Rgba, t: f64) -> Rgba {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t).round() as u8;
        Rgba::argb(mix(self.a, other.a), mix(self.r, other.r), mix(self.g, other.g), mix(self.b, other.b))
    }

    /// Hue in degrees (0–360).
    pub fn hue(self) -> f64 {
        let (r, g, b) = (self.r as f64 / 255.0, self.g as f64 / 255.0, self.b as f64 / 255.0);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        if delta < 1e-6 {
            return 0.0;
        }
        let hue = if max == r {
            ((g - b) / delta) % 6.0
        } else if max == g {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        } * 60.0;
        if hue < 0.0 {
            hue + 360.0
        } else {
            hue
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_colors() {
        assert_eq!(Rgba::parse("#FFF"), Some(Rgba::argb(255, 255, 255, 255)));
        assert_eq!(Rgba::parse("e58fb8"), Some(Rgba::argb(255, 0xE5, 0x8F, 0xB8)));
        assert_eq!(Rgba::parse("#80112233"), Some(Rgba::argb(0x80, 0x11, 0x22, 0x33)));
    }

    #[test]
    fn rejects_bad_colors() {
        for bad in ["", "pink", "#12345", "#", "#ééé"] {
            assert_eq!(Rgba::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn formats_and_normalizes() {
        assert_eq!(Rgba::rgb(0xE5, 0x8F, 0xB8).to_hex(), "#E58FB8");
        assert_eq!(Rgba::argb(0x80, 1, 2, 3).to_hex(), "#80010203");
        assert_eq!(Rgba::normalize("fff", "#000000"), "#FFFFFF");
        assert_eq!(Rgba::normalize("nope", "#000000"), "#000000");
    }

    #[test]
    fn luminance_extremes() {
        assert!(Rgba::rgb(255, 255, 255).is_light());
        assert!(!Rgba::rgb(0, 0, 0).is_light());
    }
}
