//! A single piece of glass and its animation state.

use crate::material::Material;
use crate::motion::{SpringRect, SpringValue};
use crate::rect::Rect;
use crate::shape::Shape;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GlassId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ContainerId(pub u32);

#[derive(Clone, Debug)]
pub struct Glass {
    pub id: GlassId,
    /// Current, animated rectangle in points.
    pub rect: Rect,
    pub shape: Shape,
    pub material: Material,
    /// Stacking order; higher sits on top.
    pub z: u32,
    pub container: Option<ContainerId>,
    pub interactive: bool,
    /// 0..1 materialize presence (0 = fully dematerialized).
    pub opacity: SpringValue,
    /// 0..1 press feedback.
    pub press: f32,
    pub(crate) springs: SpringRect,
}

impl Glass {
    pub fn new(rect: Rect) -> Self {
        Self {
            id: GlassId(u32::MAX),
            rect,
            shape: Shape::Rounded((rect.w.min(rect.h) * 0.5).min(22.0)),
            material: Material::regular(),
            z: 0,
            container: None,
            interactive: false,
            opacity: SpringValue::new(1.0),
            press: 0.0,
            springs: SpringRect::new(rect.x, rect.y, rect.w, rect.h),
        }
    }

    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }

    pub fn material(mut self, material: Material) -> Self {
        self.material = material;
        self
    }

    pub fn z(mut self, z: u32) -> Self {
        self.z = z;
        self
    }

    pub fn container(mut self, container: ContainerId) -> Self {
        self.container = Some(container);
        self
    }

    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity.snap(opacity);
        self
    }

    pub fn radius(&self) -> f32 {
        self.shape.radius(self.rect)
    }

    pub(crate) fn springs(&mut self) -> &mut SpringRect {
        &mut self.springs
    }

    pub(crate) fn spring_opacity(&mut self) -> &mut SpringValue {
        &mut self.opacity
    }

    pub(crate) fn sync_rect_to_springs(&mut self) {
        self.rect = self.springs.rect();
    }
}
