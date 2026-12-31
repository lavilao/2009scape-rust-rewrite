//! GPU renderer (ADR 001): the wgpu backend for the client.
//!
//! Two pipelines:
//! 1. **world** — vertex-colored triangles (terrain + markers) with
//!    RS-style flat per-face directional lighting, drawn into a depth pass;
//! 2. **hud** — the software `Screen` buffer uploaded as a texture each
//!    frame and alpha-composited on top, so all the existing fontdue UI
//!    (chat, panels, login form) keeps working unchanged.
//!
//! Everything GPU-specific lives here; mesh building and camera math stay
//! pure and testable in [`crate::mesh`] and [`crate::camera3`]. When no
//! adapter is available the caller falls back to `softbuffer` (`--renderer sw`).

use crate::camera3::Mat4;
use rs2009_protocol::texture::{render_texture_with_flags, GlFlags};
use wgpu::util::DeviceExt;

/// World-space sun direction (normalized on upload), RS-ish warm noon light.
pub const SUN: [f32; 3] = [0.35, 1.0, 0.25];
/// Clear color: light sky blue, like the period client's horizon.
pub const SKY: [f32; 4] = [0.52, 0.71, 0.93, 1.0];
/// Depth format of the frame's depth texture. Every pipeline drawn in that
/// render pass must declare this same format: wgpu rejects a pipeline whose
/// depth state does not match the pass (a `None` state is only valid when
/// the pass has no depth attachment).
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

fn is_srgb_surface_format(format: wgpu::TextureFormat) -> bool {
    matches!(
        format,
        wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb
    )
}

/// Depth state for the HUD pipeline: it shares the frame's depth pass, so it
/// declares [`DEPTH_FORMAT`], but it draws last and never writes or tests
/// depth.
fn hud_depth_state() -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(false),
        depth_compare: Some(wgpu::CompareFunction::Always),
        stencil: Default::default(),
        bias: Default::default(),
    }
}

/// Vertex format shared by terrain and marker meshes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuVertex {
    pub pos: [f32; 3],
    pub color: [f32; 3],
    pub uv: [f32; 2],
    /// Cache texture id + 1. Zero selects the original flat face color.
    pub material: u32,
}

impl GpuVertex {
    const ATTRS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x2,
        3 => Uint32,
    ];

    fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRS,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    view_proj: [[f32; 4]; 4],
    sun: [f32; 4],
}

const WORLD_WGSL: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    sun: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var atlas: texture_2d<f32>;
// 1024 slot flags packed four per vector to respect uniform buffer alignment.
struct Materials { slots: array<vec4<u32>, 256>, };
@group(0) @binding(2) var<uniform> materials: Materials;
override srgb_target: bool = true;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) material: u32,
};
struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) material: u32,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    out.clip = u.view_proj * vec4<f32>(in.pos, 1.0);
    out.color = in.color;
    out.world = in.pos;
    out.uv = in.uv;
    out.material = in.material;
    return out;
}

fn material_texel(origin: vec2<i32>, coord: vec2<i32>, flags: u32) -> vec4<f32> {
    let x = select(clamp(coord.x, 0, 63), coord.x & 63, (flags & 2u) != 0u);
    let y = select(clamp(coord.y, 0, 63), coord.y & 63, (flags & 4u) != 0u);
    return textureLoad(atlas, origin + vec2<i32>(x, y), 0);
}

fn sample_material(index: u32, uv: vec2<f32>, flags: u32) -> vec4<f32> {
    let origin = vec2<i32>(i32(index % 16u), i32(index / 16u)) * 64;
    let p = uv * 64.0 - vec2<f32>(0.5);
    let ij = vec2<i32>(floor(p));
    let f = fract(p);
    let a = mix(material_texel(origin, ij, flags), material_texel(origin, ij + vec2<i32>(1, 0), flags), f.x);
    let b = mix(material_texel(origin, ij + vec2<i32>(0, 1), flags), material_texel(origin, ij + vec2<i32>(1, 1), flags), f.x);
    return mix(a, b, f.y);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // flat facet normal in world space (RS-style per-face lighting)
    var n = normalize(cross(dpdx(in.world), dpdy(in.world)));
    if n.y < 0.0 { n = -n; } // terrain is viewed from above
    let l = clamp(dot(n, normalize(u.sun.xyz)), 0.0, 1.0);
    let shade = 0.62 + 0.38 * l;
    var base = in.color;
    if in.material > 0u && in.material <= 1024u {
        let index = in.material - 1u;
        let flags = materials.slots[index / 4u][index % 4u];
        if (flags & 1u) != 0u {
            let rgba = sample_material(index, in.uv, flags);
            if rgba.a <= 0.0 { discard; }
            switch (flags >> 3u) {
                case 2u: { base = clamp(rgba.rgb + in.color, vec3<f32>(0.0), vec3<f32>(1.0)); }
                case 3u: { base = max(rgba.rgb - in.color, vec3<f32>(0.0)); }
                case 4u: { base = clamp(rgba.rgb + in.color - vec3<f32>(0.5), vec3<f32>(0.0), vec3<f32>(1.0)); }
                default: { base = rgba.rgb * in.color; }
            }
        }
    }
    var rgb = base * shade * (1.0 + u.sun.w);
    if srgb_target {
        // Mesh colors are already sRGB. Undo that encoding before an sRGB
        // target encodes the output, otherwise all the colors wash out.
        rgb = select(rgb / 12.92, pow((rgb + 0.055) / 1.055, vec3<f32>(2.4)),
            rgb > vec3<f32>(0.04045));
    }
    return vec4<f32>(rgb, 1.0);
}
"#;

const HUD_WGSL: &str = r#"
@group(0) @binding(0) var tex: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    // One oversized triangle covers the entire viewport.
    let p = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    return vec4<f32>(p[vi], 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    // Fragment coordinates and the software HUD both start at the top left.
    // The HUD texture is the size of the framebuffer, so fetch the same pixel.
    return textureLoad(tex, vec2<i32>(pixel.xy), 0);
}
"#;

struct Hud {
    pipeline: wgpu::RenderPipeline,
    frame: Option<HudFrame>,
    format: wgpu::TextureFormat,
    #[cfg(target_endian = "big")]
    staging: Vec<u8>,
}

struct HudFrame {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    size: wgpu::Extent3d,
}

impl Hud {
    fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hud.wgsl"),
            source: wgpu::ShaderSource::Wgsl(HUD_WGSL.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hud-pipeline"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(hud_depth_state()),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let format = if is_srgb_surface_format(target_format) {
            wgpu::TextureFormat::Bgra8UnormSrgb
        } else {
            wgpu::TextureFormat::Bgra8Unorm
        };
        Self {
            pipeline,
            frame: None,
            format,
            #[cfg(target_endian = "big")]
            staging: Vec::new(),
        }
    }

    fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pixels: &[u32],
        size: wgpu::Extent3d,
    ) {
        if self.frame.as_ref().is_none_or(|frame| frame.size != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("hud-texture"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&Default::default());
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("hud-bind"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                }],
            });
            self.frame = Some(HudFrame {
                texture,
                bind,
                size,
            });
        }
        let frame = self.frame.as_ref().expect("HUD texture just created");
        // 0xAARRGGBB words are already BGRA bytes on our release platforms.
        #[cfg(target_endian = "little")]
        let bytes = bytemuck::cast_slice(pixels);
        #[cfg(target_endian = "big")]
        let bytes = {
            self.staging.clear();
            self.staging.reserve(pixels.len() * 4);
            for &pixel in pixels {
                self.staging.extend_from_slice(&pixel.to_le_bytes());
            }
            &self.staging
        };
        queue.write_texture(
            frame.texture.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.width * 4),
                rows_per_image: Some(size.height),
            },
            size,
        );
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(frame) = &self.frame {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &frame.bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// Why a frame could not be presented; the app falls back to software.
#[derive(Debug)]
pub enum GpuFrameError {
    /// Surface lost/outdated: unrecoverable for this renderer instance.
    Lost,
}

/// World atlas: one 64x64 slot per cache texture, populated on first use.
const TILE_PIXELS: u32 = 64;
const ATLAS_COLS: u32 = 16;
const ATLAS_SLOTS: usize = 1024;

struct WorldAtlas {
    image: wgpu::Texture,
    flags: wgpu::Buffer,
    cache: Option<rs2009_protocol::cache::DiskCache>,
    attempted: [bool; ATLAS_SLOTS],
}

impl WorldAtlas {
    fn new(device: &wgpu::Device, cache_dir: Option<&std::path::Path>) -> Self {
        let image = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("530 material atlas"),
            texture_binding_view_dimension: None,
            size: wgpu::Extent3d {
                width: ATLAS_COLS * TILE_PIXELS,
                height: (ATLAS_SLOTS as u32 / ATLAS_COLS) * TILE_PIXELS,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let flags = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("530 material flags"),
            size: ATLAS_SLOTS as u64 * 4,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            image,
            flags,
            cache: cache_dir.and_then(rs2009_protocol::cache::DiskCache::open_optional),
            attempted: [false; ATLAS_SLOTS],
        }
    }

    fn prepare(&mut self, queue: &wgpu::Queue, verts: &[GpuVertex]) {
        let Some(cache) = &self.cache else {
            return;
        };
        for v in verts {
            let Some(id) = v.material.checked_sub(1).map(|id| id as usize) else {
                continue;
            };
            let Some(once) = self.attempted.get_mut(id) else {
                continue;
            };
            if std::mem::replace(once, true) {
                continue;
            }
            if let Some((rgba, flags)) =
                render_texture_with_flags(cache, id as u16, TILE_PIXELS as usize)
            {
                self.upload(queue, id, &rgba, flags);
            }
        }
    }

    fn upload(&self, queue: &wgpu::Queue, id: usize, rgba: &[u8], flags: GlFlags) {
        if id >= ATLAS_SLOTS || rgba.len() != (TILE_PIXELS * TILE_PIXELS * 4) as usize {
            return;
        }
        let mode = 1
            | (u32::from(flags.wrap_s) << 1)
            | (u32::from(flags.wrap_t) << 2)
            | (u32::from(flags.blend_mode) << 3);
        queue.write_buffer(&self.flags, id as u64 * 4, bytemuck::bytes_of(&mode));
        let id = id as u32;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.image,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: (id % ATLAS_COLS) * TILE_PIXELS,
                    y: (id / ATLAS_COLS) * TILE_PIXELS,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(TILE_PIXELS * 4),
                rows_per_image: Some(TILE_PIXELS),
            },
            wgpu::Extent3d {
                width: TILE_PIXELS,
                height: TILE_PIXELS,
                depth_or_array_layers: 1,
            },
        );
    }
}

fn world_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    cache_dir: Option<&std::path::Path>,
) -> (
    WorldAtlas,
    wgpu::Buffer,
    wgpu::BindGroup,
    wgpu::RenderPipeline,
) {
    let atlas = WorldAtlas::new(device, cache_dir);
    let atlas_view = atlas.image.create_view(&Default::default());
    // ---- world pipeline (uniform: view_proj + sun) ----------------------
    let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("world-uniform-layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Uniforms>() as u64),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                count: None,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                count: None,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(ATLAS_SLOTS as u64 * 4),
                },
            },
        ],
    });
    let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("world-uniforms"),
        contents: bytemuck::bytes_of(&Uniforms {
            view_proj: [[0.0; 4]; 4],
            sun: [SUN[0], SUN[1], SUN[2], 0.0],
        }),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let world_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("world-bind"),
        layout: &uniform_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&atlas_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: atlas.flags.as_entire_binding(),
            },
        ],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("world.wgsl"),
        source: wgpu::ShaderSource::Wgsl(WORLD_WGSL.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("world-layout"),
        bind_group_layouts: &[Some(&uniform_layout)],
        immediate_size: 0,
    });
    let world_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("world-pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[Some(GpuVertex::layout())],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[(
                    "srgb_target",
                    if is_srgb_surface_format(format) {
                        1.0
                    } else {
                        0.0
                    },
                )],
                ..Default::default()
            },
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    (atlas, uniform_buf, world_bind, world_pipe)
}

pub struct GpuRenderer {
    atlas: WorldAtlas,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    depth: wgpu::TextureView,

    uniform_buf: wgpu::Buffer,
    world_bind: wgpu::BindGroup,
    world_pipe: wgpu::RenderPipeline,

    terrain_vbuf: wgpu::Buffer,
    terrain_ibuf: wgpu::Buffer,
    terrain_len: u32,
    /// Static world objects (l-file locs), rebuilt with the terrain.
    objects_vbuf: wgpu::Buffer,
    objects_ibuf: wgpu::Buffer,
    objects_len: u32,
    marker_vbuf: wgpu::Buffer,
    marker_ibuf: wgpu::Buffer,
    marker_len: u32,

    hud: Hud,
}

impl GpuRenderer {
    /// Creates the GPU stack for `window`; `None` when the platform has no
    /// usable adapter or cannot create a surface (headless CI, no drivers).
    pub fn new(
        window: std::sync::Arc<winit::window::Window>,
        cache_dir: Option<&std::path::Path>,
    ) -> Option<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone()).ok()?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .ok()?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("rs2009-client"),
            ..Default::default()
        }))
        .ok()?;

        let size = window.inner_size();
        let (width, height) = (size.width.max(1), size.height.max(1));
        let mut config = surface
            .get_default_config(&adapter, width, height)
            .or_else(|| {
                // some windowing stacks report no present modes pre-configure;
                // fall back to the mandated minimum
                let caps = surface.get_capabilities(&adapter);
                let format = *caps.formats.first()?;
                Some(wgpu::SurfaceConfiguration {
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    format,
                    color_space: wgpu::SurfaceColorSpace::Auto,
                    width,
                    height,
                    present_mode: wgpu::PresentMode::Fifo,
                    desired_maximum_frame_latency: 2,
                    alpha_mode: wgpu::CompositeAlphaMode::Auto,
                    view_formats: vec![],
                })
            })?;
        // Prefer sRGB so the swapchain can encode the linear blend result.
        let caps = surface.get_capabilities(&adapter);
        if let Some(srgb) = caps
            .formats
            .iter()
            .copied()
            .find(|&f| is_srgb_surface_format(f))
        {
            config.format = srgb;
        }
        surface.configure(&device, &config);
        let depth = Self::make_depth(&device, config.width, config.height);

        let (atlas, uniform_buf, world_bind, world_pipe) =
            world_pipeline(&device, config.format, cache_dir);
        let hud = Hud::new(&device, config.format);

        let empty = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("empty"),
            contents: &[],
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX,
        });
        Some(Self {
            atlas,
            device,
            queue,
            surface,
            config,
            depth,
            uniform_buf,
            world_bind,
            world_pipe,
            terrain_vbuf: empty.clone(),
            terrain_ibuf: empty.clone(),
            terrain_len: 0,
            objects_vbuf: empty.clone(),
            objects_ibuf: empty.clone(),
            objects_len: 0,
            marker_vbuf: empty.clone(),
            marker_ibuf: empty,
            marker_len: 0,
            hud,
        })
    }

    fn make_depth(device: &wgpu::Device, w: u32, h: u32) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("depth"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default())
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        self.depth = Self::make_depth(&self.device, w, h);
    }

    /// Replaces the static world mesh (terrain) for the loaded region.
    pub fn upload_terrain(&mut self, verts: &[GpuVertex], idx: &[u32]) {
        self.atlas.prepare(&self.queue, verts);
        self.terrain_len = idx.len() as u32;
        self.terrain_vbuf = self.make_vbuf(verts);
        self.terrain_ibuf = self.make_ibuf(idx);
    }

    /// Replaces the static world-object mesh (l-file locs).
    pub fn upload_objects(&mut self, verts: &[GpuVertex], idx: &[u32]) {
        self.atlas.prepare(&self.queue, verts);
        self.objects_len = idx.len() as u32;
        self.objects_vbuf = self.make_vbuf(verts);
        self.objects_ibuf = self.make_ibuf(idx);
    }

    /// Replaces the per-frame dynamic mesh (entity markers).
    pub fn upload_markers(&mut self, verts: &[GpuVertex], idx: &[u32]) {
        self.atlas.prepare(&self.queue, verts);
        self.marker_len = idx.len() as u32;
        Self::write_dynamic(
            &self.device,
            &self.queue,
            &mut self.marker_vbuf,
            bytemuck::cast_slice(verts),
            wgpu::BufferUsages::VERTEX,
        );
        Self::write_dynamic(
            &self.device,
            &self.queue,
            &mut self.marker_ibuf,
            bytemuck::cast_slice(idx),
            wgpu::BufferUsages::INDEX,
        );
    }

    fn write_dynamic(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        buffer: &mut wgpu::Buffer,
        bytes: &[u8],
        usage: wgpu::BufferUsages,
    ) {
        if bytes.is_empty() {
            return;
        }
        if buffer.size() < bytes.len() as u64 {
            *buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("dynamic entity mesh"),
                size: (bytes.len() as u64).next_power_of_two(),
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        queue.write_buffer(buffer, 0, bytes);
    }

    fn make_vbuf(&self, verts: &[GpuVertex]) -> wgpu::Buffer {
        self.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("verts"),
                contents: bytemuck::cast_slice(verts),
                usage: wgpu::BufferUsages::VERTEX,
            })
    }

    fn make_ibuf(&self, idx: &[u32]) -> wgpu::Buffer {
        self.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("indices"),
                contents: bytemuck::cast_slice(idx),
                usage: wgpu::BufferUsages::INDEX,
            })
    }

    /// Sets the view-projection for this frame.
    pub fn set_camera(&mut self, view_proj: &Mat4, brightness: f32) {
        self.queue.write_buffer(
            &self.uniform_buf,
            0,
            bytemuck::bytes_of(&Uniforms {
                view_proj: *view_proj,
                sun: [SUN[0], SUN[1], SUN[2], brightness - 1.0],
            }),
        );
    }

    /// Uploads the software `Screen` (0xAARRGGBB) as the HUD texture.
    pub fn upload_hud(&mut self, pixels: &[u32], w: usize, h: usize) {
        if w == 0 || h == 0 || pixels.len() < w * h {
            return;
        }
        self.hud.upload(
            &self.device,
            &self.queue,
            &pixels[..w * h],
            wgpu::Extent3d {
                width: w as u32,
                height: h as u32,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Draws one frame: world (terrain + markers) then the HUD on top.
    /// A `Lost` error means the caller should switch to the software path.
    pub fn render(&mut self) -> Result<(), GpuFrameError> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) => f,
            wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            // transient: skip this frame, the next one will retry
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(())
            }
            wgpu::CurrentSurfaceTexture::Outdated
            | wgpu::CurrentSurfaceTexture::Lost
            | wgpu::CurrentSurfaceTexture::Validation => return Err(GpuFrameError::Lost),
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("world+hud"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: SKY[0] as f64,
                            g: SKY[1] as f64,
                            b: SKY[2] as f64,
                            a: SKY[3] as f64,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            pass.set_pipeline(&self.world_pipe);
            pass.set_bind_group(0, &self.world_bind, &[]);
            if self.terrain_len > 0 {
                pass.set_vertex_buffer(0, self.terrain_vbuf.slice(..));
                pass.set_index_buffer(self.terrain_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.terrain_len, 0, 0..1);
            }
            if self.objects_len > 0 {
                pass.set_vertex_buffer(0, self.objects_vbuf.slice(..));
                pass.set_index_buffer(self.objects_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.objects_len, 0, 0..1);
            }
            if self.marker_len > 0 {
                pass.set_vertex_buffer(0, self.marker_vbuf.slice(..));
                pass.set_index_buffer(self.marker_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.marker_len, 0, 0..1);
            }

            self.hud.draw(&mut pass);
        }

        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Validate WGSL even when no graphics adapter is available.
    #[test]
    fn shaders_parse_and_validate() {
        for (name, src) in [("world", WORLD_WGSL), ("hud", HUD_WGSL)] {
            let module = wgpu::naga::front::wgsl::parse_str(src)
                .unwrap_or_else(|err| panic!("{name} shader: {err}"));
            let info = wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|err| panic!("{name} shader validation: {err}"));
            let _ = info;
        }
    }

    #[test]
    fn hud_pipeline_declares_the_frame_depth_format() {
        // regression: the HUD pipeline had `depth_stencil: None` while the
        // frame pass carries a depth attachment, which panics wgpu at the
        // first frame ('Render pipeline targets are incompatible with
        // render pass')
        let hud = hud_depth_state();
        assert_eq!(hud.format, DEPTH_FORMAT);
        assert_eq!(hud.depth_write_enabled, Some(false));
        assert_eq!(hud.depth_compare, Some(wgpu::CompareFunction::Always));
    }

    #[test]
    #[ignore = "needs a Vulkan adapter; exercised with Mesa in CI"]
    fn hud_preserves_screen_pixel_positions() {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(desc);
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
            .expect("Vulkan adapter for the offscreen HUD test");
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .expect("Vulkan device for the offscreen HUD test");

        let size = wgpu::Extent3d {
            width: 3,
            height: 2,
            depth_or_array_layers: 1,
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("HUD test target"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        let depth = GpuRenderer::make_depth(&device, size.width, size.height);
        let row_pitch = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("HUD test readback"),
            size: u64::from(row_pitch * size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut hud = Hud::new(&device, format);
        // The two rows are deliberately different, including one transparent
        // pixel that must leave the underlying framebuffer intact.
        let pixels = [
            0xFFFF0000, 0xFF00FF00, 0, 0xFF0000FF, 0xFFFF00FF, 0xFF00FFFF,
        ];
        hud.upload(&device, &queue, &pixels, size);
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("HUD test pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            hud.draw(&mut pass);
        }
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_pitch),
                    rows_per_image: None,
                },
            },
            size,
        );
        queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        let (send, recv) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            send.send(result).unwrap()
        });
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        recv.recv().unwrap().unwrap();
        let mapped = slice.get_mapped_range().expect("readback is mapped");
        for (i, pixel) in pixels.into_iter().enumerate() {
            let [_, r, g, b] = pixel.to_be_bytes();
            let (x, y) = (i % size.width as usize, i / size.width as usize);
            let start = y * row_pitch as usize + x * 4;
            assert_eq!(&mapped[start..start + 4], &[r, g, b, 255], "({x}, {y})");
        }
    }

    #[test]
    #[ignore = "needs a Vulkan adapter; exercised with Mesa in CI"]
    fn world_texture_reaches_frame() {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(desc);
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let (w, h) = (2, 1);
        let size = wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("world texture verification"),
            texture_binding_view_dimension: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let depth = GpuRenderer::make_depth(&device, w, h);
        let view = target.create_view(&Default::default());
        let (atlas, uniform, bind, pipeline) = world_pipeline(&device, format, None);
        let mut rgba = Vec::with_capacity((TILE_PIXELS * TILE_PIXELS * 4) as usize);
        for _ in 0..TILE_PIXELS {
            for x in 0..TILE_PIXELS {
                rgba.extend(if x < TILE_PIXELS / 2 {
                    [255, 0, 0, 255]
                } else {
                    [0, 255, 0, 255]
                });
            }
        }
        atlas.upload(&queue, 6, &rgba, GlFlags::default());
        let test_uniform = Uniforms {
            view_proj: [
                [1., 0., 0., 0.],
                [0., 1., 0., 0.],
                [0., 0., 1., 0.],
                [0., 0., 0., 1.],
            ],
            sun: [0., 0., 1., 0.],
        };
        queue.write_buffer(&uniform, 0, bytemuck::bytes_of(&test_uniform));
        let vertex = |x, y, u, v| GpuVertex {
            pos: [x, y, 0.5],
            color: [1., 1., 0.],
            uv: [u, v],
            material: 7,
        };
        let vertices = [
            vertex(-1., -1., 0., 0.),
            vertex(1., -1., 1., 0.),
            vertex(1., 1., 1., 1.),
            vertex(-1., -1., 0., 0.),
            vertex(1., 1., 1., 1.),
            vertex(-1., 1., 0., 1.),
        ];
        let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("world texture verification vertices"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let pitch = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("world texture verification readback"),
            size: u64::from(pitch),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.draw(0..6, 0..1);
        }
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(pitch),
                    rows_per_image: None,
                },
            },
            size,
        );
        queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        let (send, recv) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            send.send(result).unwrap()
        });
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        recv.recv().unwrap().unwrap();
        let pixels = slice.get_mapped_range().unwrap();
        // The flat face color is blue; the fragments must come from two
        // different areas of the authored texture instead.
        assert!(
            pixels[0] > 130 && pixels[1] == 0 && pixels[2] == 0,
            "left {:?}",
            &pixels[..4]
        );
        assert!(
            pixels[4] == 0 && pixels[5] > 130 && pixels[6] == 0,
            "right {:?}",
            &pixels[4..8]
        );
    }

    #[test]
    fn vertex_layout_is_36_bytes_tight() {
        assert_eq!(std::mem::size_of::<GpuVertex>(), 36);
        assert_eq!(GpuVertex::layout().array_stride, 36);
    }
}
