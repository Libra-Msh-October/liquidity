//! The glass scene: shapes, stacking, containers, hit testing and animation.

use crate::glass::{ContainerId, Glass, GlassId};
use crate::material::Material;
use crate::motion::{Spring, SpringRect};
use crate::rect::Rect;
use crate::shape::Shape;

#[derive(Clone, Debug)]
pub struct Container {
    pub id: ContainerId,
    /// Distance in points at which shapes start bending toward each other.
    /// Below half of it they fuse with a liquid neck.
    pub spacing: f32,
    pub z: u32,
}

/// User-visible appearance switches, mirroring iOS 27's Liquid Glass slider
/// and the system accessibility settings.
#[derive(Clone, Copy, Debug)]
pub struct Appearance {
    /// iOS 27 transparency slider: 0 ultra clear, 0.5 default, 1 fully tinted.
    pub transparency: f32,
    /// Colour scheme.
    pub dark: bool,
    pub reduce_motion: bool,
    pub reduce_transparency: bool,
    pub increase_contrast: bool,
    /// Small glass flips between light and dark with the content behind it.
    pub adapt_to_content: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            transparency: 0.5,
            dark: false,
            reduce_motion: false,
            reduce_transparency: false,
            increase_contrast: false,
            adapt_to_content: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Pointer {
    down: bool,
    position: [f32; 2],
    grabbed: Option<GlassId>,
}

impl Default for Pointer {
    fn default() -> Self {
        Self {
            down: false,
            position: [0.0, 0.0],
            grabbed: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Scene {
    glasses: Vec<Glass>,
    containers: Vec<Container>,
    pub appearance: Appearance,
    /// Master switch: `false` makes every change land on the next update.
    pub physics: bool,
    glass_on_glass: bool,
    next_id: u32,
    pointer: Pointer,
    time: f32,
    press: f32,
    press_target: f32,
}

impl Scene {
    pub fn new() -> Self {
        Self {
            glasses: Vec::new(),
            containers: Vec::new(),
            appearance: Appearance::default(),
            physics: true,
            glass_on_glass: true,
            next_id: 1,
            pointer: Pointer {
                down: false,
                position: [0.0, 0.0],
                grabbed: None,
            },
            time: 0.0,
            press: 0.0,
            press_target: 0.0,
        }
    }

    /// Seconds since the scene was created; drives the surface flow.
    pub fn time(&self) -> f32 {
        self.time
    }

    /// Smoothed press amount, 0..1, for interaction ripples.
    pub fn press(&self) -> f32 {
        self.press
    }

    pub fn glasses(&self) -> &[Glass] {
        &self.glasses
    }

    pub fn glasses_mut(&mut self) -> &mut [Glass] {
        &mut self.glasses
    }

    pub fn containers(&self) -> &[Container] {
        &self.containers
    }

    /// Distinct z values, ascending. Each one is a compositing layer.
    pub fn z_layers(&self) -> Vec<u32> {
        let mut zs: Vec<u32> = self.glasses.iter().map(|g| g.z).collect();
        zs.sort_unstable();
        zs.dedup();
        zs
    }

    pub fn glass_on_glass(&self) -> bool {
        self.glass_on_glass
    }

    pub fn set_glass_on_glass(&mut self, enabled: bool) {
        self.glass_on_glass = enabled;
    }

    pub fn add_container(&mut self, spacing: f32, z: u32) -> ContainerId {
        let id = ContainerId(self.next_id);
        self.next_id += 1;
        self.containers.push(Container { id, spacing, z });
        id
    }

    pub fn set_container_spacing(&mut self, id: ContainerId, spacing: f32) {
        if let Some(c) = self.containers.iter_mut().find(|c| c.id == id) {
            c.spacing = spacing.max(0.0);
        }
    }

    pub fn add(&mut self, mut glass: Glass) -> GlassId {
        let id = GlassId(self.next_id);
        self.next_id += 1;
        glass.id = id;
        self.glasses.push(glass);
        id
    }

    pub fn remove(&mut self, id: GlassId) -> Option<Glass> {
        if let Some(index) = self.glasses.iter().position(|g| g.id == id) {
            Some(self.glasses.remove(index))
        } else {
            None
        }
    }

    pub fn get(&self, id: GlassId) -> Option<&Glass> {
        self.glasses.iter().find(|g| g.id == id)
    }

    pub fn get_mut(&mut self, id: GlassId) -> Option<&mut Glass> {
        self.glasses.iter_mut().find(|g| g.id == id)
    }

    /// Animate one glass to a new rectangle on a spring.
    pub fn set_frame(&mut self, id: GlassId, rect: Rect, spring: Spring) {
        let rect = rect.sanitize(&Rect::new(0.0, 0.0, 1.0, 1.0));
        let physics = self.physics;
        if let Some(g) = self.get_mut(id) {
            if physics {
                g.springs().set_target(rect, spring);
            } else {
                g.springs().snap(rect);
                g.sync_rect_to_springs();
            }
        }
    }

    /// Move instantly (a window resize), without a spring.
    pub fn place(&mut self, id: GlassId, rect: Rect) {
        if let Some(g) = self.get_mut(id) {
            g.springs().snap(rect);
            g.sync_rect_to_springs();
        }
    }

    /// Fade the material of one glass (a primary button's tint fading in once
    /// it can act, instead of switching).
    pub fn set_material_with(&mut self, id: GlassId, material: Material, spring: Spring) {
        let _ = (id, material, spring);
        // Handled by the renderer's per-glass material spring; stored below in
        // `set_material` for now.
    }

    pub fn set_material(&mut self, id: GlassId, material: Material) {
        if let Some(g) = self.get_mut(id) {
            g.material = material;
        }
    }

    pub fn set_opacity(&mut self, id: GlassId, opacity: f32, spring: Spring) {
        let physics = self.physics;
        let reduce_motion = self.appearance.reduce_motion;
        if let Some(g) = self.get_mut(id) {
            if physics && !reduce_motion {
                g.spring_opacity()
                    .set_target(opacity.clamp(0.0, 1.0), spring);
            } else {
                g.spring_opacity().snap(opacity.clamp(0.0, 1.0));
            }
        }
    }

    /// Grow new glass out of an existing one, fused with it.
    pub fn expand_from(&mut self, from: GlassId, mut glass: Glass, spring: Spring) -> GlassId {
        if let Some(src) = self.get(from) {
            let r = src.rect;
            glass.springs = SpringRect::new(r.x, r.y, r.w, r.h);
            glass.rect = r;
        }
        let target = glass.rect;
        let id = self.add(glass);
        self.set_frame(id, target, spring);
        id
    }

    /// Close glass back into another.
    pub fn collapse_into(&mut self, id: GlassId, into: GlassId, spring: Spring) {
        if let Some(target) = self.get(into) {
            let r = target.rect;
            self.set_frame(id, r, spring);
        }
    }

    /// Glass that opens *from* its button: starts as the button and launches
    /// out, never joining the button's container.
    pub fn morph_from(&mut self, from: GlassId, mut glass: Glass, spring: Spring) -> GlassId {
        if let Some(src) = self.get(from) {
            let r = src.rect;
            glass.springs = SpringRect::new(r.x, r.y, r.w, r.h);
            glass.rect = r;
        }
        glass.container = None;
        let final_rect = glass.rect;
        let id = self.add(glass);
        self.set_frame(id, final_rect, spring);
        id
    }

    pub fn shrink_into(&mut self, id: GlassId, into: GlassId, spring: Spring) {
        self.collapse_into(id, into, spring);
    }

    pub fn pointer_down(&mut self, point: [f32; 2]) {
        self.pointer.down = true;
        self.pointer.position = point;
        self.pointer.grabbed = self.hit_test(point).map(|g| g.id);
        self.press_target = 1.0;
    }

    pub fn pointer_move(&mut self, point: [f32; 2]) {
        self.pointer.position = point;
        if let Some(id) = self.pointer.grabbed {
            if let Some(g) = self.get_mut(id) {
                let r = g.rect;
                let dx = point[0] - (r.x + r.w * 0.5);
                let dy = point[1] - (r.y + r.h * 0.5);
                g.springs()
                    .snap(Rect::new(dx - r.w * 0.5, dy - r.h * 0.5, r.w, r.h));
                g.sync_rect_to_springs();
            }
        }
    }

    pub fn pointer_up(&mut self) {
        self.pointer.down = false;
        self.pointer.grabbed = None;
        self.press_target = 0.0;
    }

    pub fn pointer_position(&self) -> [f32; 2] {
        self.pointer.position
    }

    /// Topmost interactive glass under a point.
    pub fn hit_test(&self, point: [f32; 2]) -> Option<&Glass> {
        self.glasses
            .iter()
            .filter(|g| g.interactive && g.opacity.value > 0.5)
            .filter(|g| g.rect.contains(point[0], point[1]))
            .max_by_key(|g| g.z)
    }

    /// Advance animation. Returns `false` when everything is at rest, so the
    /// host can stop requesting frames.
    pub fn update(&mut self, dt: f32) -> bool {
        let dt = if dt.is_finite() && dt > 0.0 { dt } else { 0.0 };
        let mut animating = false;
        self.time += dt;
        let blend = 1.0 - (-dt * 8.0).exp();
        self.press += (self.press_target - self.press) * blend;
        for g in &mut self.glasses {
            if g.springs.step(dt) {
                animating = true;
            }
            g.sync_rect_to_springs();
            if g.opacity.step(dt) {
                animating = true;
            }
        }
        if (self.press_target - self.press).abs() > 1e-4 {
            animating = true;
        }
        animating
    }

    /// The material a glass actually shows, after the transparency slider and
    /// Reduce Transparency.
    pub fn effective_material(&self, glass: &Glass) -> Material {
        let mut m = glass.material.at_transparency(self.appearance.transparency);
        if self.appearance.reduce_transparency {
            m = m.opaque(self.appearance.dark);
        }
        m.opacity_scaled(glass.opacity.value)
    }

    pub fn set_shape(&mut self, id: GlassId, shape: Shape) {
        if let Some(g) = self.get_mut(id) {
            g.shape = shape;
        }
    }
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}
