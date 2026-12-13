//! wgpu renderer: frosts the backdrop, then refracts it through every glass.
//!
//! Contract: `content` and `target` are different textures of the same size.
//! `content` is read as-is (use a non-sRGB view such as `Rgba8Unorm` so shader
//! math happens in the same encoded space as your colours). The scene is in
//! points, top-left origin; `Frame::scale` converts points to pixels.

use bytemuck::{Pod, Zeroable};
use wgpu::util::{BufferInitDescriptor, DeviceExt};

use crate::scene::Scene;

pub const MAX_GLASSES: usize = 64;
const SURFACE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    size_scale: [f32; 4],
    flags: [f32; 4],
    light: [f32; 4],
    // time, pointer x, pointer y, press amount
    surface: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GlassUniform {
    rect: [f32; 4],
    shape: [f32; 4],
    params: [f32; 4],
    params2: [f32; 4],
    params3: [f32; 4],
    face: [f32; 4],
    tint: [f32; 4],
    // gloss, core.r, core.g, core.b
    params4: [f32; 4],
    // core.a, container id, merge radius, unused
    params5: [f32; 4],
}

impl Default for GlassUniform {
    fn default() -> Self {
        Self {
            rect: [0.0; 4],
            shape: [0.0; 4],
            params: [0.0; 4],
            params2: [0.0; 4],
            params3: [0.0; 4],
            face: [0.0; 4],
            tint: [0.0; 4],
            params4: [0.0; 4],
            params5: [0.0; 4],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlurParams {
    dir: [f32; 4],
    // x, y: texel size; z: blur radius in pixels
    texel_radius: [f32; 4],
}

pub struct Frame<'a> {
    pub content: &'a wgpu::TextureView,
    pub target: &'a wgpu::TextureView,
    /// The textures behind the views, used for the background copy.
    pub content_texture: &'a wgpu::Texture,
    pub target_texture: &'a wgpu::Texture,
    pub size: (u32, u32),
    pub scale: f32,
    pub content_changed: bool,
}

/// Pixel rect covering every visible glass, padded by the strongest refraction.
fn scene_union(
    scene: &Scene,
    scale: f32,
    pad: f32,
    max_w: u32,
    max_h: u32,
    z: Option<u32>,
) -> Option<(u32, u32, u32, u32)> {
    let mut rect: Option<crate::rect::Rect> = None;
    for g in scene.glasses() {
        if let Some(z) = z {
            if g.z != z {
                continue;
            }
        }
        if g.opacity.value <= 0.01 {
            continue;
        }
        rect = Some(match rect {
            Some(r) => r.union(&g.rect),
            None => g.rect,
        });
    }
    let r = rect?.inset(-pad);
    let x = (r.min_x() * scale).floor().max(0.0) as u32;
    let y = (r.min_y() * scale).floor().max(0.0) as u32;
    let x = x.min(max_w.saturating_sub(1));
    let y = y.min(max_h.saturating_sub(1));
    let x1 = (r.max_x() * scale).ceil() as u32;
    let x1 = x1.clamp(x + 1, max_w);
    let y1 = (r.max_y() * scale).ceil() as u32;
    let y1 = y1.clamp(y + 1, max_h);
    Some((x, y, x1 - x, y1 - y))
}

pub struct Renderer {
    format: wgpu::TextureFormat,
    blur_pipeline: wgpu::RenderPipeline,
    blur_bgl: wgpu::BindGroupLayout,
    blur_params_h: wgpu::Buffer,
    blur_params_v: wgpu::Buffer,
    glass_pipeline: wgpu::RenderPipeline,
    glass_bgl: wgpu::BindGroupLayout,
    copy_pipeline: wgpu::RenderPipeline,
    copy_bgl: wgpu::BindGroupLayout,
    layer_uniforms: Vec<LayerUniforms>,
    sampler: wgpu::Sampler,
    // Reused across frames. Frost is rebuilt per layer from the current
    // accumulated backdrop, so every layer pays for its own blur radius.
    scratch: Option<Scratch>,
    scratch_size: (u32, u32),
}

struct LayerUniforms {
    globals: wgpu::Buffer,
    glasses: wgpu::Buffer,
}

struct GlassPass<'a> {
    globals: &'a wgpu::Buffer,
    glasses: &'a wgpu::Buffer,
    content: &'a wgpu::TextureView,
    frost: &'a wgpu::TextureView,
    lower_surface: &'a wgpu::TextureView,
    surface_target: &'a wgpu::TextureView,
    target: &'a wgpu::TextureView,
    scissor: Option<(u32, u32, u32, u32)>,
}

struct Scratch {
    tmp_view: wgpu::TextureView,
    frost_view: wgpu::TextureView,
}

struct Mid {
    view: wgpu::TextureView,
}

impl Mid {
    fn new(
        device: &wgpu::Device,
        size: (u32, u32),
        format: wgpu::TextureFormat,
        label: &str,
    ) -> Self {
        let (w, h) = size;
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[format],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        Self { view }
    }
}

impl Renderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let blur_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("liquidity-blur"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/blur.wgsl").into()),
        });
        let glass_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("liquidity-glass"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/glass.wgsl").into()),
        });
        let copy_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("liquidity-copy"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/copy.wgsl").into()),
        });

        let blur_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("liquidity-blur-layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let blur_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("liquidity-blur-pipeline"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("liquidity-blur-pipeline-layout"),
                    bind_group_layouts: &[Some(&blur_bgl)],
                    immediate_size: 0,
                }),
            ),
            vertex: wgpu::VertexState {
                module: &blur_shader,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &blur_shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let glass_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("liquidity-glass-layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });

        let glass_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("liquidity-glass-pipeline"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("liquidity-glass-pipeline-layout"),
                    bind_group_layouts: &[Some(&glass_bgl)],
                    immediate_size: 0,
                }),
            ),
            vertex: wgpu::VertexState {
                module: &glass_shader,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &glass_shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[
                    Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                    Some(wgpu::ColorTargetState {
                        format: SURFACE_FORMAT,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                ],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let copy_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("liquidity-copy-layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let copy_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("liquidity-copy-pipeline"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("liquidity-copy-pipeline-layout"),
                    bind_group_layouts: &[Some(&copy_bgl)],
                    immediate_size: 0,
                }),
            ),
            vertex: wgpu::VertexState {
                module: &copy_shader,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &copy_shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let blur_params_h = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("liquidity-blur-h"),
            contents: bytemuck::bytes_of(&BlurParams {
                dir: [1.0, 0.0, 0.0, 0.0],
                texel_radius: [0.0, 0.0, 0.0, 0.0],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let blur_params_v = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("liquidity-blur-v"),
            contents: bytemuck::bytes_of(&BlurParams {
                dir: [0.0, 1.0, 0.0, 0.0],
                texel_radius: [0.0, 0.0, 0.0, 0.0],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("liquidity-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        Self {
            format,
            blur_pipeline,
            blur_bgl,
            blur_params_h,
            blur_params_v,
            glass_pipeline,
            glass_bgl,
            copy_pipeline,
            copy_bgl,
            layer_uniforms: Vec::new(),
            sampler,
            scratch: None,
            scratch_size: (0, 0),
        }
    }

    fn ensure_layer_uniforms(&mut self, device: &wgpu::Device, count: usize) {
        if self.layer_uniforms.len() >= count {
            return;
        }
        for index in self.layer_uniforms.len()..count {
            let suffix = index + 1;
            let globals = device.create_buffer_init(&BufferInitDescriptor {
                label: Some(&format!("liquidity-globals-{suffix}")),
                contents: bytemuck::bytes_of(&Globals {
                    size_scale: [0.0; 4],
                    flags: [0.0; 4],
                    light: [0.0; 4],
                    surface: [0.0; 4],
                }),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let glasses = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("liquidity-glasses-{suffix}")),
                size: (MAX_GLASSES * std::mem::size_of::<GlassUniform>()) as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.layer_uniforms.push(LayerUniforms { globals, glasses });
        }
    }

    fn ensure_scratch(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        if self.scratch.is_some() && self.scratch_size == size {
            return;
        }
        let (w, h) = size;
        let tex_size = wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        };
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT;
        let format = self.format;
        let mk = |device: &wgpu::Device, label: &str| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: tex_size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[format],
            });
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        };
        let tmp_view = mk(device, "liquidity-blur-tmp");
        let frost_view = mk(device, "liquidity-frost");
        self.scratch = Some(Scratch {
            tmp_view,
            frost_view,
        });
        self.scratch_size = size;
    }

    fn write_globals(
        &self,
        queue: &wgpu::Queue,
        buffer: &wgpu::Buffer,
        frame: &Frame,
        scene: &Scene,
        count: usize,
        current_z: f32,
    ) {
        let (w, h) = frame.size;
        let globals = Globals {
            size_scale: [w as f32, h as f32, frame.scale, count as f32],
            flags: [
                scene.appearance.dark as u8 as f32,
                scene.appearance.transparency,
                scene.appearance.reduce_transparency as u8 as f32,
                scene.appearance.reduce_motion as u8 as f32,
            ],
            light: [0.35, -0.8, current_z, 0.0],
            surface: [
                scene.time(),
                scene.pointer_position()[0],
                scene.pointer_position()[1],
                scene.press(),
            ],
        };
        queue.write_buffer(buffer, 0, bytemuck::bytes_of(&globals));
    }

    fn write_glasses(
        &self,
        queue: &wgpu::Queue,
        buffer: &wgpu::Buffer,
        scene: &Scene,
        z: Option<u32>,
    ) -> usize {
        let mut data = [GlassUniform::default(); MAX_GLASSES];
        let mut count = 0;
        for glass in scene.glasses().iter() {
            if let Some(z) = z {
                if glass.z != z {
                    continue;
                }
            }
            if count >= MAX_GLASSES {
                break;
            }
            let m = scene.effective_material(glass);
            let (container_id, merge) = match glass.container {
                Some(cid) => {
                    let spacing = scene
                        .containers()
                        .iter()
                        .find(|c| c.id == cid)
                        .map(|c| c.spacing)
                        .unwrap_or(0.0);
                    (cid.0 as f32, spacing * 0.5)
                }
                None => (-1.0, 0.0),
            };
            data[count] = GlassUniform {
                rect: [glass.rect.x, glass.rect.y, glass.rect.w, glass.rect.h],
                shape: [
                    glass.radius(),
                    glass.shape.smoothing(),
                    glass.z as f32,
                    glass.opacity.value,
                ],
                params: [m.refraction, m.dispersion, m.frost, m.splay],
                params2: [m.specular, m.rim_width, m.tint_amount, m.dim],
                params3: [m.inner_shadow, m.flow, m.ripple, m.thickness],
                face: [m.face.r, m.face.g, m.face.b, m.face.a],
                tint: [m.tint.r, m.tint.g, m.tint.b, m.tint.a],
                params4: [m.gloss, m.core.r, m.core.g, m.core.b],
                params5: [m.core.a, container_id, merge, 0.0],
            };
            count += 1;
        }
        queue.write_buffer(buffer, 0, bytemuck::cast_slice(&data));
        count
    }

    fn copy_background_to(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        src: &wgpu::TextureView,
        dst: &wgpu::TextureView,
    ) {
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("liquidity-copy-bind-group"),
            layout: &self.copy_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(src),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("liquidity-copy-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.copy_pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }

    fn glass_pass(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        glass: &GlassPass<'_>,
    ) {
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("liquidity-glass-bind-group"),
            layout: &self.glass_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(
                        glass.globals.as_entire_buffer_binding(),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(
                        glass.glasses.as_entire_buffer_binding(),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(glass.content),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(glass.frost),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(glass.lower_surface),
                },
            ],
        });
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("liquidity-glass-pass"),
            color_attachments: &[
                Some(wgpu::RenderPassColorAttachment {
                    view: glass.target,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                }),
                Some(wgpu::RenderPassColorAttachment {
                    view: glass.surface_target,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                }),
            ],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        render_pass.set_pipeline(&self.glass_pipeline);
        render_pass.set_bind_group(0, &bg, &[]);
        if let Some((x, y, w, h)) = glass.scissor {
            render_pass.set_scissor_rect(x, y, w, h);
        }
        render_pass.draw(0..3, 0..1);
    }

    /// Composite layer by layer, so a higher layer refracts the glass below it:
    /// the lower layers are already composited into the backdrop the higher
    /// layer bends.
    pub fn render_layers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
        scene: &Scene,
    ) {
        if frame.size.0 == 0 || frame.size.1 == 0 {
            return;
        }
        let layers = scene.z_layers();
        if layers.is_empty() {
            self.copy_background_to(device, encoder, frame.content, frame.target);
            return;
        }
        let n = layers.len();
        let mids = if n > 1 {
            Some((
                Mid::new(device, frame.size, self.format, "liquidity-mid-a"),
                Mid::new(device, frame.size, self.format, "liquidity-mid-b"),
            ))
        } else {
            None
        };
        let surfaces = (
            Mid::new(device, frame.size, SURFACE_FORMAT, "liquidity-surface-a"),
            Mid::new(device, frame.size, SURFACE_FORMAT, "liquidity-surface-b"),
            Mid::new(
                device,
                frame.size,
                SURFACE_FORMAT,
                "liquidity-surface-blank",
            ),
        );
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("liquidity-clear-surface"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &surfaces.2.view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }

        let mut prev: wgpu::TextureView = frame.content.clone();
        let mut lower_surface = surfaces.2.view.clone();
        self.ensure_layer_uniforms(device, n);
        for (i, z) in layers.iter().enumerate() {
            self.ensure_scratch(device, frame.size);
            let uniforms = &self.layer_uniforms[i];
            let scratch = self.scratch.as_ref().expect("scratch");
            let tmp = scratch.tmp_view.clone();
            let frost = scratch.frost_view.clone();
            let frost_scissor =
                scene_union(scene, frame.scale, 2.0, frame.size.0, frame.size.1, None);
            let frost_radius = scene
                .glasses()
                .iter()
                .filter(|g| g.z == *z)
                .map(|g| scene.effective_material(g).frost)
                .fold(0.0f32, f32::max)
                .min(64.0)
                * frame.scale;
            queue.write_buffer(
                &self.blur_params_h,
                0,
                bytemuck::bytes_of(&BlurParams {
                    dir: [1.0, 0.0, 0.0, 0.0],
                    texel_radius: [
                        1.0 / frame.size.0 as f32,
                        1.0 / frame.size.1 as f32,
                        frost_radius,
                        0.0,
                    ],
                }),
            );
            queue.write_buffer(
                &self.blur_params_v,
                0,
                bytemuck::bytes_of(&BlurParams {
                    dir: [0.0, 1.0, 0.0, 0.0],
                    texel_radius: [
                        1.0 / frame.size.0 as f32,
                        1.0 / frame.size.1 as f32,
                        frost_radius,
                        0.0,
                    ],
                }),
            );
            self.blur_pass(
                device,
                encoder,
                &prev,
                &tmp,
                &self.blur_params_h,
                frost_scissor,
            );
            self.blur_pass(
                device,
                encoder,
                &tmp,
                &frost,
                &self.blur_params_v,
                frost_scissor,
            );

            let last = i + 1 == n;
            let surface_target = if i % 2 == 0 {
                surfaces.0.view.clone()
            } else {
                surfaces.1.view.clone()
            };
            let target_view = if last {
                frame.target.clone()
            } else {
                let (a, b) = mids.as_ref().expect("mids");
                if i % 2 == 0 {
                    b.view.clone()
                } else {
                    a.view.clone()
                }
            };
            let count = self.write_glasses(queue, &uniforms.glasses, scene, None);
            self.write_globals(queue, &uniforms.globals, frame, scene, count, *z as f32);
            self.copy_background_to(device, encoder, &prev, &target_view);
            let sc = scene_union(
                scene,
                frame.scale,
                2.0,
                frame.size.0,
                frame.size.1,
                Some(*z),
            );
            self.glass_pass(
                device,
                encoder,
                &GlassPass {
                    globals: &uniforms.globals,
                    glasses: &uniforms.glasses,
                    content: &prev,
                    frost: &frost,
                    lower_surface: &lower_surface,
                    surface_target: &surface_target,
                    target: &target_view,
                    scissor: sc,
                },
            );
            if !last {
                prev = target_view;
                lower_surface = surface_target;
            }
        }
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
        scene: &Scene,
    ) {
        self.render_layers(device, queue, encoder, frame, scene);
    }

    fn blur_pass(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        src: &wgpu::TextureView,
        dst: &wgpu::TextureView,
        params: &wgpu::Buffer,
        scissor: Option<(u32, u32, u32, u32)>,
    ) {
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("liquidity-blur-bind-group"),
            layout: &self.blur_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(src),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Buffer(params.as_entire_buffer_binding()),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("liquidity-blur-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.blur_pipeline);
        pass.set_bind_group(0, &bg, &[]);
        if let Some((x, y, w, h)) = scissor {
            pass.set_scissor_rect(x, y, w, h);
        }
        pass.draw(0..3, 0..1);
    }
}
