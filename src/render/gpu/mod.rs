pub mod frame;
pub mod textures;

use crate::render::mesh::{self, MeshData, Vertex};
use crate::render::scene::{FrameUniforms, ObjectUniforms, StaticMeshId};
use crate::render::texgen::{generate_table_textures_with_art, lower, ArtImage};
use crate::render::EnvMapData;
use crate::tables::TableDef;
use std::collections::HashMap;
use std::num::NonZeroU64;
use wgpu::util::DeviceExt;

pub const SHADOW_SIZE: u32 = 1024;
pub const MAX_DRAWS: usize = 512;
pub const MAX_PARTICLES: usize = 256;

pub struct GpuMesh {
    pub vb: wgpu::Buffer,
    pub ib: wgpu::Buffer,
    pub index_count: u32,
}

pub struct MaterialTextures {
    pub bind_group: wgpu::BindGroup,
    _textures: [wgpu::Texture; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ParticleVert {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct BlurParams {
    pub dir_texel: [f32; 4],
}

pub struct GpuRenderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    pub backend_name: &'static str,
    pub hdr_format: wgpu::TextureFormat,
    pub encode_srgb: bool,

    // Targets
    pub hdr_view: wgpu::TextureView,
    pub depth_view: wgpu::TextureView,
    pub shadow_view: wgpu::TextureView,
    pub bloom_a_view: wgpu::TextureView,
    pub bloom_b_view: wgpu::TextureView,
    pub bloom_w: u32,
    pub bloom_h: u32,

    // Uniform buffers & samplers
    pub frame_ubo: wgpu::Buffer,
    pub obj_ubo: wgpu::Buffer,
    pub obj_stride: u32,
    pub blur_h_ubo: wgpu::Buffer,
    pub blur_v_ubo: wgpu::Buffer,
    pub particle_vb: wgpu::Buffer,

    pub shadow_samp: wgpu::Sampler,
    pub env_samp: wgpu::Sampler,
    pub mat_samp: wgpu::Sampler,
    pub clamp_samp: wgpu::Sampler,

    // Layouts
    pub mat_bgl: wgpu::BindGroupLayout,
    pub frame_bgl: wgpu::BindGroupLayout,
    pub obj_bgl: wgpu::BindGroupLayout,
    pub post_frame_bgl: wgpu::BindGroupLayout,
    pub composite_bgl: wgpu::BindGroupLayout,

    // Dynamic bind groups rebuilt on resize / env / table change
    pub frame_bg: wgpu::BindGroup,
    pub obj_bg: wgpu::BindGroup,
    pub backdrop_bg: wgpu::BindGroup,
    pub bright_bg: wgpu::BindGroup,
    pub blur_h_bg: wgpu::BindGroup,
    pub blur_v_bg: wgpu::BindGroup,
    pub blur_h2_bg: wgpu::BindGroup,
    pub blur_v2_bg: wgpu::BindGroup,
    pub composite_bg: wgpu::BindGroup,

    // Envmap
    _env_tex: wgpu::Texture,
    pub env_view: wgpu::TextureView,

    // Pipelines
    pub shadow_pipe: wgpu::RenderPipeline,
    pub backdrop_pipe: wgpu::RenderPipeline,
    pub pbr_opaque_pipe: wgpu::RenderPipeline,
    pub pbr_trans_pipe: wgpu::RenderPipeline,
    pub particle_pipe: wgpu::RenderPipeline,
    pub bright_pipe: wgpu::RenderPipeline,
    pub blur_pipe: wgpu::RenderPipeline,
    pub composite_pipe: wgpu::RenderPipeline,

    // Per-table resources
    pub meshes: HashMap<StaticMeshId, GpuMesh>,
    pub mat_const: MaterialTextures,
    pub mat_lower: Option<MaterialTextures>,
    pub mat_upper: Option<MaterialTextures>,
    pub mat_props: Option<MaterialTextures>,
    pub mat_cabinet: Option<MaterialTextures>,
}

fn concat_shader(src: &str) -> String {
    let common = include_str!("../shaders/common.wgsl");
    format!("{common}\n{src}")
}

fn upload_mesh(device: &wgpu::Device, data: &MeshData, label: &str) -> GpuMesh {
    let (verts, idxs): (&[Vertex], &[u32]) = if data.vertices.is_empty() || data.indices.is_empty() {
        (&[], &[])
    } else {
        (&data.vertices, &data.indices)
    };
    let vb = if verts.is_empty() {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: 64,
            usage: wgpu::BufferUsages::VERTEX,
            mapped_at_creation: false,
        })
    } else {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(verts),
            usage: wgpu::BufferUsages::VERTEX,
        })
    };
    let ib = if idxs.is_empty() {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: 16,
            usage: wgpu::BufferUsages::INDEX,
            mapped_at_creation: false,
        })
    } else {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(idxs),
            usage: wgpu::BufferUsages::INDEX,
        })
    };
    GpuMesh {
        vb,
        ib,
        index_count: idxs.len() as u32,
    }
}

fn create_screen_targets(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    hdr_format: wgpu::TextureFormat,
) -> (wgpu::TextureView, wgpu::TextureView, wgpu::TextureView, wgpu::TextureView, u32, u32) {
    let w = width.max(1);
    let h = height.max(1);
    let bw = (w / 2).max(1);
    let bh = (h / 2).max(1);

    let hdr_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hdr_scene"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: hdr_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scene_depth"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth24Plus,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let make_bloom = |label: &str| {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: bw, height: bh, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: hdr_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default())
    };
    (
        hdr_tex.create_view(&wgpu::TextureViewDescriptor::default()),
        depth_tex.create_view(&wgpu::TextureViewDescriptor::default()),
        make_bloom("bloom_a"),
        make_bloom("bloom_b"),
        bw,
        bh,
    )
}

impl GpuRenderer {
    pub async fn init(
        canvas: web_sys::HtmlCanvasElement,
        width: u32,
        height: u32,
        table: &TableDef,
        env: &EnvMapData,
        prefer_webgpu: bool,
    ) -> Result<Self, String> {
        let backends = if prefer_webgpu {
            wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL
        } else {
            wgpu::Backends::GL
        };
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
            .map_err(|e| format!("create_surface failed: {e}"))?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .map_err(|e| format!("request_adapter failed: {e}"))?;

        let info = adapter.get_info();
        let is_gl = info.backend == wgpu::Backend::Gl;
        let backend_name = if is_gl { "webgl2" } else { "webgpu" };

        let required_limits = if is_gl {
            wgpu::Limits::downlevel_webgl2_defaults()
        } else {
            wgpu::Limits::default()
        };

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("tdf_device"),
                required_features: wgpu::Features::empty(),
                required_limits,
                memory_hints: wgpu::MemoryHints::default(),
                trace: wgpu::Trace::Off,
            })
            .await
            .map_err(|e| format!("request_device failed: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        let surface_format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let encode_srgb = !surface_format.is_srgb();

        let w = width.max(1);
        let h = height.max(1);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: w,
            height: h,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        // Pick Rgba16Float only if renderable, filterable, AND blendable (avoids WebGL2 EXT_float_blend errors)
        let f16 = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
        let can_render_f16 = f16.allowed_usages.contains(
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        ) && f16.flags.contains(wgpu::TextureFormatFeatureFlags::FILTERABLE)
            && (!is_gl || f16.flags.contains(wgpu::TextureFormatFeatureFlags::BLENDABLE));
        let hdr_format = if can_render_f16 {
            wgpu::TextureFormat::Rgba16Float
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };

        let (hdr_view, depth_view, bloom_a_view, bloom_b_view, bloom_w, bloom_h) =
            create_screen_targets(&device, w, h, hdr_format);

        // Shadow map (Depth32Float supported on both WebGPU and WebGL2)
        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow_map"),
            size: wgpu::Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let shadow_samp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow_samp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let env_samp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("env_samp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let mat_samp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("mat_samp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let clamp_samp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("clamp_samp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let (env_tex, env_view) = textures::upload_envmap(&device, &queue, env);

        let obj_align = device.limits().min_uniform_buffer_offset_alignment.max(256);
        let obj_stride = ((std::mem::size_of::<ObjectUniforms>() as u32).div_ceil(obj_align)) * obj_align;

        let frame_ubo = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame_ubo"),
            size: std::mem::size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let obj_ubo = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("obj_ubo"),
            size: (obj_stride as usize * MAX_DRAWS) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let blur_h_ubo = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("blur_h_ubo"),
            contents: bytemuck::bytes_of(&BlurParams {
                dir_texel: [1.0 / bloom_w as f32, 0.0, 0.0, 0.0],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let blur_v_ubo = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("blur_v_ubo"),
            contents: bytemuck::bytes_of(&BlurParams {
                dir_texel: [0.0, 1.0 / bloom_h as f32, 0.0, 0.0],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let particle_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particle_vb"),
            size: (MAX_PARTICLES * 6 * std::mem::size_of::<ParticleVert>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Bind Group Layouts
        let frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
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
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::Cube,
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
            ],
        });

        let obj_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("obj_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(obj_stride as u64),
                },
                count: None,
            }],
        });

        let mat_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mat_bgl"),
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
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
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
            ],
        });

        let post_frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post_frame_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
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
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let backdrop_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("backdrop_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let composite_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("composite_bgl"),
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
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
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
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        // Bind groups
        let frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame_bg"),
            layout: &frame_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame_ubo.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&shadow_samp) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&env_view) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&env_samp) },
            ],
        });

        let obj_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("obj_bg"),
            layout: &obj_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &obj_ubo,
                    offset: 0,
                    size: NonZeroU64::new(obj_stride as u64),
                }),
            }],
        });

        let backdrop_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("backdrop_bg"),
            layout: &backdrop_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: frame_ubo.as_entire_binding() }],
        });

        let make_post_bg = |buf: &wgpu::Buffer, view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post_bg"),
                layout: &post_frame_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&clamp_samp) },
                ],
            })
        };
        let bright_bg = make_post_bg(&frame_ubo, &hdr_view);
        let blur_h_bg = make_post_bg(&blur_h_ubo, &bloom_a_view);
        let blur_v_bg = make_post_bg(&blur_v_ubo, &bloom_b_view);
        let blur_h2_bg = make_post_bg(&blur_h_ubo, &bloom_a_view);
        let blur_v2_bg = make_post_bg(&blur_v_ubo, &bloom_b_view);

        let composite_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("composite_bg"),
            layout: &composite_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame_ubo.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&hdr_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&bloom_a_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&clamp_samp) },
            ],
        });

        // Shaders
        let pbr_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pbr"),
            source: wgpu::ShaderSource::Wgsl(concat_shader(include_str!("../shaders/pbr.wgsl")).into()),
        });
        let shadow_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shadow"),
            source: wgpu::ShaderSource::Wgsl(concat_shader(include_str!("../shaders/shadow.wgsl")).into()),
        });
        let backdrop_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("backdrop"),
            source: wgpu::ShaderSource::Wgsl(concat_shader(include_str!("../shaders/backdrop.wgsl")).into()),
        });
        let particle_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("particles"),
            source: wgpu::ShaderSource::Wgsl(concat_shader(include_str!("../shaders/particles.wgsl")).into()),
        });
        let bright_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bright"),
            source: wgpu::ShaderSource::Wgsl(concat_shader(include_str!("../shaders/bloom_bright.wgsl")).into()),
        });
        let blur_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("blur"),
            source: wgpu::ShaderSource::Wgsl(concat_shader(include_str!("../shaders/bloom_blur.wgsl")).into()),
        });
        let composite_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("composite"),
            source: wgpu::ShaderSource::Wgsl(concat_shader(include_str!("../shaders/composite.wgsl")).into()),
        });

        let vbl = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 1 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 24, shader_location: 2 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 40, shader_location: 3 },
            ],
        };

        // Shadow pipeline (uses backdrop_bgl with only frame_ubo so shadow_map is NOT bound as RESOURCE during write!)
        let shadow_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow_pl"),
            bind_group_layouts: &[&backdrop_bgl, &obj_bgl],
            push_constant_ranges: &[],
        });
        let shadow_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow_pipe"),
            layout: Some(&shadow_pl),
            vertex: wgpu::VertexState {
                module: &shadow_mod,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    }],
                }],
                compilation_options: Default::default(),
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 1.5, clamp: 0.0 },
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        // PBR pipelines (opaque & translucent)
        let pbr_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pbr_pl"),
            bind_group_layouts: &[&frame_bgl, &obj_bgl, &mat_bgl],
            push_constant_ranges: &[],
        });
        let make_pbr_pipe = |label: &str, blend: Option<wgpu::BlendState>, depth_write: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pbr_pl),
                vertex: wgpu::VertexState {
                    module: &pbr_mod,
                    entry_point: Some("vs_main"),
                    buffers: std::slice::from_ref(&vbl),
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &pbr_mod,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: hdr_format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth24Plus,
                    depth_write_enabled: depth_write,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let pbr_opaque_pipe = make_pbr_pipe("pbr_opaque", None, true);
        let pbr_trans_pipe = make_pbr_pipe("pbr_trans", Some(wgpu::BlendState::ALPHA_BLENDING), false);

        // Backdrop pipeline
        let backdrop_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("backdrop_pl"),
            bind_group_layouts: &[&backdrop_bgl],
            push_constant_ranges: &[],
        });
        let backdrop_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("backdrop_pipe"),
            layout: Some(&backdrop_pl),
            vertex: wgpu::VertexState {
                module: &backdrop_mod,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &backdrop_mod,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth24Plus,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        // Particle additive billboard pipeline
        let part_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("part_pl"),
            bind_group_layouts: &[&backdrop_bgl],
            push_constant_ranges: &[],
        });
        let particle_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("particle_pipe"),
            layout: Some(&part_pl),
            vertex: wgpu::VertexState {
                module: &particle_mod,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<ParticleVert>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 12, shader_location: 1 },
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 20, shader_location: 2 },
                    ],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &particle_mod,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth24Plus,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        // Bloom pipelines
        let post_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post_pl"),
            bind_group_layouts: &[&post_frame_bgl],
            push_constant_ranges: &[],
        });
        let make_fs_pipe = |label: &str, pl: &wgpu::PipelineLayout, module: &wgpu::ShaderModule, fmt: wgpu::TextureFormat| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(pl),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: fmt,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let bright_pipe = make_fs_pipe("bright_pipe", &post_pl, &bright_mod, hdr_format);
        let blur_pipe = make_fs_pipe("blur_pipe", &post_pl, &blur_mod, hdr_format);

        let comp_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("comp_pl"),
            bind_group_layouts: &[&composite_bgl],
            push_constant_ranges: &[],
        });
        let composite_pipe = make_fs_pipe("composite_pipe", &comp_pl, &composite_mod, surface_format);

        let mat_const = textures::upload_fallback_material(&device, &queue, &mat_bgl, &mat_samp);

        let mut renderer = Self {
            device,
            queue,
            surface,
            config,
            backend_name,
            hdr_format,
            encode_srgb,
            hdr_view,
            depth_view,
            shadow_view,
            bloom_a_view,
            bloom_b_view,
            bloom_w,
            bloom_h,
            frame_ubo,
            obj_ubo,
            obj_stride,
            blur_h_ubo,
            blur_v_ubo,
            particle_vb,
            shadow_samp,
            env_samp,
            mat_samp,
            clamp_samp,
            mat_bgl,
            frame_bgl,
            obj_bgl,
            post_frame_bgl,
            composite_bgl,
            frame_bg,
            obj_bg,
            backdrop_bg,
            bright_bg,
            blur_h_bg,
            blur_v_bg,
            blur_h2_bg,
            blur_v2_bg,
            composite_bg,
            _env_tex: env_tex,
            env_view,
            shadow_pipe,
            backdrop_pipe,
            pbr_opaque_pipe,
            pbr_trans_pipe,
            particle_pipe,
            bright_pipe,
            blur_pipe,
            composite_pipe,
            meshes: HashMap::new(),
            mat_const,
            mat_lower: None,
            mat_upper: None,
            mat_props: None,
            mat_cabinet: None,
        };
        renderer.load_table(table, None);
        Ok(renderer)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if self.config.width == w && self.config.height == h {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);

        let (hv, dv, ba, bb, bw, bh) = create_screen_targets(&self.device, w, h, self.hdr_format);
        self.hdr_view = hv;
        self.depth_view = dv;
        self.bloom_a_view = ba;
        self.bloom_b_view = bb;
        self.bloom_w = bw;
        self.bloom_h = bh;

        self.queue.write_buffer(
            &self.blur_h_ubo,
            0,
            bytemuck::bytes_of(&BlurParams { dir_texel: [1.0 / bw as f32, 0.0, 0.0, 0.0] }),
        );
        self.queue.write_buffer(
            &self.blur_v_ubo,
            0,
            bytemuck::bytes_of(&BlurParams { dir_texel: [0.0, 1.0 / bh as f32, 0.0, 0.0] }),
        );

        let make_post_bg = |buf: &wgpu::Buffer, view: &wgpu::TextureView| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post_bg"),
                layout: &self.post_frame_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.clamp_samp) },
                ],
            })
        };
        self.bright_bg = make_post_bg(&self.frame_ubo, &self.hdr_view);
        self.blur_h_bg = make_post_bg(&self.blur_h_ubo, &self.bloom_a_view);
        self.blur_v_bg = make_post_bg(&self.blur_v_ubo, &self.bloom_b_view);
        self.blur_h2_bg = make_post_bg(&self.blur_h_ubo, &self.bloom_a_view);
        self.blur_v2_bg = make_post_bg(&self.blur_v_ubo, &self.bloom_b_view);

        self.composite_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("composite_bg"),
            layout: &self.composite_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.frame_ubo.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&self.hdr_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&self.bloom_a_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.clamp_samp) },
            ],
        });
    }

    pub fn update_envmap(&mut self, env: &EnvMapData) {
        let (env_tex, env_view) = textures::upload_envmap(&self.device, &self.queue, env);
        self._env_tex = env_tex;
        self.env_view = env_view;
        self.frame_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame_bg"),
            layout: &self.frame_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.frame_ubo.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&self.shadow_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.shadow_samp) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&self.env_view) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.env_samp) },
            ],
        });
    }

    pub fn update_lower_art(&mut self, table: &TableDef, art: Option<&ArtImage>) {
        let lower_ts = lower::composite_art(table, art);
        self.mat_lower = Some(textures::upload_material(
            &self.device,
            &self.queue,
            &self.mat_bgl,
            &self.mat_samp,
            &lower_ts,
        ));
    }

    pub fn load_table(&mut self, table: &TableDef, art: Option<&ArtImage>) {
        self.meshes.clear();
        let mut add = |id: StaticMeshId, m: MeshData| {
            self.meshes.insert(id, upload_mesh(&self.device, &m, "mesh"));
        };
        add(StaticMeshId::LowerPlayfield, mesh::lower_playfield_mesh());
        add(StaticMeshId::UpperPlayfield, mesh::mini_deck_plate_mesh(&table.footprint, table.upper_extra_pitch_deg));
        add(StaticMeshId::UpperFrame, mesh::mini_deck_led_rail_mesh(&table.footprint, table.upper_extra_pitch_deg));
        add(StaticMeshId::CabinetBody, mesh::cabinet_body_mesh());
        add(StaticMeshId::CabinetRails, mesh::cabinet_rails_mesh());
        add(StaticMeshId::CabinetGlass, mesh::cabinet_glass_mesh());
        add(StaticMeshId::LowerWalls, mesh::build_deck_walls_mesh(&table.lower.colliders, |_| 0.0));
        let ep = table.upper_extra_pitch_deg;
        add(StaticMeshId::UpperWalls, mesh::build_deck_walls_mesh(&table.upper.colliders, |ny| crate::tables::geom3::upper_z_for_table(ep, ny)));
        add(StaticMeshId::Slingshots, mesh::build_slingshots_mesh());
        add(StaticMeshId::PlasticTrim, mesh::build_plastic_trim_mesh(table));
        add(StaticMeshId::Screws, mesh::build_screws_mesh(table));
        add(StaticMeshId::Pillar, mesh::pillar_mesh(0.148));
        add(StaticMeshId::HexPillar, mesh::hex_post_mesh(0.148));
        add(StaticMeshId::LowerFlipperL, mesh::flipper_mesh(crate::physics::LOWER_FLIPPER_LEN, crate::physics::LOWER_FLIPPER_R_BASE, crate::physics::LOWER_FLIPPER_R_TIP, 0.036));
        add(StaticMeshId::LowerFlipperR, mesh::flipper_mesh(crate::physics::LOWER_FLIPPER_LEN, crate::physics::LOWER_FLIPPER_R_BASE, crate::physics::LOWER_FLIPPER_R_TIP, 0.036));
        add(StaticMeshId::LowerFlipperRubberL, mesh::flipper_rubber_mesh(crate::physics::LOWER_FLIPPER_LEN, crate::physics::LOWER_FLIPPER_R_BASE, crate::physics::LOWER_FLIPPER_R_TIP, 0.036));
        add(StaticMeshId::LowerFlipperRubberR, mesh::flipper_rubber_mesh(crate::physics::LOWER_FLIPPER_LEN, crate::physics::LOWER_FLIPPER_R_BASE, crate::physics::LOWER_FLIPPER_R_TIP, 0.036));
        if let Some(uf) = table.lower.flippers.iter().find(|f| f.len < 0.11) {
            add(StaticMeshId::LowerFlipperUpper, mesh::flipper_mesh(uf.len, uf.r_base, uf.r_tip, 0.034));
            add(StaticMeshId::LowerFlipperUpperRubber, mesh::flipper_rubber_mesh(uf.len, uf.r_base, uf.r_tip, 0.034));
        }
        if let Some(lf) = table.upper.flippers.first() {
            add(StaticMeshId::UpperFlipperL, mesh::flipper_mesh(lf.len, lf.r_base, lf.r_tip, 0.032));
            add(StaticMeshId::UpperFlipperRubberL, mesh::flipper_rubber_mesh(lf.len, lf.r_base, lf.r_tip, 0.032));
        }
        if let Some(rf) = table.upper.flippers.get(1) {
            add(StaticMeshId::UpperFlipperR, mesh::flipper_mesh(rf.len, rf.r_base, rf.r_tip, 0.032));
            add(StaticMeshId::UpperFlipperRubberR, mesh::flipper_rubber_mesh(rf.len, rf.r_base, rf.r_tip, 0.032));
        }
        add(StaticMeshId::BallSphere, mesh::uv_sphere(crate::render::interp::VISUAL_BALL_R, 18, 28));
        add(StaticMeshId::BallShadow, mesh::ball_shadow_quad(crate::render::interp::VISUAL_BALL_R * 1.48));
        add(StaticMeshId::Spring, mesh::helical_spring_mesh(0.013, 0.0028, 8.0, 72));
        add(StaticMeshId::PlungerRod, mesh::plunger_rod_mesh());
        add(StaticMeshId::KiuasStones, mesh::kiuas_stones_mesh());
        add(StaticMeshId::BumperSkirt, mesh::bumper_skirt_mesh(0.044));
        add(StaticMeshId::BumperCap, mesh::bumper_cap_mesh(0.042, 0.038));
        add(StaticMeshId::HoleRim, mesh::hole_rim_mesh(0.032));
        add(StaticMeshId::PlasmaTurbine, mesh::plasma_turbine_mesh());
        add(StaticMeshId::SpinnerBlade, mesh::spinner_blade_mesh());
        add(StaticMeshId::DropSlot, mesh::drop_slot_mesh());
        add(StaticMeshId::CoilCore, mesh::uv_sphere(0.024, 10, 14));
        add(StaticMeshId::ReactorCore, mesh::uv_sphere(0.036, 14, 20));
        let mut gimbal = MeshData::new();
        gimbal.append_torus(0.052, 0.0045, 28, 8);
        add(StaticMeshId::GimbalRing, gimbal);
        let mut shield = MeshData::new();
        shield.append_box(glam::Vec3::ZERO, glam::Vec3::new(0.050, 0.009, 0.024), [1.0, 1.0]);
        add(StaticMeshId::ArmorShield, shield);
        add(StaticMeshId::UnitBox, mesh::build_unit_box());
        add(StaticMeshId::Bell, mesh::brass_bell_mesh());
        add(StaticMeshId::BellTower, mesh::bell_tower_frame_mesh());
        add(StaticMeshId::Dynamite, mesh::dynamite_bundle_mesh());
        add(StaticMeshId::MineArch, mesh::mine_arch_mesh());
        add(StaticMeshId::VaultWheel, mesh::vault_wheel_mesh());
        add(StaticMeshId::GoldNugget, mesh::displaced_rock_mesh(0.031, 42, 0.25, true));
        add(StaticMeshId::NeonLeft, mesh::build_neon_tube(true));
        add(StaticMeshId::NeonRight, mesh::build_neon_tube(false));

        for (i, tp) in table.paths.iter().enumerate() {
            add(StaticMeshId::RampFloor(i), mesh::path_mesh(tp, false));
            add(StaticMeshId::RampRails(i), mesh::path_mesh(tp, true));
        }
        for (i, ins) in table.art.inserts.iter().enumerate() {
            add(StaticMeshId::Insert(i), mesh::insert_shape_mesh(ins.shape, ins.radius));
        }
        for (gi, &gid) in table.handles.gates.iter().enumerate() {
            if let Some(col) = table
                .lower
                .colliders
                .iter()
                .chain(table.upper.colliders.iter())
                .find(|c| c.id == gid)
            {
                if let crate::physics::Shape::Segment { a, b, .. } = col.shape {
                    let len = a.dist(b);
                    add(StaticMeshId::GateFrame(gi), mesh::wire_gate_frame_mesh(len));
                    add(StaticMeshId::GateLoop(gi), mesh::wire_gate_loop_mesh(len));
                }
            }
        }

        let texs = generate_table_textures_with_art(table, art);
        self.mat_lower = Some(textures::upload_material(&self.device, &self.queue, &self.mat_bgl, &self.mat_samp, &texs.lower));
        self.mat_upper = Some(textures::upload_material(&self.device, &self.queue, &self.mat_bgl, &self.mat_samp, &texs.upper));
        self.mat_props = Some(textures::upload_material(&self.device, &self.queue, &self.mat_bgl, &self.mat_samp, &texs.props));
        self.mat_cabinet = Some(textures::upload_material(&self.device, &self.queue, &self.mat_bgl, &self.mat_samp, &texs.cabinet));
    }
}
