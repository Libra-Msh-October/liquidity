//! Interactive Liquid Glass demo: winit + wgpu + `liquidity`.

use std::sync::Arc;
use std::time::Instant;

use liquidity::{Frame, Glass, Material, Rect, Renderer, Scene, Shape};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[derive(Default)]
struct App {
    window: Option<Arc<Window>>,
    state: Option<State>,
    image_path: Option<String>,
}

fn main() {
    let image_path = std::env::args().nth(1);
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        image_path,
        ..Default::default()
    };
    event_loop.run_app(&mut app).expect("app");
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let window = Arc::new(
            event_loop
                .create_window(Window::default_attributes())
                .expect("window"),
        );
        let state = pollster::block_on(State::new(window.clone(), self.image_path.clone()));
        self.window = Some(window.clone());
        self.state = Some(state);
        window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let state = match self.state.as_mut() {
            Some(state) => state,
            None => return,
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                state.resize(size.width, size.height);
                self.window.as_ref().unwrap().request_redraw();
            }
            WindowEvent::RedrawRequested => {
                state.draw();
                self.window.as_ref().unwrap().request_redraw();
            }
            WindowEvent::MouseInput {
                state: button_state,
                button,
                ..
            } => {
                if button == MouseButton::Left {
                    match button_state {
                        ElementState::Pressed => {
                            let p = state.scene.pointer_position();
                            state.scene.pointer_down(p);
                        }
                        ElementState::Released => state.scene.pointer_up(),
                    }
                    self.window.as_ref().unwrap().request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = [
                    position.x as f32 / state.scale,
                    position.y as f32 / state.scale,
                ];
                state.scene.pointer_move(p);
                self.window.as_ref().unwrap().request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                state.key(&event.logical_key);
                self.window.as_ref().unwrap().request_redraw();
            }
            _ => {}
        }
    }
}

struct State {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    scene: Scene,
    content: wgpu::Texture,
    content_view: wgpu::TextureView,
    image: Option<String>,
    scale: f32,
    last: Instant,
    lens_id: liquidity::GlassId,
    menu_id: Option<liquidity::GlassId>,
    button_id: liquidity::GlassId,
    lens_material: usize,
}

impl State {
    async fn new(window: Arc<Window>, image: Option<String>) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone()).expect("surface");
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .expect("adapter");
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("liquidity-device"),
                ..Default::default()
            })
            .await
            .expect("device");

        let scale = window.scale_factor() as f32;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: FORMAT,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.width.max(1),
            height: size.height.max(1),
            desired_maximum_frame_latency: 2,
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: vec![FORMAT],
        };
        surface.configure(&device, &config);

        let renderer = Renderer::new(&device, FORMAT);
        let (scene, lens_id, button_id) = make_scene(config.width, config.height, scale);
        let (content, content_view) = upload_background(
            &device,
            &queue,
            config.width,
            config.height,
            image.as_deref(),
        );

        Self {
            surface,
            device,
            queue,
            config,
            renderer,
            scene,
            content,
            content_view,
            image,
            scale,
            last: Instant::now(),
            lens_id,
            menu_id: None,
            button_id,
            lens_material: 0,
        }
    }

    fn cycle_lens_material(&mut self) {
        self.lens_material = (self.lens_material + 1) % 7;
        let material = match self.lens_material {
            0 => Material::regular(),
            1 => Material::clear(),
            2 => Material::acrylic(),
            3 => Material::frosted(),
            4 => Material::smoked(),
            5 => Material::crystal(),
            _ => Material::frost(),
        };
        self.scene.set_material(self.lens_id, material);
    }

    fn resize(&mut self, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        let (content, content_view) = upload_background(
            &self.device,
            &self.queue,
            width,
            height,
            self.image.as_deref(),
        );
        self.content = content;
        self.content_view = content_view;
    }

    fn key(&mut self, key: &Key) {
        match key {
            Key::Named(NamedKey::Space) => self.toggle_menu(),
            Key::Named(NamedKey::Escape) => self.close_menu(),
            Key::Character(c) => match c.as_str() {
                "f" => self.toggle_focus(),
                "g" => self.cycle_lens_material(),
                "d" => self.scene.appearance.dark = !self.scene.appearance.dark,
                "r" => {
                    self.scene.appearance.reduce_transparency =
                        !self.scene.appearance.reduce_transparency
                }
                "c" => {
                    self.scene.appearance.increase_contrast =
                        !self.scene.appearance.increase_contrast
                }
                "m" => self.scene.appearance.reduce_motion = !self.scene.appearance.reduce_motion,
                "p" => self.scene.physics = !self.scene.physics,
                "1" => self.scene.appearance.transparency = 0.0,
                "2" => self.scene.appearance.transparency = 0.5,
                "3" => self.scene.appearance.transparency = 1.0,
                _ => {}
            },
            _ => {}
        }
    }

    fn toggle_menu(&mut self) {
        if let Some(id) = self.menu_id {
            let button = self.button_id;
            self.scene
                .shrink_into(id, button, liquidity::Spring::RECEDE);
            self.menu_id = None;
        } else {
            let button = self.button_id;
            let menu = Glass::new(Rect::new(0.0, 0.0, 200.0, 220.0))
                .shape(Shape::Rounded(28.0))
                .material(Material::regular())
                .z(3);
            let id = self
                .scene
                .morph_from(button, menu, liquidity::Spring::EMERGE);
            self.menu_id = Some(id);
        }
    }

    fn close_menu(&mut self) {
        if let Some(id) = self.menu_id {
            let button = self.button_id;
            self.scene
                .shrink_into(id, button, liquidity::Spring::RECEDE);
            self.menu_id = None;
        }
    }

    fn toggle_focus(&mut self) {
        let lens = self.lens_id;
        let g = self.scene.get(lens).expect("lens");
        let expanded = g.rect.w > 220.0;
        let target = if expanded {
            Rect::new(g.rect.x, g.rect.y, 160.0, 160.0)
        } else {
            Rect::new(g.rect.x, g.rect.y, 260.0, 260.0)
        };
        self.scene
            .set_frame(lens, target, liquidity::Spring::new(0.45, 0.3));
    }

    fn draw(&mut self) {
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
                label: Some("liquidity-frame"),
            });
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.scene.update(dt);
        self.renderer.render_layers(
            &self.device,
            &self.queue,
            &mut encoder,
            &Frame {
                content: &self.content_view,
                target: &view,
                content_texture: &self.content,
                target_texture: &frame.texture,
                size: (self.config.width, self.config.height),
                scale: self.scale,
                content_changed: false,
            },
            &self.scene,
        );
        self.queue.submit(std::iter::once(encoder.finish()));
        self.queue.present(frame);
    }
}

fn make_scene(
    width: u32,
    height: u32,
    scale: f32,
) -> (Scene, liquidity::GlassId, liquidity::GlassId) {
    let w = width as f32 / scale;
    let h = height as f32 / scale;
    let mut scene = Scene::new();

    // A toolbar of round buttons in a shared container.
    let toolbar = scene.add_container(14.0, 0);
    for i in 0..3 {
        scene.add(
            Glass::new(Rect::new(28.0 + 62.0 * i as f32, 28.0, 52.0, 52.0))
                .shape(Shape::Rounded(18.0))
                .interactive(true)
                .container(toolbar),
        );
    }
    let button_id = scene.add(
        Glass::new(Rect::new(28.0 + 62.0 * 3.0, 28.0, 52.0, 52.0))
            .shape(Shape::Rounded(18.0))
            .material(Material::tinted(liquidity::Color::BLUE))
            .interactive(true)
            .container(toolbar),
    );

    // A clear lens that can be dragged.
    let lens_id = scene.add(
        Glass::new(Rect::new(w * 0.42, h * 0.35, 160.0, 160.0))
            .shape(Shape::Circular)
            .material(Material::clear())
            .interactive(true)
            .z(2),
    );

    // A dock along the bottom.
    let dock = scene.add_container(18.0, 0);
    let count = 5;
    let dock_w = 96.0;
    let gap = 18.0;
    let total = count as f32 * dock_w + (count - 1) as f32 * gap;
    let x0 = (w - total) * 0.5;
    let y = h - 96.0 - 28.0;
    for i in 0..count {
        let tint = match i {
            0 => liquidity::Color::GREEN,
            1 => liquidity::Color::BLUE,
            2 => liquidity::Color::PURPLE,
            3 => liquidity::Color::ORANGE,
            _ => liquidity::Color::PINK,
        };
        scene.add(
            Glass::new(Rect::new(x0 + (dock_w + gap) * i as f32, y, dock_w, 96.0))
                .shape(Shape::Rounded(30.0))
                .material(Material::clear_bar())
                .container(dock),
        );
        let _ = tint;
    }

    // A search bar near the top.
    scene.add(
        Glass::new(Rect::new(w * 0.5 - 170.0, h * 0.06, 340.0, 52.0))
            .shape(Shape::Rounded(26.0))
            .material(Material::regular())
            .interactive(true)
            .z(1),
    );

    (scene, lens_id, button_id)
}

fn upload_background(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    image: Option<&str>,
) -> (wgpu::Texture, wgpu::TextureView) {
    let pixels = match image.and_then(|path| load_image(path, width, height)) {
        Some(pixels) => pixels,
        None => background_ui(width, height),
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("background"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[FORMAT],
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

fn load_image(path: &str, width: u32, height: u32) -> Option<Vec<u8>> {
    let img = image::open(path).ok()?;
    let rgba = img
        .resize_exact(width, height, image::imageops::FilterType::Triangle)
        .to_rgba8();
    Some(rgba.into_raw())
}

/// A small fake interface: cards, text lines, buttons and a grid, so the
/// refraction and flow read as "content under liquid".
fn background_ui(width: u32, height: u32) -> Vec<u8> {
    let mut px = vec![0u8; (width as usize) * (height as usize) * 4];
    fill(&mut px, width, height, [12, 14, 22, 255]);
    for x in (0..width).step_by(36) {
        vline(&mut px, width, height, x, [32, 36, 50, 255]);
    }
    for y in (0..height).step_by(36) {
        hline(&mut px, width, height, y, [32, 36, 50, 255]);
    }
    fill_round(
        &mut px,
        width,
        height,
        24,
        24,
        width - 48,
        64,
        22,
        [26, 30, 44, 255],
    );
    fill_round(
        &mut px,
        width,
        height,
        44,
        44,
        120,
        22,
        11,
        [200, 206, 220, 255],
    );
    fill_circle(
        &mut px,
        width,
        height,
        (width - 70) as i32,
        56,
        18,
        [255, 120, 60, 255],
    );
    fill_round(
        &mut px,
        width,
        height,
        36,
        120,
        width / 2 - 60,
        200,
        26,
        [30, 34, 50, 255],
    );
    fill_round(
        &mut px,
        width,
        height,
        (width / 2 + 24) as i32,
        120,
        width / 2 - 60,
        200,
        26,
        [24, 28, 42, 255],
    );
    fill_circle(&mut px, width, height, 100, 180, 34, [0, 122, 255, 255]);
    for i in 0..4 {
        fill_round(
            &mut px,
            width,
            height,
            60,
            240 + i * 28,
            width / 2 - 160,
            12,
            6,
            [96, 104, 128, 255],
        );
    }
    fill_round(
        &mut px,
        width,
        height,
        (width / 2 + 60) as i32,
        200,
        150,
        60,
        30,
        [52, 200, 120, 255],
    );
    fill_round(
        &mut px,
        width,
        height,
        (width / 2 + 230) as i32,
        200,
        150,
        60,
        30,
        [255, 70, 90, 255],
    );
    let bar_y = (height - 118) as i32;
    fill_round(
        &mut px,
        width,
        height,
        24,
        bar_y,
        width - 48,
        92,
        40,
        [22, 26, 38, 255],
    );
    for i in 0..4 {
        let cx = 90 + i * (((width - 180) / 3) as i32).max(1);
        fill_circle(
            &mut px,
            width,
            height,
            cx,
            bar_y + 30,
            14,
            [120, 128, 150, 255],
        );
        fill_round(
            &mut px,
            width,
            height,
            cx - 26,
            bar_y + 52,
            52,
            8,
            4,
            [80, 86, 106, 255],
        );
    }
    px
}

fn fill(px: &mut [u8], w: u32, h: u32, color: [u8; 4]) {
    for y in 0..h {
        for x in 0..w {
            let i = ((y as usize) * (w as usize) + x as usize) * 4;
            px[i..i + 4].copy_from_slice(&color);
        }
    }
}

fn vline(px: &mut [u8], w: u32, h: u32, x: u32, color: [u8; 4]) {
    if x >= w {
        return;
    }
    for y in 0..h {
        let i = ((y as usize) * (w as usize) + x as usize) * 4;
        px[i..i + 4].copy_from_slice(&color);
    }
}

fn hline(px: &mut [u8], w: u32, h: u32, y: u32, color: [u8; 4]) {
    if y >= h {
        return;
    }
    for x in 0..w {
        let i = ((y as usize) * (w as usize) + x as usize) * 4;
        px[i..i + 4].copy_from_slice(&color);
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_round(
    px: &mut [u8],
    w: u32,
    h: u32,
    x: i32,
    y: i32,
    rw: u32,
    rh: u32,
    r: i32,
    color: [u8; 4],
) {
    let r = r.max(0);
    for yy in y..=(y + rh as i32) {
        for xx in x..=(x + rw as i32) {
            if xx < 0 || yy < 0 || xx >= w as i32 || yy >= h as i32 {
                continue;
            }
            let dx = if xx < x + r {
                (x + r) - xx
            } else if xx > x + rw as i32 - r {
                xx - (x + rw as i32 - r)
            } else {
                0
            };
            let dy = if yy < y + r {
                (y + r) - yy
            } else if yy > y + rh as i32 - r {
                yy - (y + rh as i32 - r)
            } else {
                0
            };
            if dx * dx + dy * dy <= r * r {
                let i = ((yy as usize) * (w as usize) + xx as usize) * 4;
                px[i..i + 4].copy_from_slice(&color);
            }
        }
    }
}

fn fill_circle(px: &mut [u8], w: u32, h: u32, cx: i32, cy: i32, r: i32, color: [u8; 4]) {
    for yy in (cy - r)..=(cy + r) {
        for xx in (cx - r)..=(cx + r) {
            if xx < 0 || yy < 0 || xx >= w as i32 || yy >= h as i32 {
                continue;
            }
            let dx = xx - cx;
            let dy = yy - cy;
            if dx * dx + dy * dy <= r * r {
                let i = ((yy as usize) * (w as usize) + xx as usize) * 4;
                px[i..i + 4].copy_from_slice(&color);
            }
        }
    }
}
