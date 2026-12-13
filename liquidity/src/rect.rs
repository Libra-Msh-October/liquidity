//! Axis-aligned rectangles in points, top-left origin.

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn min_x(&self) -> f32 {
        self.x
    }
    pub const fn min_y(&self) -> f32 {
        self.y
    }
    pub const fn max_x(&self) -> f32 {
        self.x + self.w
    }
    pub const fn max_y(&self) -> f32 {
        self.y + self.h
    }
    pub const fn mid_x(&self) -> f32 {
        self.x + self.w * 0.5
    }
    pub const fn mid_y(&self) -> f32 {
        self.y + self.h * 0.5
    }
    pub const fn width(&self) -> f32 {
        self.w
    }
    pub const fn height(&self) -> f32 {
        self.h
    }
    pub fn center(&self) -> [f32; 2] {
        [self.mid_x(), self.mid_y()]
    }

    /// Shortest distance from a point to the rectangle (0 when inside).
    pub fn distance_to(&self, px: f32, py: f32) -> f32 {
        let dx = if px < self.min_x() {
            self.min_x() - px
        } else if px > self.max_x() {
            px - self.max_x()
        } else {
            0.0
        };
        let dy = if py < self.min_y() {
            self.min_y() - py
        } else if py > self.max_y() {
            py - self.max_y()
        } else {
            0.0
        };
        (dx * dx + dy * dy).sqrt()
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.min_x() && px <= self.max_x() && py >= self.min_y() && py <= self.max_y()
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    pub fn inset(&self, d: f32) -> Self {
        Self {
            x: self.x + d,
            y: self.y + d,
            w: (self.w - 2.0 * d).max(0.0),
            h: (self.h - 2.0 * d).max(0.0),
        }
    }

    pub fn union(&self, other: &Self) -> Self {
        let x0 = self.min_x().min(other.min_x());
        let y0 = self.min_y().min(other.min_y());
        let x1 = self.max_x().max(other.max_x());
        let y1 = self.max_y().max(other.max_y());
        Self::new(x0, y0, x1 - x0, y1 - y0)
    }

    /// Non-finite components are replaced by `fallback` so a bad input is
    /// absorbed instead of poisoning the whole scene.
    pub fn sanitize(&self, fallback: &Self) -> Self {
        Self {
            x: if self.x.is_finite() {
                self.x
            } else {
                fallback.x
            },
            y: if self.y.is_finite() {
                self.y
            } else {
                fallback.y
            },
            w: if self.w.is_finite() {
                self.w
            } else {
                fallback.w
            },
            h: if self.h.is_finite() {
                self.h
            } else {
                fallback.h
            },
        }
    }
}
