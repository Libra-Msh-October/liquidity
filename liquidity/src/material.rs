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
            refraction: 40.0,
            dispersion: 6.0,
            frost: 16.0,
            splay: 12.0,
            specular: 0.5,
            rim_width: 1.2,
            face: Color::new(0.93, 0.93, 0.95, 0.72),
            tint: Color::new(1.0, 1.0, 1.0, 1.0),
            tint_amount: 0.0,
            dim: 0.0,
            inner_shadow: 0.18,
            flow: 0.15,
            ripple: 0.5,
            thickness: 12.0,
            core: Color::new(0.93, 0.93, 0.95, 0.25),
            gloss: 0.5,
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
            refraction: 44.0,
            dispersion: 7.0,
            frost: 16.0,
            splay: 12.0,
            specular: 0.55,
            rim_width: 1.2,
            face: Color::new(0.93, 0.93, 0.95, 0.70),
            tint: color,
            tint_amount: 0.55,
            dim: 0.0,
            inner_shadow: 0.20,
            flow: 0.2,
            ripple: 0.55,
            thickness: 12.0,
            core: color.with_alpha(0.30),
            gloss: 0.55,
        }
    }

    /// Dock / search chrome over media.
    pub fn clear_bar() -> Self {
        Self {
            refraction: 30.0,
            dispersion: 5.0,
            frost: 10.0,
            splay: 10.0,
            specular: 0.45,
            rim_width: 1.0,
            face: Color::new(0.6, 0.6, 0.62, 0.33),
            tint: Color::new(1.0, 1.0, 1.0, 1.0),
            tint_amount: 0.0,
            dim: 0.15,
            inner_shadow: 0.15,
            flow: 0.2,
            ripple: 0.45,
            thickness: 8.0,
            core: Color::new(0.6, 0.6, 0.62, 0.2),
            gloss: 0.5,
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
            refraction: 30.0,
            dispersion: 4.0,
            frost: 20.0,
            splay: 8.0,
            specular: 0.5,
            rim_width: 2.2,
            face: Color::new(0.93, 0.94, 0.96, 0.82),
            tint: Color::WHITE,
            tint_amount: 0.0,
            dim: 0.0,
            inner_shadow: 0.22,
            flow: 0.08,
            ripple: 0.5,
            thickness: 26.0,
            core: Color::new(0.88, 0.90, 0.94, 0.30),
            gloss: 0.6,
        }
    }

    /// Heavy frost: the backdrop dissolves into soft light.
    pub fn frosted() -> Self {
        Self {
            refraction: 16.0,
            dispersion: 3.0,
            frost: 30.0,
            splay: 6.0,
            specular: 0.25,
            rim_width: 1.6,
            face: Color::new(0.90, 0.92, 0.95, 0.30),
            tint: Color::WHITE,
            tint_amount: 0.0,
            dim: 0.0,
            inner_shadow: 0.16,
            flow: 0.05,
            ripple: 0.4,
            thickness: 14.0,
            core: Color::new(0.95, 0.96, 0.98, 0.40),
            gloss: 0.12,
        }
    }

    /// Smoked glass: dark, glossy, still translucent.
    pub fn smoked() -> Self {
        Self {
            refraction: 30.0,
            dispersion: 5.0,
            frost: 12.0,
            splay: 10.0,
            specular: 0.5,
            rim_width: 1.5,
            face: Color::new(0.08, 0.09, 0.11, 0.72),
            tint: Color::WHITE,
            tint_amount: 0.0,
            dim: 0.0,
            inner_shadow: 0.22,
            flow: 0.2,
            ripple: 0.6,
            thickness: 16.0,
            core: Color::new(0.13, 0.14, 0.18, 0.5),
            gloss: 0.4,
        }
    }

    /// Crystal: almost no frost, strong bend and dispersion, lively flow.
    pub fn crystal() -> Self {
        Self {
            refraction: 95.0,
            dispersion: 18.0,
            frost: 3.0,
            splay: 22.0,
            specular: 0.95,
            rim_width: 1.2,
            face: Color::new(0.95, 0.97, 1.0, 0.06),
            tint: Color::WHITE,
            tint_amount: 0.0,
            dim: 0.0,
            inner_shadow: 0.08,
            flow: 0.55,
            ripple: 0.8,
            thickness: 8.0,
            core: Color::new(1.0, 1.0, 1.0, 0.05),
            gloss: 0.7,
        }
    }

    /// Frosted frost: a thin icy sheet, matte rim.
    pub fn frost() -> Self {
        Self {
            refraction: 12.0,
            dispersion: 2.0,
            frost: 34.0,
            splay: 4.0,
            specular: 0.15,
            rim_width: 2.6,
            face: Color::new(0.97, 0.98, 1.0, 0.26),
            tint: Color::WHITE,
            tint_amount: 0.0,
            dim: 0.0,
            inner_shadow: 0.14,
            flow: 0.03,
            ripple: 0.3,
            thickness: 12.0,
            core: Color::new(0.98, 0.99, 1.0, 0.45),
            gloss: 0.06,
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
