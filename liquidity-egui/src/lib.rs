//! egui integration for `liquidity`.
//!
//! `GlassPainter` owns a [`liquidity::Scene`] and a [`liquidity::Renderer`];
//! you feed it egui's content texture and it composites the glass on top. The
//! `GlassPanel` / `GlassButton` helpers register a shape and lay out egui
//! content in the same area.
//!
//! Layering: egui content is the *content* the glass refracts. Text and icons
//! that must sit above the glass (vibrancy) should be drawn in a second egui
//! pass after [`GlassPainter::render`].

pub mod components;

use egui::{Align, Layout, Rect as EguiRect, Ui, UiBuilder};
use liquidity::{Frame, Glass, Material, Rect, Renderer, Scene, Shape};

pub use components::GlassUi;

/// Owns the glass scene and renders it over egui's content.
pub struct GlassPainter {
    renderer: Renderer,
    scene: Scene,
}

impl GlassPainter {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            renderer: Renderer::new(device, format),
            scene: Scene::new(),
        }
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    pub fn scene_mut(&mut self) -> &mut Scene {
        &mut self.scene
    }

    pub fn update(&mut self, dt: f32) -> bool {
        self.scene.update(dt)
    }

    /// Composite the glass into `frame.target`, refracting `frame.content`.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
    ) {
        self.renderer
            .render(device, queue, encoder, frame, &self.scene);
    }

    /// Composite every z-layer, so upper glass refracts the composited lower
    /// glass instead of the raw content.
    pub fn render_layers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
    ) {
        self.renderer
            .render_layers(device, queue, encoder, frame, &self.scene);
    }
}

fn to_egui_rect(rect: Rect) -> EguiRect {
    EguiRect::from_min_max(
        egui::pos2(rect.x, rect.y),
        egui::pos2(rect.x + rect.w, rect.y + rect.h),
    )
}

/// A glass surface that also lays out egui content in its area.
pub struct GlassPanel {
    rect: Rect,
    material: Material,
    shape: Shape,
    z: u32,
    interactive: bool,
}

impl GlassPanel {
    pub fn new(rect: Rect) -> Self {
        Self {
            rect,
            material: Material::regular(),
            shape: Shape::Rounded((rect.w.min(rect.h) * 0.5).min(22.0)),
            z: 0,
            interactive: false,
        }
    }

    pub fn material(mut self, material: Material) -> Self {
        self.material = material;
        self
    }

    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }

    pub fn z(mut self, z: u32) -> Self {
        self.z = z;
        self
    }

    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// Register the glass and lay out `add_contents` inside it.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        painter: &mut GlassPainter,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> egui::InnerResponse<R> {
        painter.scene_mut().add(
            Glass::new(self.rect)
                .material(self.material)
                .shape(self.shape)
                .z(self.z)
                .interactive(self.interactive),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(to_egui_rect(self.rect))
                .layout(Layout::top_down(Align::Center)),
            add_contents,
        )
    }
}

/// A labelled glass button. Register with `GlassPainter`, then drive it from
/// your own input code or use the returned response.
pub struct GlassButton {
    panel: GlassPanel,
}

impl GlassButton {
    pub fn new(rect: Rect) -> Self {
        Self {
            panel: GlassPanel::new(rect).interactive(true),
        }
    }

    pub fn material(mut self, material: Material) -> Self {
        self.panel = self.panel.material(material);
        self
    }

    pub fn shape(mut self, shape: Shape) -> Self {
        self.panel = self.panel.shape(shape);
        self
    }

    pub fn z(mut self, z: u32) -> Self {
        self.panel = self.panel.z(z);
        self
    }

    pub fn show<R>(
        self,
        ui: &mut Ui,
        painter: &mut GlassPainter,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> egui::InnerResponse<R> {
        self.panel.show(ui, painter, add_contents)
    }
}
