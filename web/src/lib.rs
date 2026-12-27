//! Web showcase wrapper: WebGPU where available, WebGL2 otherwise.
//!
//! Build:
//!
//! ```bash
//! rustup target add wasm32-unknown-unknown
//! cargo install wasm-pack
//! wasm-pack build --target web --release
//! python -m http.server
//! # open http://localhost:8000/
//! ```
//!
//! Note: this crate targets `wasm32-unknown-unknown` and is not part of the
//! native workspace. It has not been compiled in this environment (no wasm
//! target installed); treat the glue below as a starting point and expect to
//! adjust feature flags / wgpu web API names when you first build it.

use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use liquidity::{Frame, Glass, Material, Rect, Renderer, Scene};

#[wasm_bindgen]
pub struct LiquidGlass {
    _surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    scene: Scene,
    format: wgpu::TextureFormat,
    content: wgpu::Texture,
    content_view: wgpu::TextureView,
    containers: Vec<liquidity::ContainerId>,
}

#[wasm_bindgen]
impl LiquidGlass {
    pub async fn new(canvas: HtmlCanvasElement, width: u32, height: u32) -> Result<LiquidGlass, JsValue> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|e| JsValue::from_str(&format!("surface: {e}")))?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(|e| JsValue::from_str(&format!("adapter: {e}")))?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("liquidity-web"),
                ..Default::default()
            })
            .await
            .map_err(|e| JsValue::from_str(&format!("device: {e}")))?;

        // Prefer an sRGB-free format so shader math happens in the same encoded
        // space as the colours, matching the native demo.
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width,
            height,
            desired_maximum_frame_latency: 2,
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: vec![format],
        };
        surface.configure(&device, &config);

        let renderer = Renderer::new(&device, format);
        let mut scene = Scene::new();
        scene.add(
            Glass::new(Rect::new(width as f32 * 0.5 - 80.0, height as f32 * 0.4 - 80.0, 160.0, 160.0))
                .material(Material::clear()),
        );

        let content = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("content"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[format],
        });
        // The backdrop the glass refracts. Without it the glass sits over a
        // black void and no refraction or flow is visible.
        let pixels = background_rgba(width, height);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &content,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let content_view = content.create_view(&wgpu::TextureViewDescriptor::default());

        Ok(Self {
            _surface: surface,
            device,
            queue,
            config,
            renderer,
            scene,
            format,
            content,
            content_view,
            containers: Vec::new(),
        })
    }

    pub fn add(&mut self, x: f32, y: f32, w: f32, h: f32, material: &str) -> f64 {
        let material = match material {
            "clear" => Material::clear(),
            "tinted" => Material::tinted(liquidity::Color::BLUE),
            "clear_bar" => Material::clear_bar(),
            _ => Material::regular(),
        };
        let id = self.scene.add(Glass::new(Rect::new(x, y, w, h)).material(material));
        id.0 as f64
    }

    pub fn add_layered(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        material: &str,
        z: u32,
    ) -> f64 {
        let material = match material {
            "clear" => Material::clear(),
            "tinted" => Material::tinted(liquidity::Color::BLUE),
            "clear_bar" => Material::clear_bar(),
            _ => Material::regular(),
        };
        let id = self
            .scene
            .add(Glass::new(Rect::new(x, y, w, h)).material(material).z(z));
        id.0 as f64
    }

    pub fn begin_container(&mut self, spacing: f32, z: u32) -> f64 {
        let id = self.scene.add_container(spacing, z);
        self.containers.push(id);
        (self.containers.len() - 1) as f64
    }

    pub fn add_to_container(
        &mut self,
        container: f64,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        material: &str,
    ) -> f64 {
        let material = match material {
            "clear" => Material::clear(),
            "tinted" => Material::tinted(liquidity::Color::BLUE),
            "clear_bar" => Material::clear_bar(),
            _ => Material::regular(),
        };
        let id = self.scene.add(
            Glass::new(Rect::new(x, y, w, h))
                .material(material)
                .container(self.containers[container as usize]),
        );
        id.0 as f64
    }

    pub fn set_transparency(&mut self, t: f32) {
        self.scene.appearance.transparency = t;
    }

    /// Upload a new backdrop (RGBA8, surface-sized) for the glass to refract.
    ///
    /// Without a real image behind it the glass has nothing to bend, so this
    /// is the difference between "a blur over a void" and Liquid Glass.
    pub fn set_content_pixels(&mut self, pixels: &[u8]) -> Result<(), JsValue> {
        let width = self.config.width;
        let height = self.config.height;
        if width == 0 || height == 0 || pixels.len() < (width * height * 4) as usize {
            return Err(JsValue::from_str("content must be surface-sized RGBA8"));
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.content,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        Ok(())
    }

    /// Resize the surface and the content texture together.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), JsValue> {
        let width = width.max(1);
        let height = height.max(1);
        if self.config.width == width && self.config.height == height {
            return Ok(());
        }
        self.config.width = width;
        self.config.height = height;
        self._surface.configure(&self.device, &self.config);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("content"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[self.format],
        });
        self.content = texture;
        self.content_view = self
            .content
            .create_view(&wgpu::TextureViewDescriptor::default());
        Ok(())
    }

    pub fn set_dark(&mut self, dark: bool) {
        self.scene.appearance.dark = dark;
    }

    pub fn set_pointer(&mut self, x: f32, y: f32) {
        self.scene.pointer_move([x, y]);
    }

    pub fn set_pressed(&mut self, pressed: bool, x: f32, y: f32) {
        self.scene.pointer_move([x, y]);
        if pressed {
            self.scene.pointer_down([x, y]);
        } else {
            self.scene.pointer_up();
        }
    }

    pub fn frame(&mut self, dt: f32) -> Result<bool, JsValue> {
        let current = match self._surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            _ => return Err(JsValue::from_str("no surface texture")),
        };
        let view = current.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("web") });
        let animating = self.scene.update(dt);
        self.renderer.render_layers(
            &self.device,
            &self.queue,
            &mut encoder,
            &Frame {
                content: &self.content_view,
                target: &view,
                content_texture: &self.content,
                target_texture: &current.texture,
                size: (self.config.width, self.config.height),
                scale: 1.0,
                content_changed: false,
            },
            &self.scene,
        );
        self.queue.submit(std::iter::once(encoder.finish()));
        self.queue.present(current);
        let _ = self.format;
        Ok(animating)
    }
}

/// Backdrop under the glass: a gradient, a fine grid, cards and discs, so the
/// refraction and the water ripple have something to bend.
fn background_rgba(width: u32, height: u32) -> Vec<u8> {
    let mut px = vec![0u8; (width as usize) * (height as usize) * 4];
    let discs = [
        (0.18f32, 0.30f32, 0.16f32, [255u8, 255, 255]),
        (0.55, 0.62, 0.20, [20, 24, 40]),
        (0.82, 0.28, 0.13, [255, 120, 60]),
        (0.32, 0.78, 0.15, [80, 200, 255]),
        (0.70, 0.80, 0.12, [255, 60, 120]),
    ];
    let wf = width as f32;
    let hf = height as f32;
    for y in 0..height {
        for x in 0..width {
            let u = x as f32 / wf;
            let v = y as f32 / hf;
            let mut r = 18.0 + 90.0 * u + 60.0 * v;
            let mut g = 30.0 + 60.0 * v + 40.0 * (1.0 - u);
            let mut b = 110.0 + 120.0 * (1.0 - u) + 30.0 * u;
            if (x / 36) % 2 == 0 || (y / 36) % 2 == 0 {
                r += 10.0;
                g += 10.0;
                b += 12.0;
            }
            for &(cx, cy, rad, col) in discs.iter() {
                let dx = x as f32 - cx * wf;
                let dy = y as f32 - cy * hf;
                if dx * dx + dy * dy < (rad * wf) * (rad * wf) {
                    r = col[0] as f32;
                    g = col[1] as f32;
                    b = col[2] as f32;
                }
            }
            let i = ((y as usize) * (width as usize) + x as usize) * 4;
            px[i] = r.clamp(0.0, 255.0) as u8;
            px[i + 1] = g.clamp(0.0, 255.0) as u8;
            px[i + 2] = b.clamp(0.0, 255.0) as u8;
            px[i + 3] = 255;
        }
    }
    px
}

