//! Glass outlines and their signed distance functions.

use crate::rect::Rect;

/// Corner geometry. `Rounded` is Apple's continuous corner (squircle) with
/// Figma smoothing at 60 %, which is what Apple's kit uses for every control.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Quarter-circle corners, radius = half the short side (a capsule/pill).
    Circular,
    /// Apple continuous corner, radius in points.
    Rounded(f32),
    /// Continuous corner with an explicit Figma smoothing value (0..100).
    Smooth { radius: f32, smoothing: f32 },
}

impl Shape {
    pub const fn rounded(radius: f32) -> Self {
        Shape::Rounded(radius)
    }

    /// The effective corner radius for a given rect, clamped to half the short
    /// side.
    pub fn radius(&self, rect: Rect) -> f32 {
        let max_r = rect.w.min(rect.h) * 0.5;
        match *self {
            Shape::Circular => max_r,
            Shape::Rounded(r) => r.clamp(0.0, max_r),
            Shape::Smooth { radius, .. } => radius.clamp(0.0, max_r),
        }
    }

    pub fn smoothing(&self) -> f32 {
        match *self {
            Shape::Circular => 0.0,
            Shape::Rounded(_) => 60.0,
            Shape::Smooth { smoothing, .. } => smoothing,
        }
    }
}

/// Signed distance to a rounded rectangle. `p` is relative to the centre,
/// `half` is the half-size, `r` the corner radius.
pub fn sd_round_box(px: f32, py: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = px.abs() - bx + r;
    let qy = py.abs() - by + r;
    let ax = qx.max(0.0);
    let ay = qy.max(0.0);
    let outside = (ax * ax + ay * ay).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

/// Signed distance from a point in *local* coordinates (origin at the rect
/// centre) to the shape outline. Negative inside.
pub fn sd_shape(px: f32, py: f32, rect: Rect, shape: Shape) -> f32 {
    let half = [rect.w * 0.5, rect.h * 0.5];
    let r = shape.radius(rect);
    sd_round_box(px, py, half[0], half[1], r)
}

/// Outward normalised gradient of the rounded-box SDF (for refraction).
pub fn sd_gradient(px: f32, py: f32, rect: Rect, shape: Shape) -> [f32; 2] {
    let e = 0.5;
    let d = sd_shape(px, py, rect, shape);
    let dx = sd_shape(px + e, py, rect, shape) - d;
    let dy = sd_shape(px, py + e, rect, shape) - d;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-6 {
        [0.0, 0.0]
    } else {
        [dx / len, dy / len]
    }
}
