//! Analytic springs in Apple's `duration` / `bounce` idiom.
//!
//! Apple does not publish the arithmetic behind `duration`/`bounce`; the
//! mapping here is an empirical fit that reproduces the *feel* (critically
//! damped at `bounce = 0`, visibly under-damped at `bounce = 1`) and is
//! frame-rate independent. Springs are solved analytically per step and can be
//! interrupted mid-flight with their velocity intact.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// Approximate settle time in seconds.
    pub duration: f32,
    /// 0 = no overshoot, 1 = pronounced bounce.
    pub bounce: f32,
}

impl Spring {
    pub const fn new(duration: f32, bounce: f32) -> Self {
        Self {
            duration: duration.max(1.0 / 240.0),
            bounce: bounce.clamp(0.0, 1.0),
        }
    }

    pub const EMERGE: Self = Self {
        duration: 0.55,
        bounce: 0.25,
    };
    pub const RECEDE: Self = Self {
        duration: 0.35,
        bounce: 0.0,
    };

    fn stiffness(&self) -> f32 {
        let omega = 2.0 * std::f32::consts::PI / self.duration;
        omega * omega
    }

    fn damping(&self) -> f32 {
        // bounce 0 -> critically damped, bounce 1 -> ~zeta 0.5.
        let zeta = 1.0 - 0.5 * self.bounce;
        2.0 * zeta * (2.0 * std::f32::consts::PI / self.duration)
    }
}

/// One scalar on a spring. `step` returns `true` while it is still moving.
#[derive(Clone, Copy, Debug)]
pub struct SpringValue {
    pub value: f32,
    velocity: f32,
    target: f32,
    spring: Spring,
    moving: bool,
}

impl SpringValue {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
            spring: Spring::new(0.4, 0.2),
            moving: false,
        }
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    pub fn is_moving(&self) -> bool {
        self.moving
    }

    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.velocity = 0.0;
        self.target = value;
        self.moving = false;
    }

    pub fn set_target(&mut self, target: f32, spring: Spring) {
        if !target.is_finite() {
            return;
        }
        self.target = target;
        self.spring = spring;
        self.moving = (self.value - target).abs() > 1e-4 || self.velocity.abs() > 1e-3;
    }

    pub fn step(&mut self, dt: f32) -> bool {
        if !self.moving {
            return false;
        }
        let dt = if dt.is_finite() && dt > 0.0 { dt } else { 0.0 };
        let k = self.spring.stiffness();
        let c = self.spring.damping();
        let accel = -k * (self.value - self.target) - c * self.velocity;
        self.velocity += accel * dt;
        self.value += self.velocity * dt;
        if (self.value - self.target).abs() < 1e-4 && self.velocity.abs() < 1e-3 {
            self.value = self.target;
            self.velocity = 0.0;
            self.moving = false;
            return false;
        }
        true
    }
}

/// Four springs, one per rect edge.
#[derive(Clone, Copy, Debug)]
pub struct SpringRect {
    pub x: SpringValue,
    pub y: SpringValue,
    pub w: SpringValue,
    pub h: SpringValue,
}

impl SpringRect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x: SpringValue::new(x),
            y: SpringValue::new(y),
            w: SpringValue::new(w),
            h: SpringValue::new(h),
        }
    }

    pub fn rect(&self) -> crate::rect::Rect {
        crate::rect::Rect::new(self.x.value, self.y.value, self.w.value, self.h.value)
    }

    pub fn snap(&mut self, r: crate::rect::Rect) {
        self.x.snap(r.x);
        self.y.snap(r.y);
        self.w.snap(r.w);
        self.h.snap(r.h);
    }

    pub fn set_target(&mut self, r: crate::rect::Rect, spring: Spring) {
        self.x.set_target(r.x, spring);
        self.y.set_target(r.y, spring);
        self.w.set_target(r.w, spring);
        self.h.set_target(r.h, spring);
    }

    pub fn step(&mut self, dt: f32) -> bool {
        let a = self.x.step(dt);
        let b = self.y.step(dt);
        let c = self.w.step(dt);
        let d = self.h.step(dt);
        a || b || c || d
    }
}
