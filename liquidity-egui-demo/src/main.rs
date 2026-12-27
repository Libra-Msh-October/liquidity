//! Example: egui + wgpu + liquidity desktop glass components.
//!
//! Run with:
//!
//! ```bash
//! cargo run -p liquidity-egui-demo
//! ```
//!
//! The window shows a procedural wallpaper, a layer of Liquid Glass components
//! drawn by `liquidity`, and egui's own widgets on top. Drag the slider, flip
//! the toggle, switch tabs and hover the dock.

#![allow(deprecated)]

use std::sync::Arc;
use std::time::Instant;

use egui_wgpu::ScreenDescriptor;
use liquidity::desktop;
use liquidity::{Frame, Rect};
use liquidity_egui::{GlassPainter, GlassUi};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut image_path: Option<String> = None;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--image" | "-i" => {
                i += 1;
                if i < args.len() {
                    image_path = Some(args[i].clone());
                }
            }
            other => {
                if !other.starts_with('-') {
                    image_path = Some(other.to_string());
                }
            }
        }
        i += 1;
    }
    let event_loop = EventLoop::new()?;
    let mut app = App {
        image_path,
        ..Default::default()
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}

#[derive(Default)]
struct App {
    window: Option<Arc<Window>>,
    state: Option<State>,
    image_path: Option<String>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("Liquidity · egui desktop")
                        .with_inner_size(LogicalSize::new(1120.0, 760.0)),
                )
                .expect("window"),
        );
        let state = pollster::block_on(State::new(
            window.clone(),
            self.image_path.as_deref(),
        ));
        self.window = Some(window.clone());
        self.state = Some(state);
        window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(state) = self.state.as_mut() else {
            return;
        };
        if let Some(window) = &self.window {
            let response = state.egui_state.on_window_event(window, &event);
            if response.repaint {
                window.request_redraw();
            }
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                state.resize(size.width, size.height);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                state.draw();
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }
}

struct State {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
    painter: GlassPainter,
    background: wgpu::Texture,
    background_view: wgpu::TextureView,
    scale: f32,
    last: Instant,
    image_path: Option<String>,
    slider: f32,
    toggle: bool,
    tab: usize,
    progress: f32,
}

impl State {
    async fn new(window: Arc<Window>, image_path: Option<&str>) -> Self {
        let size = window.inner_size();
        let scale = desktop::render_scale(window.scale_factor());

        let instance = desktop::create_instance();
        let surface = instance
            .create_surface(window.clone())
            .expect("surface");
        let bundle = desktop::init_device(&instance, Some(&surface), "liquidity-egui-demo")
            .await
            .expect("device");
        let capabilities = surface.get_capabilities(&bundle.adapter);
        let config = desktop::configure_surface(
            &capabilities,
            (size.width.max(1), size.height.max(1)),
            wgpu::PresentMode::AutoVsync,
        );
        surface.configure(&bundle.device, &config);

        let egui_ctx = egui::Context::default();
        egui_ctx.set_visuals(egui::Visuals::dark());
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            window.as_ref(),
            Some(scale),
            None,
            None,
        );
        let egui_renderer = egui_wgpu::Renderer::new(
            &bundle.device,
            config.format,
            egui_wgpu::RendererOptions::default(),
        );
        let painter = GlassPainter::new(&bundle.device, config.format);
        let (background, background_view) =
            make_background(
                &bundle.device,
                &bundle.queue,
                config.width,
                config.height,
                image_path,
            );

        Self {
            window,
            surface,
            device: bundle.device,
            queue: bundle.queue,
            config,
            egui_ctx,
            egui_state,
            egui_renderer,
            painter,
            background,
            background_view,
            scale,
            last: Instant::now(),
            image_path: image_path.map(str::to_owned),
            slider: 0.42,
            toggle: true,
            tab: 0,
            progress: 0.35,
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        if desktop::resize(&mut self.config, width, height) {
            self.surface.configure(&self.device, &self.config);
            let (background, background_view) =
                make_background(
                    &self.device,
                    &self.queue,
                    self.config.width,
                    self.config.height,
                    self.image_path.as_deref(),
                );
            self.background = background;
            self.background_view = background_view;
        }
    }

    fn draw(&mut self) {
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.painter.update(dt);

        // --- egui pass -------------------------------------------------
        let window = self.window.clone();
        let raw_input = self.egui_state.take_egui_input(window.as_ref());
        let (width, height) = (self.config.width, self.config.height);
        let ctx = self.egui_ctx.clone();
        let mut full_output = ctx.run_ui(raw_input, |ui| {
            self.build_ui(ui);
        });
        self.egui_state
            .handle_platform_output(self.window.as_ref(), full_output.platform_output);
        println!(
            "egui textures: {} set, {} free",
            full_output.textures_delta.set.len(),
            full_output.textures_delta.free.len()
        );

        let clipped = self
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);
        let screen = ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: self.scale,
        };
        for (id, deltas) in &full_output.textures_delta.set {
            for delta in deltas.iter() {
                println!(
                    "  texture {:?} {}x{} pos={:?}",
                    id,
                    delta.image.width(),
                    delta.image.height(),
                    delta.pos
                );
                self.egui_renderer
                    .update_texture(&self.device, &self.queue, *id, delta);
            }
        }

        // --- wgpu pass -------------------------------------------------
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            _ => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("liquidity-egui-demo"),
            });

        // Glass is composited over the wallpaper first.
        if !std::env::var("LIQ_NO_GLASS").is_ok() {
            self.painter.render_layers(
                &self.device,
                &self.queue,
                &mut encoder,
                &Frame {
                    content: &self.background_view,
                    target: &view,
                    content_texture: &self.background,
                    target_texture: &frame.texture,
                    size: (width, height),
                    scale: self.scale,
                    content_changed: true,
                },
            );
        }

        // egui is drawn on top, so labels stay crisp above the glass.
        let mut free = self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &clipped,
            &screen,
        );
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if std::env::var("LIQ_NO_GLASS").is_ok() {
                            wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
                .forget_lifetime();
            self.egui_renderer.render(&mut pass, &clipped, &screen);
        }
        free.push(encoder.finish());
        self.queue.submit(free);
        self.queue.present(frame);

        let freed: Vec<egui::TextureId> = full_output
            .textures_delta
            .free
            .iter()
            .copied()
            .collect();
        for texture in freed {
            self.egui_renderer.free_texture(&texture);
        }
        full_output.textures_delta.clear();
    }

    fn build_ui(&mut self, ui: &mut egui::Ui) {
        let screen = ui.max_rect();
        let w = screen.width();
        let h = screen.height();
        let mut glass = GlassUi::new(&mut self.painter);

        // Top toolbar.
        let toolbar = Rect::new(24.0, 20.0, w - 48.0, 56.0);
        glass.toolbar(ui, toolbar, &["Files", "Photos", "Music", "Settings"]);

        // Left panel.
        let panel = Rect::new(24.0, 96.0, 340.0, h - 216.0);
        glass.card(ui, panel, |ui| {
            ui.add_space(4.0);
            ui.heading("Appearance");
            ui.add_space(6.0);
            ui.label("Liquid Glass controls");
            ui.add_space(18.0);
            ui.label("Slider");
        });
        glass.slider(
            ui,
            egui::Id::new("opacity"),
            Rect::new(48.0, 250.0, 292.0, 22.0),
            &mut self.slider,
            (0.0, 1.0),
        );
        glass.label(ui, egui::pos2(48.0, 286.0), "Transparency", 12.0);

        glass.list_row(
            ui,
            egui::Id::new("row-1"),
            Rect::new(40.0, 320.0, 308.0, 44.0),
            "Reduce motion",
            false,
        );
        glass.toggle(
            ui,
            egui::Id::new("toggle"),
            Rect::new(300.0, 328.0, 44.0, 28.0),
            &mut self.toggle,
        );

        glass.tabs(
            ui,
            egui::Id::new("tabs"),
            Rect::new(40.0, 392.0, 308.0, 40.0),
            &["Regular", "Clear", "Tinted"],
            &mut self.tab,
        );

        glass.progress_bar(ui, Rect::new(40.0, 456.0, 308.0, 14.0), self.progress);
        glass.label(ui, egui::pos2(40.0, 480.0), "Rendering progress", 12.0);

        // Right card.
        let right = Rect::new(392.0, 96.0, w - 416.0, h - 216.0);
        glass.card(ui, right, |ui| {
            ui.heading("About");
            ui.label("Drag the slider, flip the toggle, switch tabs.");
        });

        // Bottom dock.
        let dock = Rect::new(24.0, h - 100.0, w - 48.0, 76.0);
        glass.dock(ui, dock, &["⌘", "◐", "▣", "◈", "✦"]);
    }
}

/// Build the backdrop the glass refracts. Prefers a real image; falls back to
/// a procedural mesh gradient so the demo still works with no assets.
fn make_background(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    image_path: Option<&str>,
) -> (wgpu::Texture, wgpu::TextureView) {
    let pixels = match image_path.and_then(|path| image::open(path).ok()) {
        Some(img) => img
            .resize_exact(width, height, image::imageops::FilterType::Triangle)
            .to_rgba8()
            .into_raw(),
        None => procedural_background(width, height),
    };

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("wallpaper"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[wgpu::TextureFormat::Rgba8Unorm],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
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
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// Procedural mesh gradient: the fallback backdrop when no image is supplied.
fn procedural_background(width: u32, height: u32) -> Vec<u8> {
    let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];
    let blobs: [(f32, f32, f32, [f32; 3]); 5] = [
        (0.14, 0.16, 0.42, [0.55, 0.88, 0.28]),
        (0.86, 0.14, 0.44, [0.20, 0.58, 1.00]),
        (0.88, 0.84, 0.46, [0.58, 0.30, 1.00]),
        (0.16, 0.86, 0.42, [1.00, 0.42, 0.34]),
        (0.50, 0.50, 0.48, [0.12, 0.34, 0.85]),
    ];
    let wf = width as f32;
    let hf = height as f32;
    for y in 0..height {
        for x in 0..width {
            let u = x as f32 / wf;
            let v = y as f32 / hf;
            let mut r = 0.055 + 0.070 * u + 0.040 * v;
            let mut g = 0.075 + 0.055 * v + 0.030 * (1.0 - u);
            let mut b = 0.150 + 0.120 * (1.0 - u) + 0.060 * u;
            for &(cx, cy, rad, col) in blobs.iter() {
                let dx = (u - cx) * (wf / hf).max(1.0);
                let dy = v - cy;
                let d = (dx * dx + dy * dy).sqrt();
                let w = (1.0 - (d / rad).clamp(0.0, 1.0)).powi(2);
                r += col[0] * w * 0.55;
                g += col[1] * w * 0.55;
                b += col[2] * w * 0.55;
            }
            let i = ((y as usize) * (width as usize) + x as usize) * 4;
            pixels[i] = (r.clamp(0.0, 1.0) * 255.0) as u8;
            pixels[i + 1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
            pixels[i + 2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
            pixels[i + 3] = 255;
        }
    }
    pixels
}
