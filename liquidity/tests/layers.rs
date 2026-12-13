//! Layer compositing behaviour that needs a real GPU.

use liquidity::{Color, Frame, Glass, Material, Rect, Renderer, Scene, Shape};
use wgpu::TextureFormat;

const SIZE: u32 = 96;

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
    content: wgpu::Texture,
    content_view: wgpu::TextureView,
    target: wgpu::Texture,
    target_view: wgpu::TextureView,
}

impl Gpu {
    fn new() -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .expect("adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("liquidity-layer-test"),
            ..Default::default()
        }))
        .expect("device");

        let texture = |label: &str, usage: wgpu::TextureUsages| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: SIZE,
                    height: SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage,
                view_formats: &[TextureFormat::Rgba8Unorm],
            })
        };
        let content = texture(
            "content",
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
        for y in 0..SIZE {
            for x in 0..SIZE {
                let on = ((x / 8) + (y / 8)) % 2 == 0;
                let color = if on {
                    [240, 240, 240, 255]
                } else {
                    [20, 20, 20, 255]
                };
                pixels.extend_from_slice(&color);
            }
        }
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
                bytes_per_row: Some(SIZE * 4),
                rows_per_image: Some(SIZE),
            },
            wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
        );
        let content_view = content.create_view(&wgpu::TextureViewDescriptor::default());
        let target = texture(
            "target",
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let renderer = Renderer::new(&device, TextureFormat::Rgba8Unorm);

        Self {
            device,
            queue,
            renderer,
            content,
            content_view,
            target,
            target_view,
        }
    }

    fn render(&mut self, scene: &Scene) -> Vec<u8> {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("layer-test"),
            });
        self.renderer.render_layers(
            &self.device,
            &self.queue,
            &mut encoder,
            &Frame {
                content: &self.content_view,
                target: &self.target_view,
                content_texture: &self.content,
                target_texture: &self.target,
                size: (SIZE, SIZE),
                scale: 1.0,
                content_changed: true,
            },
            scene,
        );

        let bytes_per_row = (SIZE * 4).next_multiple_of(256);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: bytes_per_row as u64 * SIZE as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(SIZE),
                },
            },
            wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(std::iter::once(encoder.finish()));

        let (tx, rx) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("device poll");
        rx.recv().expect("map result").expect("mapped");
        let data = buffer.slice(..).get_mapped_range().expect("mapped range");
        let pixels = data.to_vec();
        drop(data);
        buffer.unmap();
        pixels
    }

    fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
        let i = (y as usize * SIZE as usize + x as usize) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    }
}

#[test]
fn upper_frost_reflects_composited_lower_glass() {
    let mut gpu = Gpu::new();
    let mut scene = Scene::new();
    scene.appearance.transparency = 0.0;
    let mut lower_material = Material::tinted(Color::RED);
    lower_material.face = Color::RED;
    lower_material.tint_amount = 0.0;
    lower_material.frost = 0.0;
    lower_material.refraction = 0.0;
    lower_material.core = Color::TRANSPARENT;
    scene.add(
        Glass::new(Rect::new(20.0, 20.0, 56.0, 56.0))
            .shape(Shape::Rounded(18.0))
            .material(lower_material)
            .z(0),
    );
    let mut upper_material = Material::frosted();
    upper_material.face = Color::new(0.0, 0.0, 0.0, 0.5);
    upper_material.core = Color::TRANSPARENT;
    scene.add(
        Glass::new(Rect::new(12.0, 12.0, 72.0, 72.0))
            .shape(Shape::Rounded(24.0))
            .material(upper_material)
            .z(1),
    );

    let pixels = gpu.render(&scene);
    let rgb = Gpu::pixel(&pixels, SIZE / 2, SIZE / 2);
    let mut without_lower = Scene::new();
    without_lower.appearance.transparency = 0.0;
    without_lower.add(
        Glass::new(Rect::new(12.0, 12.0, 72.0, 72.0))
            .shape(Shape::Rounded(24.0))
            .material(upper_material)
            .z(1),
    );
    let plain = gpu.render(&without_lower);
    let plain = Gpu::pixel(&plain, SIZE / 2, SIZE / 2);
    let delta = i16::abs(rgb[0] as i16 - plain[0] as i16)
        + i16::abs(rgb[1] as i16 - plain[1] as i16)
        + i16::abs(rgb[2] as i16 - plain[2] as i16);
    assert!(
        rgb[0] > rgb[2],
        "upper frosted glass ignored the red lower layer: center {rgb:?}",
    );
    assert!(
        delta > 32,
        "upper frost did not use the composited lower layer: with {rgb:?}, without {plain:?}",
    );
}

#[test]
fn upper_refraction_uses_lower_surface_normal() {
    let mut gpu = Gpu::new();

    let upper = || {
        Glass::new(Rect::new(12.0, 12.0, 72.0, 72.0))
            .shape(Shape::Rounded(24.0))
            .material(Material::clear())
            .z(1)
    };

    let mut without_lower = Scene::new();
    without_lower.appearance.transparency = 0.0;
    without_lower.add(upper());

    let mut with_lower = Scene::new();
    with_lower.appearance.transparency = 0.0;
    with_lower.add(
        Glass::new(Rect::new(36.0, 28.0, 44.0, 44.0))
            .shape(Shape::Rounded(14.0))
            .material(Material::identity())
            .z(0),
    );
    with_lower.add(upper());

    let plain = gpu.render(&without_lower);
    let coupled = gpu.render(&with_lower);
    let at = [48, 48];
    let plain = Gpu::pixel(&plain, at[0], at[1]);
    let coupled = Gpu::pixel(&coupled, at[0], at[1]);
    let delta = i16::abs(plain[0] as i16 - coupled[0] as i16)
        + i16::abs(plain[1] as i16 - coupled[1] as i16)
        + i16::abs(plain[2] as i16 - coupled[2] as i16);
    assert!(
        delta > 8,
        "upper refraction ignored the lower surface normal: plain {plain:?}, coupled {coupled:?}",
    );
}

#[test]
fn frost_radius_follows_material() {
    let mut gpu = Gpu::new();
    let mut scene = Scene::new();
    scene.appearance.transparency = 0.0;
    let mut material = Material::frosted();
    material.face = Color::new(1.0, 1.0, 1.0, 0.5);
    material.core = Color::TRANSPARENT;
    material.frost = 30.0;
    material.refraction = 0.0;
    material.flow = 0.0;
    material.ripple = 0.0;
    scene.add(
        Glass::new(Rect::new(12.0, 12.0, 72.0, 72.0))
            .shape(Shape::Rounded(24.0))
            .material(material)
            .z(0),
    );

    let strong = gpu.render(&scene);
    material.frost = 0.0;
    let mut weak_scene = Scene::new();
    weak_scene.appearance.transparency = 0.0;
    weak_scene.add(
        Glass::new(Rect::new(12.0, 12.0, 72.0, 72.0))
            .shape(Shape::Rounded(24.0))
            .material(material)
            .z(0),
    );
    let weak = gpu.render(&weak_scene);
    let delta = |pixels: &[u8]| {
        let a = Gpu::pixel(pixels, 48, 48);
        let b = Gpu::pixel(pixels, 56, 48);
        i16::abs(a[0] as i16 - b[0] as i16)
            + i16::abs(a[1] as i16 - b[1] as i16)
            + i16::abs(a[2] as i16 - b[2] as i16)
    };
    assert!(
        delta(&strong) * 4 < delta(&weak) * 3,
        "frost radius did not scale with the material: strong delta {}, weak delta {}",
        delta(&strong),
        delta(&weak),
    );
}

#[test]
fn refraction_stays_clear_in_the_centre() {
    let mut gpu = Gpu::new();
    let mut material = Material::clear();
    material.face = Color::new(1.0, 1.0, 1.0, 0.1);
    material.core = Color::TRANSPARENT;
    material.frost = 0.0;
    material.refraction = 70.0;
    material.dispersion = 10.0;
    material.flow = 0.35;
    material.ripple = 0.0;
    material.dim = 0.0;

    let mut empty = Scene::new();
    empty.appearance.transparency = 0.0;
    let plain = gpu.render(&empty);

    let mut scene = Scene::new();
    scene.appearance.transparency = 0.0;
    scene.add(
        Glass::new(Rect::new(12.0, 12.0, 72.0, 72.0))
            .shape(Shape::Rounded(24.0))
            .material(material)
            .z(0),
    );
    let pixels = gpu.render(&scene);

    let at = [48, 48];
    let plain = Gpu::pixel(&plain, at[0], at[1]);
    let centre = Gpu::pixel(&pixels, at[0], at[1]);
    let delta = i16::abs(plain[0] as i16 - centre[0] as i16)
        + i16::abs(plain[1] as i16 - centre[1] as i16)
        + i16::abs(plain[2] as i16 - centre[2] as i16);
    assert!(
        delta < 12,
        "centre was refracted or warped: plain {plain:?}, centre {centre:?}",
    );
}

#[test]
fn pointer_follow_bends_the_rim() {
    let mut gpu = Gpu::new();
    let mut material = Material::clear();
    material.face = Color::new(1.0, 1.0, 1.0, 0.1);
    material.core = Color::TRANSPARENT;
    material.frost = 0.0;
    material.refraction = 70.0;
    material.dispersion = 10.0;
    material.flow = 0.0;
    material.ripple = 0.0;
    material.dim = 0.0;

    let mut near = Scene::new();
    near.appearance.transparency = 0.0;
    near.pointer_move([28.0, 48.0]);
    near.add(
        Glass::new(Rect::new(12.0, 12.0, 72.0, 72.0))
            .shape(Shape::Rounded(24.0))
            .material(material)
            .z(0),
    );

    let mut far = Scene::new();
    far.appearance.transparency = 0.0;
    far.pointer_move([220.0, 220.0]);
    far.add(
        Glass::new(Rect::new(12.0, 12.0, 72.0, 72.0))
            .shape(Shape::Rounded(24.0))
            .material(material)
            .z(0),
    );

    let near = gpu.render(&near);
    let far = gpu.render(&far);
    let at = [18, 48];
    let near = Gpu::pixel(&near, at[0], at[1]);
    let far = Gpu::pixel(&far, at[0], at[1]);
    let delta = i16::abs(near[0] as i16 - far[0] as i16)
        + i16::abs(near[1] as i16 - far[1] as i16)
        + i16::abs(near[2] as i16 - far[2] as i16);
    assert!(
        delta > 8,
        "pointer did not bend the rim: near {near:?}, far {far:?}",
    );
}

#[test]
fn lower_surface_deforms_upper_body() {
    let mut gpu = Gpu::new();
    let upper = || {
        let mut material = Material::clear();
        material.face = Color::new(1.0, 1.0, 1.0, 0.1);
        material.core = Color::TRANSPARENT;
        material.frost = 0.0;
        material.refraction = 0.0;
        material.dispersion = 0.0;
        material.flow = 0.0;
        material.ripple = 0.0;
        material.dim = 0.0;
        Glass::new(Rect::new(12.0, 12.0, 72.0, 72.0))
            .shape(Shape::Rounded(24.0))
            .material(material)
            .z(1)
    };

    let mut without_lower = Scene::new();
    without_lower.appearance.transparency = 0.0;
    without_lower.add(upper());

    let mut with_lower = Scene::new();
    with_lower.appearance.transparency = 0.0;
    with_lower.add(
        Glass::new(Rect::new(36.0, 28.0, 44.0, 44.0))
            .shape(Shape::Rounded(14.0))
            .material(Material::identity())
            .z(0),
    );
    with_lower.add(upper());

    let plain = gpu.render(&without_lower);
    let coupled = gpu.render(&with_lower);
    let at = [44, 48];
    let plain = Gpu::pixel(&plain, at[0], at[1]);
    let coupled = Gpu::pixel(&coupled, at[0], at[1]);
    let delta = i16::abs(plain[0] as i16 - coupled[0] as i16)
        + i16::abs(plain[1] as i16 - coupled[1] as i16)
        + i16::abs(plain[2] as i16 - coupled[2] as i16);
    assert!(
        delta > 8,
        "lower surface did not deform the upper body: plain {plain:?}, coupled {coupled:?}",
    );
}
