//! Glass materials. Every field is a knob a design tool would expose; the
//! presets below are tuned against Apple's Liquid Glass figures.

use crate::color::Color;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Material {
    /// How far the backdrop is bent through the bevel, in points.
    pub refraction: f32,
    /// Per-channel spread of the bend, in points.
    pub dispersion: f32,
    /// Frost (background blur) radius in points.
    pub frost: f32,
    /// How far the refraction splays outward at the rim.
    pub splay: f32,
    /// Rim light intensity, 0..1.
    pub specular: f32,
    /// Rim band width in points.
    pub rim_width: f32,
    /// Base translucent face fill.
    pub face: Color,
    /// Stain colour for tinted glass.
    pub tint: Color,
    /// How much the stain shows through, 0..1.
    pub tint_amount: f32,
    /// Dark dimming layer under clear glass over bright media, alpha 0..1.
    pub dim: f32,
    /// Inner rim shadow strength, 0..1.
    pub inner_shadow: f32,
    /// Surface flow strength, 0..1. Drives the time-animated refraction.
    pub flow: f32,
    /// Interaction ripple strength, 0..1. Pointer presses perturb the surface.
    pub ripple: f32,
    /// Perceived thickness in points; affects the core and the edge.
    pub thickness: f32,
    /// Inner core (milky body) colour.
    pub core: Color,
    /// Surface gloss / specular sharpness, 0..1.
    pub gloss: f32,
}

impl Default for Material {
    fn default() -> Self {
        Self::regular()
    }
}

impl Material {
    /// Everyday glass: bars, buttons, menus. Close to opaque, soft colour.
    pub fn regular() -> Self {
        Self {
            refraction: 70.0,
            dispersion: 10.0,
            frost: 5.0,
            splay: 15.0,
            specular: 0.55,
            rim_width: 1.3,
            face: Color::new(0.94, 0.95, 0.97, 0.30),
            tint: Color::new(1.0, 1.0, 1.0, 1.0),
            tint_amount: 0.0,
            dim: 0.0,
            inner_shadow: 0.12,
            flow: 0.20,
            ripple: 0.55,
            thickness: 9.0,
            core: Color::new(0.94, 0.96, 0.98, 0.08),
            gloss: 0.70,
        }
    }

    /// Clear glass: highly translucent, for controls over photos and video.
    pub fn clear() -> Self {
        Self {
            refraction: 70.0,
            dispersion: 10.0,
            frost: 2.0,
            splay: 16.0,
            specular: 0.4,
            rim_width: 1.0,
            face: Color::new(0.9, 0.92, 0.95, 0.10),
            tint: Color::new(1.0, 1.0, 1.0, 1.0),
            tint_amount: 0.0,
            dim: 0.35,
            inner_shadow: 0.10,
            flow: 0.35,
            ripple: 0.6,
            thickness: 6.0,
            core: Color::new(0.9, 0.92, 0.95, 0.12),
            gloss: 0.6,
        }
    }

    /// The one primary action in a group: stained glass, never a solid fill.
    pub fn tinted(color: Color) -> Self {
        Self {
            refraction: 75.0,
            dispersion: 11.0,
            frost: 6.0,
            splay: 15.0,
            specular: 0.55,
            rim_width: 1.3,
            face: Color::new(0.94, 0.95, 0.97, 0.34),
            tint: color,
            tint_amount: 0.55,
            dim: 0.0,
            inner_shadow: 0.13,
            flow: 0.24,
            ripple: 0.60,
            thickness: 9.0,
            core: color.with_alpha(0.12),
            gloss: 0.70,
        }
    }

    /// Dock / search chrome over media.
    pub fn clear_bar() -> Self {
        Self {
            refraction: 55.0,
            dispersion: 8.0,
            frost: 4.0,
            splay: 13.0,
            specular: 0.50,
            rim_width: 1.1,
            face: Color::new(0.72, 0.74, 0.78, 0.16),
            tint: Color::new(1.0, 1.0, 1.0, 1.0),
            tint_amount: 0.0,
            dim: 0.15,
            inner_shadow: 0.10,
            flow: 0.26,
            ripple: 0.50,
            thickness: 6.0,
            core: Color::new(0.72, 0.75, 0.80, 0.08),
            gloss: 0.65,
        }
    }

    /// Fully transparent endpoint, for morphs and fades.
    pub fn identity() -> Self {
        Self {
            refraction: 0.0,
            dispersion: 0.0,
            frost: 0.0,
            splay: 0.0,
            specular: 0.0,
            rim_width: 0.0,
            face: Color::TRANSPARENT,
            tint: Color::TRANSPARENT,
            tint_amount: 0.0,
            dim: 0.0,
            inner_shadow: 0.0,
            flow: 0.0,
            ripple: 0.0,
            thickness: 0.0,
            core: Color::TRANSPARENT,
            gloss: 0.0,
        }
    }

    /// Acrylic sheet: thick, milky body, crisp bevel, gentle gloss. The
    /// backdrop reads as soft colour rather than a picture.
    pub fn acrylic() -> Self {
        Self {
            refraction: 50.0,
            dispersion: 7.0,
            frost: 10.0,
            splay: 11.0,
            specular: 0.50,
            rim_width: 2.0,
            face: Color::new(0.93, 0.94, 0.96, 0.38),
            tint: Color::WHITE,
            tint_amount: 0.0,
            dim: 0.0,
            inner_shadow: 0.14,
            flow: 0.12,
            ripple: 0.55,
            thickness: 18.0,
            core: Color::new(0.88, 0.90, 0.94, 0.12),
            gloss: 0.70,
        }
    }

    /// Heavy frost: the backdrop dissolves into soft light.
    pub fn frosted() -> Self {
        Self {
            refraction: 28.0,
            dispersion: 5.0,
            frost: 20.0,
            splay: 9.0,
            specular: 0.30,
            rim_width: 1.5,
            face: Color::new(0.90, 0.92, 0.95, 0.14),
            tint: Color::WHITE,
            tint_amount: 0.0,
            dim: 0.0,
            inner_shadow: 0.11,
            flow: 0.07,
            ripple: 0.45,
            thickness: 10.0,
            core: Color::new(0.95, 0.96, 0.98, 0.20),
            gloss: 0.22,
        }
    }

    /// Smoked glass: dark, glossy, still translucent.
    pub fn smoked() -> Self {
        Self {
            refraction: 55.0,
            dispersion: 9.0,
            frost: 7.0,
            splay: 13.0,
            specular: 0.55,
            rim_width: 1.4,
            face: Color::new(0.08, 0.09, 0.11, 0.40),
            tint: Color::WHITE,
            tint_amount: 0.0,
            dim: 0.0,
            inner_shadow: 0.14,
            flow: 0.26,
            ripple: 0.65,
            thickness: 12.0,
            core: Color::new(0.13, 0.14, 0.18, 0.22),
            gloss: 0.55,
        }
    }

    /// Crystal: almost no frost, strong bend and dispersion, lively flow.
    pub fn crystal() -> Self {
        Self {
            refraction: 130.0,
            dispersion: 26.0,
            frost: 1.2,
            splay: 26.0,
            specular: 0.80,
            rim_width: 1.2,
            face: Color::new(0.95, 0.97, 1.0, 0.03),
            tint: Color::WHITE,
            tint_amount: 0.0,
            dim: 0.0,
            inner_shadow: 0.05,
            flow: 0.65,
            ripple: 0.90,
            thickness: 6.0,
            core: Color::new(1.0, 1.0, 1.0, 0.02),
            gloss: 0.85,
        }
    }

    /// Frosted frost: a thin icy sheet, matte rim.
    pub fn frost() -> Self {
        Self {
            refraction: 22.0,
            dispersion: 4.0,
            frost: 24.0,
            splay: 7.0,
            specular: 0.22,
            rim_width: 2.4,
            face: Color::new(0.97, 0.98, 1.0, 0.11),
            tint: Color::WHITE,
            tint_amount: 0.0,
            dim: 0.0,
            inner_shadow: 0.10,
            flow: 0.05,
            ripple: 0.35,
            thickness: 9.0,
            core: Color::new(0.98, 0.99, 1.0, 0.22),
            gloss: 0.14,
        }
    }

    /// Apply the iOS 27 transparency slider (0 = ultra clear, 1 = fully
    /// tinted). Dark glass goes near-black, light glass goes white; the
    /// backdrop's saturation is never pulled toward mid grey.
    pub fn at_transparency(&self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let mut m = *self;
        // Interpolate the face between the clear and fully tinted poles while
        // keeping a trace of the stain so edges keep bending.
        let dark = Color::new(0.11, 0.11, 0.12, 1.0);
        let light = Color::new(1.0, 1.0, 1.0, 1.0);
        let pole = mix_color(dark, light, 1.0 - t);
        let target_alpha = 0.70 + 0.25 * t;
        m.face = Color::new(
            mix(self.face.r, pole.r, t * 0.5),
            mix(self.face.g, pole.g, t * 0.5),
            mix(self.face.b, pole.b, t * 0.5),
            (self.face.a + (target_alpha - self.face.a) * t).clamp(0.0, 1.0),
        );
        m.tint_amount = (self.tint_amount * (0.6 + 0.6 * t)).clamp(0.0, 1.0);
        m.frost = self.frost * (1.0 + 0.35 * t);
        m
    }

    /// Opaque fill used when Reduce Transparency is on.
    pub fn opaque(&self, dark: bool) -> Self {
        let mut m = *self;
        m.face = if dark {
            Color::new(0.13, 0.13, 0.14, 1.0)
        } else {
            Color::new(0.95, 0.95, 0.96, 1.0)
        };
        m.frost = self.frost * 2.0;
        m.refraction *= 0.4;
        m
    }

    /// Fade the whole material in or out (materialize / dematerialize).
    pub fn opacity_scaled(&self, opacity: f32) -> Self {
        let o = opacity.clamp(0.0, 1.0);
        let mut m = *self;
        m.face.a *= o;
        m.tint.a *= o;
        m.core.a *= o;
        m.specular *= o;
        m.gloss *= o;
        m.dim *= o;
        m.inner_shadow *= o;
        m.refraction *= o;
        m
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mix_color(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        mix(a.r, b.r, t),
        mix(a.g, b.g, t),
        mix(a.b, b.b, t),
        mix(a.a, b.a, t),
    )
}
