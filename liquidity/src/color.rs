//! Linear-space RGBA colour, `f32` per channel, ready for a uniform buffer.

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self::new(r, g, b, 1.0)
    }

    /// Linear-space RGBA from already-linear `f32` values.
    pub const fn from_linear(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self::new(r, g, b, a)
    }

    pub const TRANSPARENT: Self = Self::new(0.0, 0.0, 0.0, 0.0);
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);

    pub const BLUE: Self = Self::new(0.0, 0.478, 1.0, 1.0);
    pub const GREEN: Self = Self::new(0.149, 0.772, 0.282, 1.0);
    pub const RED: Self = Self::new(1.0, 0.231, 0.188, 1.0);
    pub const ORANGE: Self = Self::new(1.0, 0.584, 0.0, 1.0);
    pub const PURPLE: Self = Self::new(0.686, 0.322, 0.87, 1.0);
    pub const TEAL: Self = Self::new(0.188, 0.69, 0.78, 1.0);
    pub const PINK: Self = Self::new(1.0, 0.176, 0.333, 1.0);
    pub const YELLOW: Self = Self::new(1.0, 0.8, 0.0, 1.0);

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    pub fn premultiplied(self) -> Self {
        Self {
            r: self.r * self.a,
            g: self.g * self.a,
            b: self.b * self.a,
            a: self.a,
        }
    }

    /// sRGB 0-255 bytes to linear float.
    pub fn from_srgb_u8(r: u8, g: u8, b: u8, a: u8) -> Self {
        fn lin(v: u8) -> f32 {
            let s = v as f32 / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        Self::new(lin(r), lin(g), lin(b), a as f32 / 255.0)
    }

    /// Relative luminance (WCAG), channels linear.
    pub fn luminance(&self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }
}

/// WCAG contrast ratio between two opaque colours.
pub fn contrast_ratio(a: Color, b: Color) -> f32 {
    let la = a.luminance();
    let lb = b.luminance();
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}
