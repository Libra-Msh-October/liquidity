//! Headless renderer: draws a scene to a PNG, for pixel calibration and
//! performance checks.
//!
//! ```bash
//! cargo run -p liquidity-snapshot -- out.png dock
//! ```

use liquidity::{Frame, Glass, Material, Rect, Renderer, Scene, Shape};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "snapshot.png".to_string());
    let name = args.get(2).cloned().unwrap_or_else(|| "dock".to_string());
    let width = args
        .get(3)
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(1200);
    let height = args
        .get(4)
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(800);
    pollster::block_on(run(&out, &name, width, height));
}

async fn run(out: &str, name: &str, width: u32, height: u32) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await
        .expect("adapter");
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("liquidity-snapshot"),
            ..Default::default()
        })
        .await
        .expect("device");

    let mut renderer = Renderer::new(&device, FORMAT);
    let mut scene = make_scene(name, width, height);
    // Advance the surface flow so a single frame already shows the liquid
    // field (no springs are running in these scenes).
    scene.update(1.2);

    let (content, content_view) = upload_background(
        &device,
        &queue,
        width,
        height,
        name == "ui" || name == "ios",
    );
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[FORMAT],
    });
    let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("snapshot"),
    });
    renderer.render_layers(
        &device,
        &queue,
        &mut encoder,
        &Frame {
            content: &content_view,
            target: &target_view,
            content_texture: &content,
            target_texture: &target,
            size: (width, height),
            scale: 1.0,
            content_changed: true,
        },
        &scene,
    );

    if name == "flow" {
        // Four moments in time, side by side, to show the surface flowing.
        let frames = 8u32;
        let bytes_per_row = (width * 4).max(256).next_multiple_of(256);
        let mut strips: Vec<Vec<u8>> = Vec::new();
        for _ in 0..frames {
            scene.update(0.6);
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("flow-frame"),
            });
            renderer.render_layers(
                &device,
                &queue,
                &mut encoder,
                &Frame {
                    content: &content_view,
                    target: &target_view,
                    content_texture: &content,
                    target_texture: &target,
                    size: (width, height),
                    scale: 1.0,
                    content_changed: true,
                },
                &scene,
            );
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("flow-read"),
                size: bytes_per_row as u64 * height as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &target,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(bytes_per_row),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            queue.submit(std::iter::once(encoder.finish()));
            let (tx, rx) = std::sync::mpsc::channel();
            buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| {
                    let _ = tx.send(result);
                });
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
            rx.recv().expect("map result").expect("mapped");
            let data = buffer.slice(..).get_mapped_range().expect("mapped");
            let mut px = vec![0u8; (width * 4) as usize * height as usize];
            for y in 0..height as usize {
                let s = y * bytes_per_row as usize;
                let d = y * width as usize * 4;
                px[d..d + width as usize * 4].copy_from_slice(&data[s..s + width as usize * 4]);
            }
            drop(data);
            buffer.unmap();
            strips.push(px);
        }
        // Encode as an animated GIF: the ripple is motion, a still frame only
        // shows one instant of it.
        let file = std::fs::File::create(out).expect("gif file");
        let mut encoder = image::codecs::gif::GifEncoder::new(file);
        let gif_frames = strips
            .iter()
            .map(|px| {
                let img =
                    image::RgbaImage::from_raw(width, height, px.clone()).expect("rgba image");
                image::Frame::from_parts(
                    img,
                    width,
                    height,
                    image::Delay::from_numer_denom_ms(80, 1),
                )
            })
            .collect::<Vec<_>>();
        encoder.encode_frames(gif_frames).expect("encode gif");
        println!("wrote {out} (gif, {} frames)", frames);
        return;
    }

    if name == "bench" {
        // CPU-side frame cost over a fixed scene; submit only, then wait once.
        let frames = 120;
        let start = std::time::Instant::now();
        for _ in 0..frames {
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("bench"),
            });
            renderer.render(
                &device,
                &queue,
                &mut encoder,
                &Frame {
                    content: &content_view,
                    target: &target_view,
                    content_texture: &content,
                    target_texture: &target,
                    size: (width, height),
                    scale: 1.0,
                    content_changed: false,
                },
                &scene,
            );
            queue.submit(std::iter::once(encoder.finish()));
        }
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let elapsed = start.elapsed();
        println!(
            "bench: {frames} frames in {:.2?} => {:.3} ms/frame (CPU submit + GPU wait)",
            elapsed,
            elapsed.as_secs_f64() * 1000.0 / frames as f64
        );
        return;
    }

    let bytes_per_row = (width * 4).max(256).next_multiple_of(256);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: bytes_per_row as u64 * height as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &target,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(std::iter::once(encoder.finish()));

    let (tx, rx) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    rx.recv().expect("map result").expect("mapped");

    let data = buffer.slice(..).get_mapped_range().expect("mapped");
    let mut pixels = vec![0u8; (width * 4) as usize * height as usize];
    for y in 0..height as usize {
        let src = y * bytes_per_row as usize;
        let dst = y * width as usize * 4;
        pixels[dst..dst + width as usize * 4].copy_from_slice(&data[src..src + width as usize * 4]);
    }
    drop(data);
    buffer.unmap();

    image::save_buffer(out, &pixels, width, height, image::ColorType::Rgba8).expect("save png");
    println!("wrote {out} ({width}x{height}, scene={name})");
}

fn make_scene(name: &str, width: u32, height: u32) -> Scene {
    let w = width as f32;
    let h = height as f32;
    let mut scene = Scene::new();
    match name {
        "lock" => {
            // A single round lock-screen button.
            let cx = w * 0.5;
            scene.add(
                Glass::new(Rect::new(cx - 60.0, h * 0.72, 120.0, 120.0))
                    .shape(Shape::Circular)
                    .material(Material::regular())
                    .z(1),
            );
            scene.add(
                Glass::new(Rect::new(cx - 220.0, h * 0.86, 440.0, 90.0))
                    .shape(Shape::Rounded(45.0))
                    .material(Material::clear_bar()),
            );
        }
        "clear" => {
            scene.add(
                Glass::new(Rect::new(w * 0.5 - 180.0, h * 0.5 - 120.0, 360.0, 240.0))
                    .shape(Shape::Rounded(40.0))
                    .material(Material::clear()),
            );
        }
        "menu" => {
            let x = w * 0.5 - 110.0;
            scene.add(
                Glass::new(Rect::new(x, h * 0.2, 220.0, 60.0))
                    .shape(Shape::Rounded(20.0))
                    .material(Material::regular())
                    .interactive(true),
            );
            scene.add(
                Glass::new(Rect::new(x, h * 0.2 + 74.0, 220.0, 240.0))
                    .shape(Shape::Rounded(28.0))
                    .material(Material::regular())
                    .z(2),
            );
        }
        "ui" => {
            // A clear sheet and two buttons floating over the fake interface.
            // Over the left card (avatar + text lines) so the content visibly
            // bends and flows under the liquid.
            scene.add(
                Glass::new(Rect::new(170.0, 100.0, 430.0, 250.0))
                    .shape(Shape::Rounded(42.0))
                    .material(Material::clear())
                    .interactive(true)
                    .z(2),
            );
            scene.add(
                Glass::new(Rect::new(w * 0.5 - 230.0, h * 0.42 + 350.0, 220.0, 74.0))
                    .shape(Shape::Rounded(32.0))
                    .material(Material::acrylic())
                    .z(2),
            );
            scene.add(
                Glass::new(Rect::new(w * 0.5 + 10.0, h * 0.42 + 350.0, 220.0, 74.0))
                    .shape(Shape::Rounded(32.0))
                    .material(Material::tinted(liquidity::Color::BLUE))
                    .z(2),
            );
        }
        "merge" => {
            // Shapes closer than half the container spacing should fuse with
            // a liquid neck.
            let c = scene.add_container(30.0, 0);
            for i in 0..4 {
                scene.add(
                    Glass::new(Rect::new(90.0 + 102.0 * i as f32, h * 0.38, 92.0, 120.0))
                        .shape(Shape::Rounded(30.0))
                        .material(Material::acrylic())
                        .container(c),
                );
            }
        }
        "flow" => {
            // One large clear/crystal lens over a detailed backdrop, so the
            // time-driven surface flow is easy to see.
            scene.add(
                Glass::new(Rect::new(w * 0.5 - 230.0, h * 0.5 - 230.0, 460.0, 460.0))
                    .shape(Shape::Circular)
                    .material(Material::crystal())
                    .z(1),
            );
        }
        "materials" => {
            // One sheet of each material, side by side.
            let materials = [
                Material::acrylic(),
                Material::frosted(),
                Material::smoked(),
                Material::crystal(),
                Material::frost(),
            ];
            for (i, material) in materials.iter().enumerate() {
                scene.add(
                    Glass::new(Rect::new(70.0 + 225.0 * i as f32, h * 0.34, 180.0, 260.0))
                        .shape(Shape::Rounded(34.0))
                        .material(*material)
                        .z(1),
                );
            }
        }
        "layers" => {
            // A dock (z 0) with a menu and a clear lens above it (z 2), so the
            // upper glass refracts the composited lower glass.
            let dock = scene.add_container(18.0, 0);
            for i in 0..5 {
                scene.add(
                    Glass::new(Rect::new(
                        w * 0.5 - 280.0 + 112.0 * i as f32,
                        h - 124.0,
                        96.0,
                        96.0,
                    ))
                    .shape(Shape::Rounded(30.0))
                    .material(Material::clear_bar())
                    .container(dock),
                );
            }
            scene.add(
                Glass::new(Rect::new(w * 0.5 - 150.0, h - 280.0, 300.0, 220.0))
                    .shape(Shape::Rounded(32.0))
                    .material(Material::regular())
                    .z(2),
            );
            // A clear lens sitting over the dock: the upper glass refracts the
            // composited lower glass, which is the glass-on-glass case.
            scene.add(
                Glass::new(Rect::new(w * 0.5 - 120.0, h - 210.0, 240.0, 240.0))
                    .shape(Shape::Circular)
                    .material(Material::clear())
                    .z(2),
            );
        }
        "couple" => {
            // Three optical slabs: a tinted sheet, a frosted sheet, then a
            // clear lens. The upper slabs refract the composited colour and
            // the surface normal/height of everything below them.
            scene.add(
                Glass::new(Rect::new(170.0, 150.0, 330.0, 230.0))
                    .shape(Shape::Rounded(38.0))
                    .material(Material::tinted(liquidity::Color::GREEN))
                    .z(0),
            );
            scene.add(
                Glass::new(Rect::new(310.0, 250.0, 330.0, 230.0))
                    .shape(Shape::Rounded(38.0))
                    .material(Material::acrylic())
                    .z(1),
            );
            scene.add(
                Glass::new(Rect::new(450.0, 330.0, 240.0, 240.0))
                    .shape(Shape::Circular)
                    .material(Material::crystal())
                    .z(2),
            );
        }
        "ios" => {
            // A unified dock: five close buttons in one container fuse into a
            // continuous Liquid Glass bar. A clear lens above it refracts the
            // composited dock and the opaque interface behind it.
            let dock = scene.add_container(26.0, 0);
            for i in 0..5 {
                scene.add(
                    Glass::new(Rect::new(
                        w * 0.5 - 240.0 + 96.0 * i as f32,
                        h - 150.0,
                        88.0,
                        88.0,
                    ))
                    .shape(Shape::Circular)
                    .material(Material::clear_bar())
                    .container(dock),
                );
            }
            let toolbar = scene.add_container(12.0, 1);
            for i in 0..4 {
                scene.add(
                    Glass::new(Rect::new(28.0 + 70.0 * i as f32, 24.0, 62.0, 48.0))
                        .shape(Shape::Rounded(24.0))
                        .material(Material::regular())
                        .container(toolbar),
                );
            }
            scene.add(
                Glass::new(Rect::new(w * 0.5 - 190.0, h - 330.0, 380.0, 240.0))
                    .shape(Shape::Rounded(44.0))
                    .material(Material::clear())
                    .z(2),
            );
        }
        "bench" => {
            // Many glass groups, containers, merging and a glass-on-glass layer.
            for g in 0..8 {
                let container = scene.add_container(16.0, g % 3);
                for i in 0..6 {
                    scene.add(
                        Glass::new(Rect::new(
                            60.0 + i as f32 * 150.0,
                            60.0 + g as f32 * 90.0,
                            120.0,
                            70.0,
                        ))
                        .shape(Shape::Rounded(24.0))
                        .material(if i == 0 {
                            Material::tinted(liquidity::Color::BLUE)
                        } else {
                            Material::regular()
                        })
                        .container(container)
                        .z(g % 3),
                    );
                }
            }
            scene.add(
                Glass::new(Rect::new(w * 0.3, h * 0.25, 260.0, 260.0))
                    .shape(Shape::Circular)
                    .material(Material::clear())
                    .z(5),
            );
        }
        "wallpaper" => {
            // No glass: the wallpaper alone, used as a demo backdrop.
        }
        _ => {
            let toolbar = scene.add_container(14.0, 0);
            for i in 0..4 {
                scene.add(
                    Glass::new(Rect::new(28.0 + 62.0 * i as f32, 28.0, 52.0, 52.0))
                        .shape(Shape::Rounded(18.0))
                        .container(toolbar),
                );
            }
            scene.add(
                Glass::new(Rect::new(w * 0.42, h * 0.35, 160.0, 160.0))
                    .shape(Shape::Circular)
                    .material(Material::clear())
                    .z(2),
            );
            let dock = scene.add_container(18.0, 0);
            for i in 0..5 {
                scene.add(
                    Glass::new(Rect::new(
                        w * 0.5 - 280.0 + 112.0 * i as f32,
                        h - 124.0,
                        96.0,
                        96.0,
                    ))
                    .shape(Shape::Rounded(30.0))
                    .material(Material::clear_bar())
                    .container(dock),
                );
            }
            scene.add(
                Glass::new(Rect::new(w * 0.5 - 170.0, h * 0.06, 340.0, 52.0))
                    .shape(Shape::Rounded(26.0))
                    .material(Material::regular())
                    .z(1),
            );
        }
    }
    scene
}

fn upload_background(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    ui: bool,
) -> (wgpu::Texture, wgpu::TextureView) {
    let pixels = if ui {
        background_ui(width, height)
    } else {
        background(width, height)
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

fn background(width: u32, height: u32) -> Vec<u8> {
    // An iOS-style wallpaper: a bright mesh gradient with soft colour blooms,
    // app-icon-like tiles and a fine grid. Glass needs visible content behind
    // it to refract; a flat dark field makes it read as grey plastic.
    const BLOBS: [(f32, f32, f32, [f32; 3]); 6] = [
        (0.14, 0.14, 0.40, [0.62, 0.92, 0.28]),
        (0.86, 0.12, 0.42, [0.20, 0.62, 1.00]),
        (0.88, 0.86, 0.44, [0.58, 0.30, 1.00]),
        (0.16, 0.88, 0.40, [1.00, 0.42, 0.34]),
        (0.50, 0.48, 0.48, [0.14, 0.38, 0.88]),
        (0.34, 0.64, 0.34, [0.24, 0.78, 0.96]),
    ];
    // Soft rounded tiles, like app icons, so the refraction has edges to bend.
    const TILES: [(f32, f32, f32, [f32; 3]); 7] = [
        (0.10, 0.30, 0.11, [0.95, 0.30, 0.35]),
        (0.26, 0.18, 0.09, [0.20, 0.70, 0.95]),
        (0.72, 0.22, 0.10, [0.98, 0.75, 0.20]),
        (0.90, 0.40, 0.09, [0.55, 0.35, 0.95]),
        (0.14, 0.66, 0.10, [0.25, 0.85, 0.55]),
        (0.78, 0.70, 0.11, [0.95, 0.45, 0.75]),
        (0.46, 0.82, 0.09, [0.30, 0.55, 0.95]),
    ];
    let mut px = vec![0u8; (width as usize) * (height as usize) * 4];
    let wf = width as f32;
    let hf = height as f32;
    for y in 0..height {
        for x in 0..width {
            let u = x as f32 / wf;
            let v = y as f32 / hf;
            // Brighter navy-to-indigo base.
            let mut r = 0.070 + 0.090 * u + 0.050 * v;
            let mut g = 0.090 + 0.070 * v + 0.040 * (1.0 - u);
            let mut b = 0.180 + 0.140 * (1.0 - u) + 0.070 * u;
            for &(cx, cy, rad, col) in BLOBS.iter() {
                let dx = (u - cx) * (wf / hf).max(1.0);
                let dy = v - cy;
                let d = (dx * dx + dy * dy).sqrt();
                let w = 1.0 - smoothstep(0.0, rad, d);
                let w = w * w;
                r += col[0] * w * 0.62;
                g += col[1] * w * 0.62;
                b += col[2] * w * 0.62;
            }
            // App-icon-like tiles with a soft white edge.
            for &(cx, cy, size, col) in TILES.iter() {
                let dx = (u - cx) * (wf / hf).max(1.0);
                let dy = v - cy;
                let d = (dx * dx + dy * dy).sqrt();
                let w = 1.0 - smoothstep(size * 0.72, size, d);
                let w = w * w;
                r = r * (1.0 - w * 0.85) + col[0] * w * 0.85;
                g = g * (1.0 - w * 0.85) + col[1] * w * 0.85;
                b = b * (1.0 - w * 0.85) + col[2] * w * 0.85;
                let edge = smoothstep(size * 0.92, size, d) * (1.0 - smoothstep(size, size * 1.10, d));
                r += edge * 0.20;
                g += edge * 0.20;
                b += edge * 0.20;
            }
            // Fine grid: structure for the refraction to bend.
            let gx = (u * wf / 48.0).fract();
            let gy = (v * hf / 48.0).fract();
            let grid = (1.0 - smoothstep(0.0, 0.06, gx)) + (1.0 - smoothstep(0.0, 0.06, gy));
            r += grid * 0.020;
            g += grid * 0.022;
            b += grid * 0.026;
            // Vignette.
            let vx = (u - 0.5) * 2.0;
            let vy = (v - 0.5) * 2.0;
            let vig = (1.0 - 0.22 * (vx * vx + vy * vy).sqrt().min(1.0)).clamp(0.0, 1.0);
            r *= vig;
            g *= vig;
            b *= vig;
            // Fine grain so the gradient does not band.
            let n = (hash2(x, y) - 0.5) * (2.5 / 255.0);
            let i = ((y as usize) * (width as usize) + x as usize) * 4;
            px[i] = ((r + n).clamp(0.0, 1.0) * 255.0) as u8;
            px[i + 1] = ((g + n).clamp(0.0, 1.0) * 255.0) as u8;
            px[i + 2] = ((b + n).clamp(0.0, 1.0) * 255.0) as u8;
            px[i + 3] = 255;
        }
    }
    px
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash2(x: u32, y: u32) -> f32 {
    let mut h = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// A small fake interface: cards, text lines, buttons and a grid. Refraction
/// and flow are only readable when there is real content under the glass.
fn background_ui(width: u32, height: u32) -> Vec<u8> {
    let mut px = vec![0u8; (width as usize) * (height as usize) * 4];
    fill(&mut px, width, height, [12, 14, 22, 255]);

    // Fine grid.
    for x in (0..width).step_by(36) {
        vline(&mut px, width, height, x, [32, 36, 50, 255]);
    }
    for y in (0..height).step_by(36) {
        hline(&mut px, width, height, y, [32, 36, 50, 255]);
    }

    // Top bar.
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

    // Two cards.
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

    // Buttons.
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

    // Bottom tab bar.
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
            // Rounded-corner test.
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
