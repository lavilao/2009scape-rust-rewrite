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
}

impl GpuVertex {
    const ATTRS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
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

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec3<f32>,
};
struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) world: vec3<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    out.clip = u.view_proj * vec4<f32>(in.pos, 1.0);
    out.color = in.color;
    out.world = in.pos;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // flat facet normal in world space (RS-style per-face lighting)
    var n = normalize(cross(dpdx(in.world), dpdy(in.world)));
    if n.y < 0.0 { n = -n; } // terrain is viewed from above
    let l = clamp(dot(n, normalize(u.sun.xyz)), 0.0, 1.0);
    let shade = 0.62 + 0.38 * l;
    return vec4<f32>(in.color * shade, 1.0);
}
"#;

const HUD_WGSL: &str = r#"
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VsOut {
    // fullscreen triangle; NDC -1,-1 is the top-left in WebGPU
    var p = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    var uv = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 0.0), vec2<f32>(2.0, 0.0), vec2<f32>(0.0, 2.0));
    var out: VsOut;
    out.pos = vec4<f32>(p[vi], 0.0, 1.0);
    out.uv = uv[vi];
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(tex, samp, in.uv);
}
"#;

/// Why a frame could not be presented; the app falls back to software.
#[derive(Debug)]
pub enum GpuFrameError {
    /// Surface lost/outdated: unrecoverable for this renderer instance.
    Lost,
}

/// A live wgpu renderer bound to a window. `None` from [`GpuRenderer::new`]
/// means "no adapter / no surface" and the caller must use software.
pub struct GpuRenderer {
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

    hud_pipe: wgpu::RenderPipeline,
    hud_bind: Option<wgpu::BindGroup>,
    hud_sampler: wgpu::Sampler,
    hud_texture: Option<wgpu::Texture>,
    hud_w: u32,
    hud_h: u32,
    hud_staging: Vec<u8>,
}

impl GpuRenderer {
    /// Creates the GPU stack for `window`; `None` when the platform has no
    /// usable adapter or cannot create a surface (headless CI, no drivers).
    pub fn new(window: std::sync::Arc<winit::window::Window>) -> Option<Self> {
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
        // prefer an srgb swapchain format so HUD blending matches the
        // software renderer's gamma space
        let caps = surface.get_capabilities(&adapter);
        if let Some(srgb) = caps.formats.iter().copied().find(|f| {
            matches!(
                f,
                wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb
            )
        }) {
            config.format = srgb;
        }
        surface.configure(&device, &config);
        let depth = Self::make_depth(&device, config.width, config.height);

        // ---- world pipeline (uniform: view_proj + sun) ----------------------
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world-uniform-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Uniforms>() as u64),
                },
                count: None,
            }],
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
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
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
                    format: config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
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

        // ---- hud pipeline (fullscreen triangle sampling the UI texture) ---
        let hud_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hud-layout"),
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
        let hud_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hud.wgsl"),
            source: wgpu::ShaderSource::Wgsl(HUD_WGSL.into()),
        });
        let hud_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hud-pipeline-layout"),
            bind_group_layouts: &[Some(&hud_layout)],
            immediate_size: 0,
        });
        let hud_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hud-pipeline"),
            layout: Some(&hud_pipe_layout),
            vertex: wgpu::VertexState {
                module: &hud_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &hud_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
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
        let hud_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("hud-sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let empty = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("empty"),
            contents: &[],
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX,
        });
        Some(Self {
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
            hud_pipe,
            hud_bind: None,
            hud_sampler,
            hud_texture: None,
            hud_w: 0,
            hud_h: 0,
            hud_staging: Vec::new(),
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
        self.terrain_len = idx.len() as u32;
        self.terrain_vbuf = self.make_vbuf(verts);
        self.terrain_ibuf = self.make_ibuf(idx);
    }

    /// Replaces the static world-object mesh (l-file locs).
    pub fn upload_objects(&mut self, verts: &[GpuVertex], idx: &[u32]) {
        self.objects_len = idx.len() as u32;
        self.objects_vbuf = self.make_vbuf(verts);
        self.objects_ibuf = self.make_ibuf(idx);
    }

    /// Replaces the per-frame dynamic mesh (entity markers).
    pub fn upload_markers(&mut self, verts: &[GpuVertex], idx: &[u32]) {
        self.marker_len = idx.len() as u32;
        self.marker_vbuf = self.make_vbuf(verts);
        self.marker_ibuf = self.make_ibuf(idx);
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
    pub fn set_camera(&mut self, view_proj: &Mat4) {
        self.queue.write_buffer(
            &self.uniform_buf,
            0,
            bytemuck::bytes_of(&Uniforms {
                view_proj: *view_proj,
                sun: [SUN[0], SUN[1], SUN[2], 0.0],
            }),
        );
    }

    /// Uploads the software `Screen` (0xAARRGGBB) as the HUD texture.
    pub fn upload_hud(&mut self, pixels: &[u32], w: usize, h: usize) {
        if w == 0 || h == 0 || pixels.len() < w * h {
            return;
        }
        let (w, h) = (w as u32, h as u32);
        if self.hud_w != w || self.hud_h != h || self.hud_texture.is_none() {
            self.hud_w = w;
            self.hud_h = h;
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("hud-texture"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&Default::default());
            let bind = self.make_hud_bind(&view);
            self.hud_texture = Some(texture);
            self.hud_bind = Some(bind);
        }
        let texture = self.hud_texture.as_ref().expect("hud texture just made");
        self.hud_staging.clear();
        self.hud_staging.reserve(w as usize * h as usize * 4);
        for &px in &pixels[..w as usize * h as usize] {
            self.hud_staging.push(((px >> 16) & 0xFF) as u8); // R
            self.hud_staging.push(((px >> 8) & 0xFF) as u8); // G
            self.hud_staging.push((px & 0xFF) as u8); // B
            self.hud_staging.push(((px >> 24) & 0xFF) as u8); // A
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.hud_staging,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
    }

    fn make_hud_bind(&self, view: &wgpu::TextureView) -> wgpu::BindGroup {
        let layout = self.hud_pipe.get_bind_group_layout(0);
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hud-bind"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.hud_sampler),
                },
            ],
        })
    }

    /// Draws one frame: world (terrain + markers) then the HUD quad on top.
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

            if let Some(bind) = &self.hud_bind {
                pass.set_pipeline(&self.hud_pipe);
                pass.set_bind_group(0, bind, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The WGSL sources must parse and validate (naga) — CI machines have
    /// no GPU, so this is the only static check the pipelines get there.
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
    fn vertex_layout_is_24_bytes_tight() {
        assert_eq!(std::mem::size_of::<GpuVertex>(), 24);
        assert_eq!(GpuVertex::layout().array_stride, 24);
    }
}
