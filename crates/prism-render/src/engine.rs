use crate::particles::ParticleSystem;
use crate::primitives::{PrimitiveInstance, emit_retro_meters, emit_spectrum};
use crate::text_overlay::TextOverlayRenderer;
use anyhow::{Result, anyhow};
use bytemuck::{Pod, Zeroable};
use image::RgbaImage;
use prism_audio::{AudioFrame, AudioTrack};
use prism_scene::{BackgroundFit, BackgroundMode, MirrorMode, SceneConfig, ShowcaseStyle};
use std::sync::Arc;
use wgpu::util::DeviceExt;

const MAX_PRIMITIVES: usize = 8192;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StageUniforms {
    resolution: [f32; 2],
    time: f32,
    beat: f32,

    bass: f32,
    mid: f32,
    treble: f32,
    bg_mode: u32,

    bg_blur: f32,
    bg_brightness: f32,
    bg_saturation: f32,
    bg_beat_zoom: f32,

    bg_drift: f32,
    stage_enabled: u32,
    stage_style: u32,
    stage_scale: f32,

    stage_pos: [f32; 2],
    yaw_rad: f32,
    pitch_rad: f32,

    roll_rad: f32,
    slab_thickness: f32,
    corner_radius: f32,
    glass_ior: f32,

    glass_frosted: f32,
    rim_glow: f32,
    specular_sweep: f32,
    float_amp: f32,

    float_sway_rad: f32,
    beat_bounce: f32,
    floor_reflection: f32,
    floor_offset: f32,

    disc_extrude: f32,
    disc_rpm: f32,
    has_custom_bg: u32,
    bg_fit: u32,

    bg_c0: [f32; 4],
    bg_c1: [f32; 4],
    bg_c2: [f32; 4],
    bg_c3: [f32; 4],
    glass_tint: [f32; 4],
    /// x = active background texture aspect (w/h), y = ambient_feather, z = ambient_glow, w = 0.0
    ambient_params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PrimUniforms {
    resolution: [f32; 2],
    time: f32,
    beat: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostUniforms {
    resolution: [f32; 2],
    time: f32,
    beat: f32,

    bloom_strength: f32,
    bloom_threshold: f32,
    rgb_split: f32,
    motion_blur: f32,

    mirror_mode: u32,
    film_grain: f32,
    vignette: f32,
    exposure: f32,

    blur_dir: [f32; 2],
    _pad: [f32; 2],
}

struct RenderTargets {
    width: u32,
    height: u32,
    _hdr_tex: wgpu::Texture,
    hdr_view: wgpu::TextureView,
    _bloom_a_tex: wgpu::Texture,
    bloom_a_view: wgpu::TextureView,
    _bloom_b_tex: wgpu::Texture,
    bloom_b_view: wgpu::TextureView,
    output_tex: wgpu::Texture,
    output_view: wgpu::TextureView,
    overlay_tex: wgpu::Texture,
    overlay_view: wgpu::TextureView,
}

impl RenderTargets {
    fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let width = width.max(64);
        let height = height.max(64);
        let bw = (width / 2).max(32);
        let bh = (height / 2).max(32);

        let make_tex = |label, w, h, format, extra: wgpu::TextureUsages| {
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
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | extra,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            (tex, view)
        };

        let (hdr_tex, hdr_view) = make_tex(
            "hdr_scene",
            width,
            height,
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureUsages::empty(),
        );
        let (bloom_a_tex, bloom_a_view) = make_tex(
            "bloom_a",
            bw,
            bh,
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureUsages::empty(),
        );
        let (bloom_b_tex, bloom_b_view) = make_tex(
            "bloom_b",
            bw,
            bh,
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureUsages::empty(),
        );
        let (output_tex, output_view) = make_tex(
            "final_output",
            width,
            height,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::COPY_SRC,
        );

        let overlay_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("text_overlay"),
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
            view_formats: &[],
        });
        let overlay_view = overlay_tex.create_view(&wgpu::TextureViewDescriptor::default());

        Self {
            width,
            height,
            _hdr_tex: hdr_tex,
            hdr_view,
            _bloom_a_tex: bloom_a_tex,
            bloom_a_view,
            _bloom_b_tex: bloom_b_tex,
            bloom_b_view,
            output_tex,
            output_view,
            overlay_tex,
            overlay_view,
        }
    }
}

/// Unified GPU Audio Visualizer & 3D Showcase Renderer (shared between live GUI & offline export).
pub struct PrismRenderer {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    sampler: wgpu::Sampler,

    targets: RenderTargets,
    cover_tex: wgpu::Texture,
    cover_view: wgpu::TextureView,
    cover_aspect: f32,
    bg_tex: wgpu::Texture,
    bg_view: wgpu::TextureView,
    bg_aspect: f32,
    has_custom_bg: bool,

    stage_bgl: wgpu::BindGroupLayout,
    stage_pipeline: wgpu::RenderPipeline,
    stage_uniform_buf: wgpu::Buffer,
    stage_bg: wgpu::BindGroup,

    prim_pipeline: wgpu::RenderPipeline,
    prim_uniform_buf: wgpu::Buffer,
    prim_instance_buf: wgpu::Buffer,
    prim_bg: wgpu::BindGroup,

    overlay_bgl: wgpu::BindGroupLayout,
    overlay_pipeline: wgpu::RenderPipeline,
    overlay_bg: wgpu::BindGroup,

    post_bgl: wgpu::BindGroupLayout,
    bloom_extract_pipeline: wgpu::RenderPipeline,
    bloom_blur_pipeline: wgpu::RenderPipeline,
    post_final_pipeline: wgpu::RenderPipeline,
    post_uniform_extract: wgpu::Buffer,
    post_uniform_blur_h: wgpu::Buffer,
    post_uniform_blur_v: wgpu::Buffer,
    post_uniform_final: wgpu::Buffer,
    post_bg_extract: wgpu::BindGroup,
    post_bg_blur_h: wgpu::BindGroup,
    post_bg_blur_v: wgpu::BindGroup,
    post_bg_final: wgpu::BindGroup,

    particles: ParticleSystem,
    text_overlay: TextOverlayRenderer,
    prim_scratch: Vec<PrimitiveInstance>,
}

impl PrismRenderer {
    /// Create a standalone headless GPU renderer (for CLI snapshots and offline FFmpeg video export).
    pub fn new_headless(width: u32, height: u32) -> Result<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|e| anyhow!("Failed to acquire GPU adapter: {e}"))?;

        tracing::info!("PrismRenderer GPU adapter: {:?}", adapter.get_info());
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("prism_headless_device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
        }))
        .map_err(|e| anyhow!("Failed to create GPU device: {e}"))?;

        Ok(Self::new_with_device(Arc::new(device), Arc::new(queue), width, height))
    }

    /// Create renderer sharing an existing `wgpu::Device` & `Queue` (e.g., from `eframe` for zero-copy preview).
    pub fn new_with_device(
        device: Arc<wgpu::Device>,
        queue: Arc<wgpu::Queue>,
        width: u32,
        height: u32,
    ) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("prism_linear_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        let targets = RenderTargets::new(&device, width, height);
        let dummy = RgbaImage::from_pixel(4, 4, image::Rgba([24, 28, 44, 255]));
        let (cover_tex, cover_view) = upload_rgba_texture(&device, &queue, "cover_tex", &dummy);
        let (bg_tex, bg_view) = upload_rgba_texture(&device, &queue, "bg_tex", &dummy);

        // --- Pass 1: Background + 3D Showcase Stage ---
        let stage_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bg_stage3d_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/bg_stage3d.wgsl").into()),
        });
        let stage_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("stage_bgl"),
            entries: &[
                uniform_entry(0),
                sampler_entry(1),
                texture_entry(2),
                texture_entry(3),
            ],
        });
        let stage_pl_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("stage_pl_layout"),
            bind_group_layouts: &[Some(&stage_bgl)],
            immediate_size: 0,
        });
        let stage_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("stage_pipeline"),
            layout: Some(&stage_pl_layout),
            vertex: wgpu::VertexState {
                module: &stage_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &stage_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let stage_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("stage_uniform_buf"),
            contents: bytemuck::bytes_of(&StageUniforms::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let stage_bg = create_stage_bg(&device, &stage_bgl, &stage_uniform_buf, &sampler, &cover_view, &bg_view);

        // --- Pass 2: 2D SDF Instanced Primitives ---
        let prim_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("primitives2d_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/primitives2d.wgsl").into()),
        });
        let prim_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("prim_bgl"),
            entries: &[
                uniform_entry(0),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let prim_pl_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("prim_pl_layout"),
            bind_group_layouts: &[Some(&prim_bgl)],
            immediate_size: 0,
        });
        let prim_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("prim_pipeline"),
            layout: Some(&prim_pl_layout),
            vertex: wgpu::VertexState {
                module: &prim_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &prim_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let prim_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("prim_uniform_buf"),
            contents: bytemuck::bytes_of(&PrimUniforms::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let prim_instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("prim_instance_buf"),
            size: (MAX_PRIMITIVES * std::mem::size_of::<PrimitiveInstance>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let prim_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("prim_bg"),
            layout: &prim_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: prim_uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: prim_instance_buf.as_entire_binding(),
                },
            ],
        });

        // --- Pass 3: Text & Glass Info Overlay ---
        let overlay_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("overlay_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/overlay.wgsl").into()),
        });
        let overlay_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay_bgl"),
            entries: &[sampler_entry(0), texture_entry(1)],
        });
        let overlay_pl_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overlay_pl_layout"),
            bind_group_layouts: &[Some(&overlay_bgl)],
            immediate_size: 0,
        });
        let overlay_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay_pipeline"),
            layout: Some(&overlay_pl_layout),
            vertex: wgpu::VertexState {
                module: &overlay_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &overlay_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let overlay_bg = create_overlay_bg(&device, &overlay_bgl, &sampler, &targets.overlay_view);

        // --- Pass 4: Bloom + PostFX ---
        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("postfx_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/postfx.wgsl").into()),
        });
        let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post_bgl"),
            entries: &[
                uniform_entry(0),
                sampler_entry(1),
                texture_entry(2),
                texture_entry(3),
            ],
        });
        let post_pl_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post_pl_layout"),
            bind_group_layouts: &[Some(&post_bgl)],
            immediate_size: 0,
        });
        let make_post_pipe = |label, entry, format| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&post_pl_layout),
                vertex: wgpu::VertexState {
                    module: &post_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &post_shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let bloom_extract_pipeline =
            make_post_pipe("bloom_extract", "fs_bloom_extract", wgpu::TextureFormat::Rgba16Float);
        let bloom_blur_pipeline =
            make_post_pipe("bloom_blur", "fs_bloom_blur", wgpu::TextureFormat::Rgba16Float);
        let post_final_pipeline =
            make_post_pipe("post_final", "fs_final", wgpu::TextureFormat::Rgba8Unorm);

        let make_post_ubuf = |label| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::bytes_of(&PostUniforms::zeroed()),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
        };
        let post_uniform_extract = make_post_ubuf("post_u_extract");
        let post_uniform_blur_h = make_post_ubuf("post_u_blur_h");
        let post_uniform_blur_v = make_post_ubuf("post_u_blur_v");
        let post_uniform_final = make_post_ubuf("post_u_final");

        let (post_bg_extract, post_bg_blur_h, post_bg_blur_v, post_bg_final) = create_post_bgs(
            &device,
            &post_bgl,
            &sampler,
            &targets,
            &post_uniform_extract,
            &post_uniform_blur_h,
            &post_uniform_blur_v,
            &post_uniform_final,
        );

        Self {
            device,
            queue,
            sampler,
            targets,
            cover_tex,
            cover_view,
            cover_aspect: 1.0,
            bg_tex,
            bg_view,
            bg_aspect: 16.0 / 9.0,
            has_custom_bg: false,
            stage_bgl,
            stage_pipeline,
            stage_uniform_buf,
            stage_bg,
            prim_pipeline,
            prim_uniform_buf,
            prim_instance_buf,
            prim_bg,
            overlay_bgl,
            overlay_pipeline,
            overlay_bg,
            post_bgl,
            bloom_extract_pipeline,
            bloom_blur_pipeline,
            post_final_pipeline,
            post_uniform_extract,
            post_uniform_blur_h,
            post_uniform_blur_v,
            post_uniform_final,
            post_bg_extract,
            post_bg_blur_h,
            post_bg_blur_v,
            post_bg_final,
            particles: ParticleSystem::new(),
            text_overlay: TextOverlayRenderer::new(width, height),
            prim_scratch: Vec::with_capacity(1024),
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.targets.width, self.targets.height)
    }

    pub fn output_view(&self) -> &wgpu::TextureView {
        &self.targets.output_view
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let width = width.max(64);
        let height = height.max(64);
        if self.targets.width == width && self.targets.height == height {
            return;
        }
        self.targets = RenderTargets::new(&self.device, width, height);
        self.overlay_bg =
            create_overlay_bg(&self.device, &self.overlay_bgl, &self.sampler, &self.targets.overlay_view);
        let (b0, b1, b2, b3) = create_post_bgs(
            &self.device,
            &self.post_bgl,
            &self.sampler,
            &self.targets,
            &self.post_uniform_extract,
            &self.post_uniform_blur_h,
            &self.post_uniform_blur_v,
            &self.post_uniform_final,
        );
        self.post_bg_extract = b0;
        self.post_bg_blur_h = b1;
        self.post_bg_blur_v = b2;
        self.post_bg_final = b3;
    }

    pub fn reset_simulation(&mut self) {
        self.particles.reset();
    }

    pub fn set_cover_image(&mut self, img: &RgbaImage) {
        let (tex, view) = upload_rgba_texture(&self.device, &self.queue, "cover_tex", img);
        self.cover_tex = tex;
        self.cover_view = view;
        self.cover_aspect = img.width().max(1) as f32 / img.height().max(1) as f32;
        self.stage_bg = create_stage_bg(
            &self.device,
            &self.stage_bgl,
            &self.stage_uniform_buf,
            &self.sampler,
            &self.cover_view,
            &self.bg_view,
        );
    }

    pub fn set_background_image(&mut self, img: &RgbaImage) {
        let (tex, view) = upload_rgba_texture(&self.device, &self.queue, "bg_tex", img);
        self.bg_tex = tex;
        self.bg_view = view;
        self.bg_aspect = img.width().max(1) as f32 / img.height().max(1) as f32;
        self.has_custom_bg = true;
        self.stage_bg = create_stage_bg(
            &self.device,
            &self.stage_bgl,
            &self.stage_uniform_buf,
            &self.sampler,
            &self.cover_view,
            &self.bg_view,
        );
    }

    pub fn clear_background_image(&mut self) {
        self.has_custom_bg = false;
        self.bg_aspect = 16.0 / 9.0;
    }

    /// Render a single frame into `self.output_view()` (both GUI viewport and export readback).
    pub fn render_frame(
        &mut self,
        scene: &SceneConfig,
        track: &AudioTrack,
        audio: &AudioFrame,
        dt: f32,
    ) {
        let w = self.targets.width as f32;
        let h = self.targets.height as f32;

        // 1. Update Stage3D + Background Uniforms
        let stage_u = StageUniforms {
            resolution: [w, h],
            time: audio.time_sec,
            beat: audio.beat,
            bass: audio.bass,
            mid: audio.mid,
            treble: audio.treble,
            bg_mode: match scene.background.mode {
                BackgroundMode::CustomImage => 0,
                BackgroundMode::CoverBlur => 1,
                BackgroundMode::FluidMesh => 2,
            },
            bg_blur: scene.background.blur,
            bg_brightness: scene.background.brightness,
            bg_saturation: scene.background.saturation,
            bg_beat_zoom: scene.background.beat_zoom,
            bg_drift: scene.background.drift_speed,
            stage_enabled: u32::from(scene.stage3d.enabled),
            stage_style: match scene.stage3d.style {
                ShowcaseStyle::GlassSlab => 0,
                ShowcaseStyle::CdJewel => 1,
                ShowcaseStyle::VinylSleeve => 2,
                ShowcaseStyle::RetroCassette => 3,
            },
            stage_scale: scene.stage3d.scale,
            stage_pos: scene.stage3d.position,
            yaw_rad: scene.stage3d.yaw_deg.to_radians(),
            pitch_rad: scene.stage3d.pitch_deg.to_radians(),
            roll_rad: scene.stage3d.roll_deg.to_radians(),
            slab_thickness: scene.stage3d.slab_thickness,
            corner_radius: scene.stage3d.corner_radius,
            glass_ior: scene.stage3d.glass_ior,
            glass_frosted: scene.stage3d.glass_frosted,
            rim_glow: scene.stage3d.rim_glow,
            specular_sweep: scene.stage3d.specular_sweep,
            float_amp: scene.stage3d.float_amp,
            float_sway_rad: scene.stage3d.float_sway_deg.to_radians(),
            beat_bounce: scene.stage3d.beat_bounce,
            floor_reflection: scene.stage3d.floor_reflection,
            floor_offset: scene.stage3d.floor_offset,
            disc_extrude: scene.stage3d.disc_extrude,
            disc_rpm: scene.stage3d.disc_rpm,
            has_custom_bg: u32::from(self.has_custom_bg),
            bg_fit: match scene.background.fit_mode {
                BackgroundFit::FillCrop => 0,
                BackgroundFit::AmbientGlow => 1,
                BackgroundFit::SoftMirror => 2,
            },
            bg_c0: [scene.background.colors[0][0], scene.background.colors[0][1], scene.background.colors[0][2], 1.0],
            bg_c1: [scene.background.colors[1][0], scene.background.colors[1][1], scene.background.colors[1][2], 1.0],
            bg_c2: [scene.background.colors[2][0], scene.background.colors[2][1], scene.background.colors[2][2], 1.0],
            bg_c3: [scene.background.colors[3][0], scene.background.colors[3][1], scene.background.colors[3][2], 1.0],
            glass_tint: [scene.stage3d.glass_tint[0], scene.stage3d.glass_tint[1], scene.stage3d.glass_tint[2], 1.0],
            ambient_params: [
                if scene.background.mode == BackgroundMode::CustomImage && self.has_custom_bg {
                    self.bg_aspect
                } else {
                    self.cover_aspect
                },
                scene.background.ambient_feather.clamp(0.008, 0.35),
                scene.background.ambient_glow.clamp(0.0, 1.5),
                0.0,
            ],
        };
        self.queue.write_buffer(&self.stage_uniform_buf, 0, bytemuck::bytes_of(&stage_u));

        // 2. Build 2D SDF Primitives (Particles + Spectrum + Retro Meters)
        self.prim_scratch.clear();
        self.particles
            .update_and_emit(&scene.particles, audio, dt, w, h, &mut self.prim_scratch);
        emit_spectrum(&scene.spectrum, audio, w, h, &mut self.prim_scratch);
        emit_retro_meters(&scene.meters, audio, w, h, &mut self.prim_scratch);
        if self.prim_scratch.len() > MAX_PRIMITIVES {
            self.prim_scratch.truncate(MAX_PRIMITIVES);
        }
        let prim_count = self.prim_scratch.len() as u32;
        if prim_count > 0 {
            self.queue.write_buffer(
                &self.prim_instance_buf,
                0,
                bytemuck::cast_slice(&self.prim_scratch),
            );
        }
        let prim_u = PrimUniforms {
            resolution: [w, h],
            time: audio.time_sec,
            beat: audio.beat,
        };
        self.queue.write_buffer(&self.prim_uniform_buf, 0, bytemuck::bytes_of(&prim_u));

        // 3. Update Text & Glass Info Overlay texture if needed
        let meters_visible = scene.meters.show_vu || scene.meters.show_lissajous;
        if let Some(overlay_img) = self.text_overlay.update(
            self.targets.width,
            self.targets.height,
            &scene.info_panel,
            track,
            audio,
            meters_visible,
        ) {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.targets.overlay_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                overlay_img.as_raw(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * self.targets.width),
                    rows_per_image: Some(self.targets.height),
                },
                wgpu::Extent3d {
                    width: self.targets.width,
                    height: self.targets.height,
                    depth_or_array_layers: 1,
                },
            );
        }

        // 4. Update PostFX Uniforms (separate buffers for extract / blur H / blur V / final)
        let base_post = PostUniforms {
            resolution: [w, h],
            time: audio.time_sec,
            beat: audio.beat,
            bloom_strength: scene.postfx.bloom_strength,
            bloom_threshold: scene.postfx.bloom_threshold,
            rgb_split: scene.postfx.rgb_split_amount + audio.beat * scene.postfx.rgb_split_beat_react,
            motion_blur: scene.postfx.motion_blur_amount,
            mirror_mode: match scene.postfx.mirror_mode {
                MirrorMode::None => 0,
                MirrorMode::Horizontal => 1,
                MirrorMode::Vertical => 2,
                MirrorMode::Quad => 3,
            },
            film_grain: scene.postfx.film_grain,
            vignette: scene.postfx.vignette,
            exposure: scene.postfx.exposure,
            blur_dir: [1.0, 0.0],
            _pad: [0.0, 0.0],
        };
        self.queue.write_buffer(&self.post_uniform_extract, 0, bytemuck::bytes_of(&base_post));
        self.queue.write_buffer(&self.post_uniform_blur_h, 0, bytemuck::bytes_of(&base_post));
        let mut blur_v_u = base_post;
        blur_v_u.blur_dir = [0.0, 1.0];
        self.queue.write_buffer(&self.post_uniform_blur_v, 0, bytemuck::bytes_of(&blur_v_u));
        self.queue.write_buffer(&self.post_uniform_final, 0, bytemuck::bytes_of(&base_post));

        // 5. Encode all GPU render passes in one command buffer
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("prism_frame_encoder"),
        });

        // Pass 1 + 2 + 3 into HDR Scene Texture
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hdr_main_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.hdr_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // Pass 1: Background + 3D Glass Slab / CD / Vinyl / Cassette Stage
            pass.set_pipeline(&self.stage_pipeline);
            pass.set_bind_group(0, &self.stage_bg, &[]);
            pass.draw(0..3, 0..1);

            // Pass 2: 2D SDF Primitives (Particles, Spectrum, VU, Lissajous)
            if prim_count > 0 {
                pass.set_pipeline(&self.prim_pipeline);
                pass.set_bind_group(0, &self.prim_bg, &[]);
                pass.draw(0..6, 0..prim_count);
            }

            // Pass 3: CJK Text & Glass Info Overlay
            pass.set_pipeline(&self.overlay_pipeline);
            pass.set_bind_group(0, &self.overlay_bg, &[]);
            pass.draw(0..3, 0..1);
        }

        // Pass 4a: Bloom Extract -> bloom_a
        run_fullscreen_pass(
            &mut encoder,
            "bloom_extract_pass",
            &self.targets.bloom_a_view,
            &self.bloom_extract_pipeline,
            &self.post_bg_extract,
        );
        // Pass 4b: Bloom Horizontal Blur (bloom_a -> bloom_b)
        run_fullscreen_pass(
            &mut encoder,
            "bloom_blur_h_pass",
            &self.targets.bloom_b_view,
            &self.bloom_blur_pipeline,
            &self.post_bg_blur_h,
        );
        // Pass 4c: Bloom Vertical Blur (bloom_b -> bloom_a)
        run_fullscreen_pass(
            &mut encoder,
            "bloom_blur_v_pass",
            &self.targets.bloom_a_view,
            &self.bloom_blur_pipeline,
            &self.post_bg_blur_v,
        );
        // Pass 4d: Final PostFX Composite -> output_tex (Rgba8Unorm)
        run_fullscreen_pass(
            &mut encoder,
            "post_final_pass",
            &self.targets.output_view,
            &self.post_final_pipeline,
            &self.post_bg_final,
        );

        self.queue.submit(Some(encoder.finish()));
    }

    /// Read back the rendered RGBA8 pixels from GPU (for PNG snapshot or FFmpeg video stream).
    pub fn readback_rgba(&self) -> Result<Vec<u8>> {
        let w = self.targets.width;
        let h = self.targets.height;
        let unpadded_bpr = w * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bpr = unpadded_bpr.div_ceil(align) * align;

        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("prism_readback_staging"),
            size: (padded_bpr * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("readback_encoder"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.targets.output_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv()
            .map_err(|e| anyhow!("GPU readback channel error: {e}"))?
            .map_err(|e| anyhow!("GPU map_async failed: {e:?}"))?;

        let data = slice
            .get_mapped_range()
            .map_err(|e| anyhow!("GPU get_mapped_range failed: {e:?}"))?;
        let mut pixels = Vec::with_capacity((unpadded_bpr * h) as usize);
        for row in 0..h as usize {
            let start = row * padded_bpr as usize;
            pixels.extend_from_slice(&data[start..start + unpadded_bpr as usize]);
        }
        drop(data);
        staging.unmap();
        Ok(pixels)
    }
}

fn run_fullscreen_pass(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    bg: &wgpu::BindGroup,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bg, &[]);
    pass.draw(0..3, 0..1);
}

fn upload_rgba_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    img: &RgbaImage,
) -> (wgpu::Texture, wgpu::TextureView) {
    let w = img.width().max(1);
    let h = img.height().max(1);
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
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        img.as_raw(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * w),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn create_stage_bg(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    ubuf: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    cover_view: &wgpu::TextureView,
    bg_view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("stage_bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: ubuf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(cover_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(bg_view),
            },
        ],
    })
}

fn create_overlay_bg(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    overlay_view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("overlay_bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(overlay_view),
            },
        ],
    })
}

#[allow(clippy::too_many_arguments)]
fn create_post_bgs(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    targets: &RenderTargets,
    u_extract: &wgpu::Buffer,
    u_blur_h: &wgpu::Buffer,
    u_blur_v: &wgpu::Buffer,
    u_final: &wgpu::Buffer,
) -> (wgpu::BindGroup, wgpu::BindGroup, wgpu::BindGroup, wgpu::BindGroup) {
    let make = |label, ubuf: &wgpu::Buffer, tex0: &wgpu::TextureView, tex1: &wgpu::TextureView| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ubuf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(tex0),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(tex1),
                },
            ],
        })
    };
    (
        make("post_bg_extract", u_extract, &targets.hdr_view, &targets.bloom_b_view),
        make("post_bg_blur_h", u_blur_h, &targets.bloom_a_view, &targets.hdr_view),
        make("post_bg_blur_v", u_blur_v, &targets.bloom_b_view, &targets.hdr_view),
        make("post_bg_final", u_final, &targets.hdr_view, &targets.bloom_a_view),
    )
}
