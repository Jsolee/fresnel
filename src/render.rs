use crate::media::{self, R, VideoDecoder};
use crate::scene::{self, Overlay, Scene, ease_fn};
use eframe::wgpu;
use glam::{EulerRot, Mat3, Mat4, Quat, Vec3};
use std::collections::{HashMap, HashSet};

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const OUT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
type V4 = [f32; 4];

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct DevU {
    inv_rot: [[f32; 4]; 4],
    pos: V4,
    half: V4,
    scr: V4,
    uvp: V4,
    color: V4,
    misc: V4,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    cam_pos: V4,
    cam_right: V4,
    cam_up: V4,
    cam_fwd: V4,
    res: V4,
    bg_a: V4,
    bg_b: V4,
    glow: V4,
    glow_p: V4,
    light: V4,
    plane: V4,
    ground: V4,
    dof: V4,
    post: V4,
    post2: V4,
    set0: V4,
    set_col: V4,
    prop_col: V4,
    anchor: V4,
    key_pos: V4,
    key_dir: V4,
    key_col: V4,
    rim_l: V4,
    rim_r: V4,
    wash: V4,
    wash_pos: V4,
    fill: V4,
    grade0: V4,
    grade1: V4,
    fx: V4,
    trans: V4,
    sweep: V4,
    bg_c: V4,
    bg_d: V4,
    bg_e: V4,
    devs: [DevU; 4],
}

/// A lighting setup: key spot, rims, backdrop wash and fill.
struct Look {
    key: &'static str,
    key_i: f32,
    dir: [f32; 3],
    dist: f32,
    cone: [f32; 2],
    soft: f32,
    rims: [(&'static str, f32); 2],
    wash: (&'static str, f32),
    fill: (&'static str, f32),
    haze: f32,
}

fn look(name: &str) -> Look {
    match name {
        "spotlight" => Look { key: "#ffffff", key_i: 2.6, dir: [-0.3, 1.0, 0.6], dist: 6.5, cone: [24.0, 9.0], soft: 9.0, rims: [("#ffffff", 0.5), ("#ffffff", 0.7)], wash: ("#ffffff", 0.0), fill: ("#2c2c34", 0.03), haze: 0.22 },
        "neon" => Look { key: "#f3eaff", key_i: 0.8, dir: [0.25, 0.9, 0.8], dist: 7.0, cone: [36.0, 20.0], soft: 6.0, rims: [("#ff3d8b", 3.6), ("#3d6bff", 3.2)], wash: ("#8b3dff", 1.4), fill: ("#1a1024", 0.1), haze: 0.12 },
        "sunset" => Look { key: "#ffab66", key_i: 1.6, dir: [-0.85, 0.42, 0.35], dist: 9.0, cone: [50.0, 30.0], soft: 4.0, rims: [("#ffd2a8", 0.6), ("#8fb0ff", 0.9)], wash: ("#ff8a50", 0.6), fill: ("#3a4a78", 0.22), haze: 0.12 },
        "keynote" => Look { key: "#ffffff", key_i: 1.1, dir: [0.6, 0.75, 0.7], dist: 7.0, cone: [40.0, 26.0], soft: 7.0, rims: [("#ffffff", 1.7), ("#ffffff", 2.0)], wash: ("#ffffff", 0.0), fill: ("#1c1c20", 0.05), haze: 0.0 },
        "daylight" => Look { key: "#ffffff", key_i: 1.0, dir: [-0.35, 1.0, 0.55], dist: 9.0, cone: [72.0, 45.0], soft: 3.0, rims: [("#ffffff", 0.5), ("#ffffff", 0.7)], wash: ("#ffffff", 0.12), fill: ("#e6eaf0", 0.34), haze: 0.0 },
        _ => Look { key: "#fff6ee", key_i: 1.0, dir: [-0.5, 0.8, 0.6], dist: 7.0, cone: [42.0, 28.0], soft: 6.0, rims: [("#ffffff", 0.6), ("#ffffff", 1.0)], wash: ("#ffffff", 0.0), fill: ("#c8ccd6", 0.18), haze: 0.0 },
    }
}

/// Lift, gain, saturation, contrast.
fn grade(name: &str) -> ([f32; 3], [f32; 3], f32, f32) {
    match name {
        "warm" => ([0.003, 0.0015, 0.0], [1.05, 1.0, 0.9], 1.05, 1.04),
        "cool" => ([0.0, 0.0015, 0.004], [0.93, 1.0, 1.07], 1.0, 1.04),
        "teal-orange" => ([0.0, 0.004, 0.008], [1.07, 0.99, 0.9], 1.12, 1.08),
        "mono" => ([0.0; 3], [1.0; 3], 0.0, 1.12),
        "punch" => ([0.0; 3], [1.0; 3], 1.18, 1.15),
        "matte" => ([0.012, 0.012, 0.014], [0.96; 3], 0.92, 0.92),
        _ => ([0.0; 3], [1.0; 3], 1.0, 1.0),
    }
}

fn lin(hex: &str, k: f32) -> [f32; 3] {
    scene::linear(scene::color(hex)).map(|c| c * k)
}

fn halton(mut i: u32, b: u32) -> f32 {
    let (mut f, mut r) = (1.0, 0.0);
    while i > 0 {
        f /= b as f32;
        r += f * (i % b) as f32;
        i /= b;
    }
    r
}

fn bump(d: f32, w: f32) -> f32 {
    let x = (1.0 - d / w).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub struct Model {
    id: f32,
    half: [f32; 3],
    radius: f32,
    edge: f32,
    /// screen half w, half h, corner radius, center y
    pub scr: [f32; 4],
    bound: f32,
    /// half extents used to place the ground plane
    extent: [f32; 3],
}

pub fn model(name: &str) -> Model {
    match name {
        "android" | "pixel" => Model { id: 1.0, half: [0.36, 0.764, 0.043], radius: 0.1, edge: 0.026, scr: [0.336, 0.748, 0.085, 0.0], bound: 0.87, extent: [0.36, 0.764, 0.06] },
        "ipad" | "tablet" => Model { id: 2.0, half: [0.8875, 1.2485, 0.027], radius: 0.09, edge: 0.017, scr: [0.83, 1.205, 0.06, 0.0], bound: 1.56, extent: [0.8875, 1.2485, 0.04] },
        "macbook" | "laptop" => Model { id: 3.0, half: [1.563, 1.106, 0.05], radius: 0.09, edge: 0.022, scr: [1.49, 0.968, 0.04, 1.176], bound: 2.5, extent: [1.6, 1.05, 1.5] },
        _ => Model { id: 0.0, half: [0.36, 0.75, 0.042], radius: 0.115, edge: 0.03, scr: [0.336, 0.729, 0.093, 0.0], bound: 0.86, extent: [0.36, 0.75, 0.06] },
    }
}

struct Media {
    _tex: wgpu::Texture,
    view: wgpu::TextureView,
    w: u32,
    h: u32,
    video: Option<VideoDecoder>,
    frame: i64,
}

struct Sprite {
    /// one uniform buffer and bind group per draw: [0] the whole sprite, [1..] each word
    draws: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    words: media::Words,
    w: f32,
    h: f32,
    _tex: wgpu::Texture,
}

type Tex = (wgpu::Texture, wgpu::TextureView);

struct Targets {
    w: u32,
    h: u32,
    ss: u32,
    hdr: Tex,
    dof: Tex,
    accum: Tex,
    bright: Tex,
    blur: Tex,
    out: wgpu::Texture,
    out_view: wgpu::TextureView,
    out_srgb: wgpu::TextureView,
    readback: wgpu::Buffer,
}

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    bgl: wgpu::BindGroupLayout,
    sprite_bgl: wgpu::BindGroupLayout,
    pipes: Vec<wgpu::RenderPipeline>,
    sprite_pipe: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    samp: wgpu::Sampler,
    dummy: wgpu::TextureView,
    targets: Option<Targets>,
    media: HashMap<String, Media>,
    sprites: HashMap<String, Sprite>,
    failed: HashSet<String>,
    pub errors: Vec<String>,
}

const SPRITE_WGSL: &str = r#"
// rect: NDC quad; p: opacity, blur radius (uv); uv: texture rect on the quad; clip: uv rect that may show
struct S { rect: vec4<f32>, p: vec4<f32>, uv: vec4<f32>, clip: vec4<f32> };
@group(0) @binding(0) var<uniform> s: S;
@group(0) @binding(1) var sm: sampler;
@group(0) @binding(2) var st: texture_2d<f32>;
struct VO { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) vi: u32) -> VO {
  let c = vec2<f32>(f32(vi & 1u), f32((vi >> 1u) & 1u));
  var o: VO;
  o.pos = vec4<f32>(mix(s.rect.xy, s.rect.zw, c), 0.0, 1.0);
  o.uv = mix(s.uv.xy, s.uv.zw, c);
  return o;
}
fn tap(uv: vec2<f32>) -> vec4<f32> {
  let inside = all(uv >= s.clip.xy) && all(uv <= s.clip.zw);
  return select(vec4<f32>(0.0), textureSampleLevel(st, sm, uv, 0.0), inside);
}
@fragment fn fs(in: VO) -> @location(0) vec4<f32> {
  var c = tap(in.uv);
  if (s.p.y > 0.0) {
    for (var i = 0; i < 16; i++) {
      let a = f32(i) * 2.39996;
      c += tap(in.uv + vec2<f32>(cos(a), sin(a)) * sqrt((f32(i) + 0.5) / 16.0) * s.p.yz);
    }
    c /= 17.0;
  }
  return c * s.p.x;
}
"#;

const PASSES: [&str; 6] = ["fs_scene", "fs_dof", "fs_bright", "fs_blur_h", "fs_blur_v", "fs_comp"];
const ADD: wgpu::BlendComponent = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };

impl Renderer {
    pub fn headless() -> R<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .map_err(|e| format!("no GPU adapter: {e}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .map_err(|e| format!("no GPU device: {e}"))?;
        Ok(Self::new(device, queue))
    }

    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let uni = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let smp = wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[uni, smp, tex_entry(2), tex_entry(3), tex_entry(4), tex_entry(5), tex_entry(6)],
        });
        let sprite_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[uni, smp, tex_entry(2)] });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fresnel"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let smodule = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("sprite"), source: wgpu::ShaderSource::Wgsl(SPRITE_WGSL.into()) });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let slayout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&sprite_bgl)], immediate_size: 0 });
        let pipe = |module: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, vs: &str, fs: &str, format, blend, topology| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(layout),
                vertex: wgpu::VertexState { module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let tri = wgpu::PrimitiveTopology::TriangleList;
        let mut pipes: Vec<_> = PASSES.iter().map(|fs| pipe(&module, &layout, "vs_full", fs, if *fs == "fs_comp" { OUT } else { HDR }, None, tri)).collect();
        pipes.push(pipe(&module, &layout, "vs_full", "fs_accum", HDR, Some(wgpu::BlendState { color: ADD, alpha: ADD }), tri));
        let sprite_pipe = pipe(&smodule, &slayout, "vs", "fs", OUT, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), wgpu::PrimitiveTopology::TriangleStrip);
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let samp = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let dummy = Self::make_tex(&device, 1, 1, 1, wgpu::TextureFormat::Rgba8UnormSrgb).1;
        Self {
            device,
            queue,
            bgl,
            sprite_bgl,
            pipes,
            sprite_pipe,
            ubuf,
            samp,
            dummy,
            targets: None,
            media: HashMap::new(),
            sprites: HashMap::new(),
            failed: HashSet::new(),
            errors: vec![],
        }
    }

    fn make_tex(device: &wgpu::Device, w: u32, h: u32, mips: u32, format: wgpu::TextureFormat) -> Tex {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        (tex, view)
    }

    fn upload(&self, tex: &wgpu::Texture, img: &image::RgbaImage, all_mips: bool) {
        let levels = if all_mips { media::mips(img) } else { vec![img.clone()] };
        for (lvl, m) in levels.iter().enumerate() {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: tex, mip_level: lvl as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                m.as_raw(),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * m.width()), rows_per_image: None },
                wgpu::Extent3d { width: m.width(), height: m.height(), depth_or_array_layers: 1 },
            );
        }
    }

    /// Drop cached media and overlays (after the scene's files change).
    pub fn clear_cache(&mut self) {
        self.media.clear();
        self.sprites.clear();
        self.failed.clear();
        self.errors.clear();
    }

    fn media_key(path: &str) -> String {
        let mt = std::fs::metadata(scene::expand(path)).and_then(|m| m.modified()).ok();
        format!("{path}@{mt:?}")
    }

    /// Loads (once) and advances media; returns its cache key and pixel size.
    fn ensure_media(&mut self, path: &str, frame: i64, fps: f32) -> Option<(String, u32, u32)> {
        let key = Self::media_key(path);
        if self.failed.contains(&key) {
            return None;
        }
        if !self.media.contains_key(&key) {
            let max = self.device.limits().max_texture_dimension_2d.min(8192);
            let loaded = if media::is_video(path) {
                VideoDecoder::open(path, fps, 1440).map(|v| {
                    let (tex, view) = Self::make_tex(&self.device, v.w, v.h, media::mip_count(v.w, v.h), wgpu::TextureFormat::Rgba8UnormSrgb);
                    Media { _tex: tex, view, w: v.w, h: v.h, video: Some(v), frame: -1 }
                })
            } else {
                media::load_image(path, max).map(|img| {
                    let (tex, view) = Self::make_tex(&self.device, img.width(), img.height(), media::mip_count(img.width(), img.height()), wgpu::TextureFormat::Rgba8UnormSrgb);
                    self.upload(&tex, &img, true);
                    Media { _tex: tex, view, w: img.width(), h: img.height(), video: None, frame: 0 }
                })
            };
            match loaded {
                Ok(m) => {
                    self.media.insert(key.clone(), m);
                }
                Err(e) => {
                    self.errors.push(e);
                    self.failed.insert(key);
                    return None;
                }
            }
        }
        let m = self.media.get_mut(&key)?;
        let (w, h) = (m.w, m.h);
        let mut next = None;
        if m.frame != frame {
            if let Some(v) = m.video.as_mut() {
                m.frame = frame;
                next = Some(v.frame(frame.max(0) as u64).map(|b| image::RgbaImage::from_raw(w, h, b.to_vec())));
            }
        }
        match next {
            Some(Ok(Some(img))) => self.upload(&self.media[&key]._tex, &img, true),
            Some(Err(e)) => self.errors.push(e),
            _ => {}
        }
        Some((key, w, h))
    }

    fn ensure_targets(&mut self, w: u32, h: u32, ss: u32) {
        if self.targets.as_ref().is_some_and(|t| t.w == w && t.h == h && t.ss == ss) {
            return;
        }
        let d = &self.device;
        let out = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("out"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OUT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[wgpu::TextureFormat::Rgba8UnormSrgb],
        });
        let out_view = out.create_view(&Default::default());
        let out_srgb = out.create_view(&wgpu::TextureViewDescriptor { format: Some(wgpu::TextureFormat::Rgba8UnormSrgb), ..Default::default() });
        let (bw, bh) = ((w / 4).max(1), (h / 4).max(1));
        let bpr = (w * 4).div_ceil(256) * 256;
        self.targets = Some(Targets {
            w,
            h,
            ss,
            hdr: Self::make_tex(d, w * ss, h * ss, 1, HDR),
            dof: Self::make_tex(d, w * ss, h * ss, 1, HDR),
            accum: Self::make_tex(d, w * ss, h * ss, 1, HDR),
            bright: Self::make_tex(d, bw, bh, 1, HDR),
            blur: Self::make_tex(d, bw, bh, 1, HDR),
            out,
            out_view,
            out_srgb,
            readback: d.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (bpr * h) as u64,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        });
    }

    /// sRGB view of the last rendered frame (for display in egui).
    pub fn output_view(&self) -> Option<&wgpu::TextureView> {
        self.targets.as_ref().map(|t| &t.out_srgb)
    }

    fn bind(&self, views: [&wgpu::TextureView; 5]) -> wgpu::BindGroup {
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: self.ubuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.samp) },
        ];
        for (i, v) in views.iter().enumerate() {
            entries.push(wgpu::BindGroupEntry { binding: 2 + i as u32, resource: wgpu::BindingResource::TextureView(v) });
        }
        self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.bgl, entries: &entries })
    }

    /// Render scene time `t` (seconds) at w x h with ss x ss supersampling into the output texture.
    pub fn render(&mut self, scene: &Scene, t: f32, w: u32, h: u32, ss: u32) -> R<()> {
        self.render_ex(scene, t, w, h, ss, 1, 0.0)
    }

    /// Like `render`, averaging `samples` jittered subframes spread over `shutter` of a frame (motion blur).
    pub fn render_ex(&mut self, scene: &Scene, t: f32, w: u32, h: u32, ss: u32, samples: u32, shutter: f32) -> R<()> {
        let ss = ss.clamp(1, 2);
        self.ensure_targets(w, h, ss);
        if scene.shots.is_empty() {
            return Err("scene has no shots".into());
        }
        // whips and zooms get a longer shutter and more samples so the move smears like a real pan
        let (mut k, mut shutter) = (samples.clamp(1, 32), shutter);
        if k > 1 && (1..scene.shots.len()).any(|i| matches!(scene.shots[i].transition.as_str(), "whip" | "whip-left" | "zoom") && (t - scene.shot_start(i)).abs() < WHIP) {
            k = k.max(16);
            shutter = 1.0;
        }
        let fps = scene.fps.clamp(1, 120) as f32;
        let total = scene.duration();
        let mut first = true;
        for i in 0..k {
            let off = if k > 1 { (i as f32 + 0.5) / k as f32 - 0.5 } else { 0.0 };
            let tk = (t + off * shutter / fps).clamp(0.0, total);
            for (si, local, weight, cam_off) in takes(scene, tk) {
                let (mut g, slots, bg_key) = self.globals(scene, si, local, tk, t, w, h, ss, cam_off);
                g.fx = if k > 1 { [halton(i + 1, 2) - 0.5, halton(i + 1, 3) - 0.5, weight / k as f32, (80.0 / k as f32).max(16.0)] } else { [0.0, 0.0, weight, 80.0] };
                self.queue.write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&g));
                let tg = self.targets.as_ref().unwrap();
                let view_of = |k: Option<&String>| k.and_then(|k| self.media.get(k)).map(|m| &m.view).unwrap_or(&self.dummy);
                let sv = |i: usize| view_of(slots.get(i).and_then(|s| s.as_ref()));
                let d = &self.dummy;
                let groups = [
                    self.bind([sv(0), sv(1), sv(2), sv(3), view_of(bg_key.as_ref())]),
                    self.bind([&tg.hdr.1, d, d, d, d]),
                    self.bind([&tg.dof.1, d, d, d, d]),
                ];
                let mut enc = self.device.create_command_encoder(&Default::default());
                for (p, (out, clear)) in [(0, (&tg.hdr.1, true)), (1, (&tg.dof.1, true)), (6, (&tg.accum.1, first))] {
                    let mut rp = begin(&mut enc, out, clear);
                    rp.set_pipeline(&self.pipes[p]);
                    rp.set_bind_group(0, &groups[p.min(2)], &[]);
                    rp.draw(0..3, 0..1);
                }
                self.queue.submit([enc.finish()]);
                first = false;
            }
        }

        // overlays, at the frame's own time
        let (si, local) = scene.locate(t);
        let shot = &scene.shots[si];
        let dur = scene.shot_dur(si);
        let fade = if scene.fade > 0.0 { ease_fn("smooth", (t / scene.fade).min((total - t) / scene.fade).clamp(0.0, 1.0)) } else { 1.0 };
        let mut draws: Vec<(String, usize)> = vec![];
        for o in &shot.overlays {
            let end = o.end.unwrap_or(dur);
            if local < o.start || local > end || (o.text.is_none() && o.image.is_none()) {
                continue;
            }
            let key = format!("{}|{w}", serde_json::to_string(o).unwrap_or_default());
            if !self.sprites.contains_key(&key) {
                match media::overlay_image(o, w as f32) {
                    Ok((img, words)) => {
                        let s = self.make_sprite(&img, words);
                        self.sprites.insert(key.clone(), s);
                    }
                    Err(e) => {
                        self.errors.push(e);
                        continue;
                    }
                }
            }
            let s = &self.sprites[&key];
            for (slot, u) in overlay_draws(o, local, end, s, w as f32, h as f32, fade) {
                if u[4] > 0.002 {
                    self.queue.write_buffer(&s.draws[slot].0, 0, bytemuck::cast_slice(&u));
                    draws.push((key.clone(), slot));
                }
            }
        }

        let tg = self.targets.as_ref().unwrap();
        let d = &self.dummy;
        let groups = [
            self.bind([&tg.accum.1, d, d, d, d]),
            self.bind([&tg.bright.1, d, d, d, d]),
            self.bind([&tg.blur.1, d, d, d, d]),
            self.bind([&tg.accum.1, &tg.bright.1, d, d, d]),
        ];
        let mut enc = self.device.create_command_encoder(&Default::default());
        for (p, gi, out) in [(2, 0, &tg.bright.1), (3, 1, &tg.blur.1), (4, 2, &tg.bright.1), (5, 3, &tg.out_view)] {
            let mut rp = begin(&mut enc, out, true);
            rp.set_pipeline(&self.pipes[p]);
            rp.set_bind_group(0, &groups[gi], &[]);
            rp.draw(0..3, 0..1);
        }
        if !draws.is_empty() {
            let mut rp = begin(&mut enc, &tg.out_view, false);
            rp.set_pipeline(&self.sprite_pipe);
            for (k, slot) in &draws {
                rp.set_bind_group(0, &self.sprites[k].draws[*slot].1, &[]);
                rp.draw(0..4, 0..1);
            }
        }
        self.queue.submit([enc.finish()]);
        Ok(())
    }

    /// Uniforms for shot `si` at `local` seconds (scene time `tk`); `t_frame` picks the video frame of screen recordings.
    #[allow(clippy::too_many_arguments)]
    fn globals(&mut self, scene: &Scene, si: usize, local: f32, tk: f32, t_frame: f32, w: u32, h: u32, ss: u32, cam_off: [f32; 3]) -> (Globals, Vec<Option<String>>, Option<String>) {
        let shot = &scene.shots[si];
        let dur = scene.shot_dur(si);
        let (u, ease) = (local / dur, shot.ease.as_str());
        let fps = scene.fps.clamp(1, 120) as f32;
        let frame_local = (t_frame - scene.shot_start(si)).max(0.0);
        let bg = shot.background.as_ref().unwrap_or(&scene.background);
        let fx = shot.effects.as_ref().unwrap_or(&scene.effects);
        let cam = shot.camera.eval(u, ease, tk, cam_off);
        let (rw, rh) = ((w * ss) as f32, (h * ss) as f32);

        let mut g: Globals = bytemuck::Zeroable::zeroed();
        let mut slots: Vec<Option<String>> = vec![];
        let mut low = f32::INFINITY;
        let mut back = f32::INFINITY;
        let mut hero = (Vec3::ZERO, -0.75, 1.0);
        let n = shot.devices.len().min(4);
        for (i, dev) in shot.devices.iter().take(4).enumerate() {
            let st = dev.eval(u, ease, tk, i as f32);
            let m = model(&dev.model);
            let screen = dev.screen.as_deref().and_then(|p| self.ensure_media(p, (frame_local * fps) as i64, fps));
            let (mut fx_, mut fy, mut slot) = (1.0, 1.0, -1.0);
            if let Some((key, tw, th)) = screen {
                let (a, sa) = (tw as f32 / th as f32, m.scr[0] / m.scr[1]);
                fy = (a / sa).min(1.0);
                fx_ = (sa / a).min(1.0);
                slot = slots.len() as f32;
                slots.push(Some(key));
            }
            let lin = scene::linear(scene::color(&dev.color));
            g.devs[i] = DevU {
                inv_rot: Mat4::from_quat(st.rot.inverse()).to_cols_array_2d(),
                pos: [st.pos.x, st.pos.y, st.pos.z, st.scale],
                half: [m.half[0], m.half[1], m.half[2], m.radius],
                scr: m.scr,
                uvp: [fx_, fy, st.scroll * (1.0 - fy), dev.brightness],
                color: [lin[0], lin[1], lin[2], m.id],
                misc: [m.edge, st.lid.to_radians(), slot, m.bound],
            };
            // ground, set and props from the shot's first frame so they do not jitter
            let p0 = dev.position.at(0.0, ease);
            let r = dev.rotation.at(0.0, ease);
            let rot = Mat3::from_quat(Quat::from_euler(EulerRot::YXZ, r.y.to_radians(), r.x.to_radians(), r.z.to_radians()));
            let s0 = dev.scale.at(0.0, ease);
            let ext = |axis: Vec3| (0..3).map(|c| rot.col(c).dot(axis).abs() * m.extent[c]).sum::<f32>() * s0;
            low = low.min(p0.y - ext(Vec3::Y));
            back = back.min(p0.z - ext(Vec3::Z));
            if i == 0 {
                hero = (p0, p0.y - ext(Vec3::Y), m.extent[0].max(m.extent[1]) / 0.75 * s0);
            }
        }
        if n == 0 {
            low = -0.75;
        }
        let bg_img = bg.image.as_deref().and_then(|p| self.ensure_media(p, 0, fps));

        let tan_x = cam.tan_y * w as f32 / h as f32;
        g.cam_pos = [cam.pos.x, cam.pos.y, cam.pos.z, tk];
        g.cam_right = [cam.right.x, cam.right.y, cam.right.z, tan_x];
        g.cam_up = [cam.up.x, cam.up.y, cam.up.z, cam.tan_y];
        // lens shift: tilt the image plane so the subject moves in frame, perspective unchanged
        let [sx, sy] = shot.camera.shift;
        let f = cam.fwd - sx * tan_x * cam.right - sy * cam.tan_y * cam.up;
        g.cam_fwd = [f.x, f.y, f.z, n as f32];
        g.res = [rw, rh, w as f32, h as f32];
        let c0 = lin(bg.colors.first().map(String::as_str).unwrap_or("#111111"), 1.0);
        let c1 = lin(bg.colors.get(1).or(bg.colors.first()).map(String::as_str).unwrap_or("#000000"), 1.0);
        let opt = |i: usize| bg.colors.get(i).map(|c| lin(c, 1.0)).unwrap_or([0.0; 3]);
        let (c2, c3) = (opt(2), opt(3));
        let kind = match bg.kind.as_str() {
            "radial" => 1.0,
            "aurora" => 2.0,
            "rings" | "lens" => 3.0,
            "beams" => 4.0,
            _ => 0.0,
        };
        g.bg_a = [c0[0], c0[1], c0[2], bg.angle.to_radians()];
        g.bg_b = [c1[0], c1[1], c1[2], kind];
        g.bg_c = [c2[0], c2[1], c2[2], bg.motion];
        g.bg_d = [c3[0], c3[1], c3[2], bg.image_opacity];
        let fit = match (bg_img.is_some(), bg.image_fit.as_str()) {
            (false, _) => 0.0,
            (true, "contain") => 2.0,
            _ => 1.0,
        };
        g.bg_e = [bg.image_pos[0], bg.image_pos[1], bg.image_size, fit];
        let gl = bg.glow.as_deref().map(|c| lin(c, 1.0)).unwrap_or([0.0; 3]);
        g.glow = [gl[0], gl[1], gl[2], if bg.glow.is_some() { bg.glow_strength } else { 0.0 }];
        g.glow_p = [bg.glow_pos[0], bg.glow_pos[1], bg.glow_size, 0.0];

        let set_kind = match fx.set.as_str() {
            "cyc" => 1.0,
            "plinth" => 2.0,
            "arch" => 3.0,
            "blocks" => 4.0,
            "orbs" => 5.0,
            _ => 0.0,
        };
        let (hc, hbottom, hs) = hero;
        let on_plinth = matches!(fx.set.as_str(), "plinth" | "arch" | "blocks");
        let top = hbottom - fx.ground_gap;
        let floor = if on_plinth { top - 0.95 * hs } else { low - fx.ground_gap };
        let mid = shot.camera.eval(0.5, ease, 0.0, [0.0, 0.0, 1.0]);
        let reach = [0.0, 1.0].iter().map(|&uu| { let p = shot.camera.eval(uu, ease, 0.0, [0.0, 0.0, 1.0]).pos; glam::Vec2::new(p.x, p.z).length() }).fold(0.0f32, f32::max);
        let room = (reach + 3.0).max(8.0);
        g.set0 = [set_kind, room, floor, (room * 0.22).clamp(1.5, 4.0)];

        // lights
        let lk = look(&fx.lighting);
        // an explicit `light` direction wins over the preset's own
        let custom_dir = fx.lighting == "studio" || fx.light != crate::scene::Effects::default().light || !["spotlight", "neon", "sunset", "daylight", "keynote"].contains(&fx.lighting.as_str());
        let kdir = Vec3::from(if custom_dir { fx.light } else { lk.dir }).normalize_or(Vec3::Y);
        let (dist, cone) = if set_kind > 0.0 { (lk.dist * hs.max(1.0), lk.cone) } else { (40.0, [80.0, 60.0]) };
        let kp = hc + kdir * dist;
        let aim = (hc - kp).normalize_or(-Vec3::Y);
        let set_lin = lin(fx.set_color.as_deref().unwrap_or(bg.colors.first().map(String::as_str).unwrap_or("#1a1a1d")), 1.0);
        let prop_lin = match fx.prop_color.as_deref() {
            Some(c) => lin(c, 1.0),
            None => set_lin.map(|c| (c * 1.6 + 0.02).min(0.9)),
        };
        g.set_col = [set_lin[0], set_lin[1], set_lin[2], lk.soft];
        g.prop_col = [prop_lin[0], prop_lin[1], prop_lin[2], hs];
        g.anchor = [hc.x, hc.y, hc.z, top];
        g.light = [-aim.x, -aim.y, -aim.z, 1.0];
        let tint = fx.light_color.as_deref().map(|c| lin(c, 1.0)).unwrap_or([1.0; 3]);
        let kc = lin(lk.key, 1.0).map(|c| c).iter().zip(tint).map(|(a, b)| a * b).collect::<Vec<_>>();
        let kc = [kc[0], kc[1], kc[2]];
        g.key_pos = [kp.x, kp.y, kp.z, lk.key_i];
        g.key_dir = [aim.x, aim.y, aim.z, cone[0].to_radians().cos()];
        g.key_col = [kc[0], kc[1], kc[2], cone[1].to_radians().cos()];
        let tinted = |c: [f32; 3]| if fx.light_color.is_some() { [c.iter().sum::<f32>() / 3.0 * tint[0], c.iter().sum::<f32>() / 3.0 * tint[1], c.iter().sum::<f32>() / 3.0 * tint[2]] } else { c };
        let rl = tinted(lin(lk.rims[0].0, lk.rims[0].1));
        let rr = tinted(lin(lk.rims[1].0, lk.rims[1].1));
        g.rim_l = [rl[0], rl[1], rl[2], 0.0];
        g.rim_r = [rr[0], rr[1], rr[2], 0.0];
        let wash = match &bg.glow {
            Some(c) if set_kind > 0.0 => lin(c, bg.glow_strength * 3.0),
            _ => lin(lk.wash.0, lk.wash.1),
        };
        g.wash = [wash[0], wash[1], wash[2], dist * dist + 1.0];
        let behind = Vec3::new(hc.x - mid.pos.x, 0.0, hc.z - mid.pos.z).normalize_or(-Vec3::Z);
        let wp = hc + behind * (room * 0.55) + Vec3::Y * 0.4 * hs;
        g.wash_pos = [wp.x, wp.y, wp.z, room * 0.35];
        let fill = if set_kind > 0.0 { lin(lk.fill.0, lk.fill.1) } else { [0.0; 3] };
        g.fill = [fill[0], fill[1], fill[2], fx.haze.unwrap_or(if set_kind > 0.0 { lk.haze } else { 0.0 })];
        let (lift, gain, sat, con) = grade(&fx.grade);
        g.grade0 = [lift[0], lift[1], lift[2], sat];
        g.grade1 = [gain[0], gain[1], gain[2], con];

        let (plane, on) = match fx.ground.as_str() {
            "wall" => ([0.0, 0.0, 1.0, -(back - fx.ground_gap)], n > 0),
            "none" => ([0.0, 1.0, 0.0, 0.0], false),
            _ => ([0.0, 1.0, 0.0, -(low - fx.ground_gap)], n > 0),
        };
        g.plane = plane;
        g.ground = [fx.shadow, fx.reflection, if on && set_kind == 0.0 { 1.0 } else { 0.0 }, fx.env];
        let maxr = 0.014 * rh;
        g.dof = [fx.focus.unwrap_or(cam.distance), fx.dof, maxr, if fx.dof > 0.0 { 1.0 } else { 0.0 }];
        g.post = [fx.bloom, fx.bloom_threshold, fx.vignette, fx.grain];
        let total = scene.duration();
        let fade = if scene.fade > 0.0 { ease_fn("smooth", (t_frame / scene.fade).min((total - t_frame) / scene.fade).clamp(0.0, 1.0)) } else { 1.0 };
        g.post2 = [fx.exposure, fade, (t_frame * fps).round(), ss as f32];

        // transitions into each shot
        let mut tr = [0.0f32; 3];
        for i in 1..scene.shots.len() {
            let d = (tk - scene.shot_start(i)).abs();
            match scene.shots[i].transition.as_str() {
                "blur" => tr[0] = tr[0].max(bump(d, 0.32) * maxr),
                "flash" => tr[1] = tr[1].max(bump(d, 0.14) * 0.9),
                "dip" => tr[2] = tr[2].max(bump(d, 0.3)),
                "zoom" => tr[0] = tr[0].max(bump(d, 0.12) * maxr * 0.6),
                _ => {}
            }
        }
        g.trans = [tr[0], tr[1], tr[2], 1.0];
        // glint: a tall strip light crossing the glass and frame once per shot, from the camera's left to its right
        if fx.glint > 0.0 {
            let p = ease_fn("cine", ((u - 0.1) / 0.75).clamp(0.0, 1.0));
            let toward = (cam.pos - hc).normalize_or(Vec3::Z);
            let d = (Quat::from_rotation_y((-30.0 + 60.0 * p).to_radians()) * toward + Vec3::Y * 0.12).normalize();
            let on = (u * 8.0).min((1.0 - u) * 8.0).clamp(0.0, 1.0);
            g.sweep = [d.x, d.y, d.z, fx.glint * on];
        }
        (g, slots, bg_img.map(|b| b.0))
    }

    fn make_sprite(&self, img: &image::RgbaImage, words: media::Words) -> Sprite {
        let (tex, view) = Self::make_tex(&self.device, img.width(), img.height(), 1, wgpu::TextureFormat::Rgba8Unorm);
        self.upload(&tex, img, false);
        let draws = (0..=words.len())
            .map(|_| {
                let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size: 64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &self.sprite_bgl,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.samp) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&view) },
                    ],
                });
                (buf, bg)
            })
            .collect();
        Sprite { draws, words, w: img.width() as f32, h: img.height() as f32, _tex: tex }
    }

    /// Tight RGBA8 (sRGB) pixels of the last rendered frame.
    pub fn read_pixels(&self) -> R<Vec<u8>> {
        let t = self.targets.as_ref().ok_or("nothing rendered")?;
        let bpr = (t.w * 4).div_ceil(256) * 256;
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &t.out, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &t.readback, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: None } },
            wgpu::Extent3d { width: t.w, height: t.h, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);
        let slice = t.readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        let mut out = Vec::with_capacity((t.w * t.h * 4) as usize);
        {
            let data = slice.get_mapped_range().map_err(|e| e.to_string())?;
            for row in data.chunks(bpr as usize).take(t.h as usize) {
                out.extend_from_slice(&row[..(t.w * 4) as usize]);
            }
        }
        t.readback.unmap();
        Ok(out)
    }
}

fn begin<'a>(enc: &'a mut wgpu::CommandEncoder, view: &'a wgpu::TextureView, clear: bool) -> wgpu::RenderPass<'a> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: if clear { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load },
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

const WHIP: f32 = 0.2;
const DISSOLVE: f32 = 0.5;

/// What the lens sees at scene time `t`: (shot, local seconds, weight, camera offset [yaw°, pitch°, distance ×]).
/// One take normally; two blended across a dissolve. Whips and zooms carry the camera through the cut.
fn takes(scene: &Scene, t: f32) -> Vec<(usize, f32, f32, [f32; 3])> {
    let (si, local) = scene.locate(t);
    let n = scene.shots.len();
    let left = scene.shot_dur(si) - local;
    let mut off = [0.0f32, 0.0, 1.0];
    if si + 1 < n {
        let p = (1.0 - left / WHIP).clamp(0.0, 1.0).powi(3);
        match scene.shots[si + 1].transition.as_str() {
            "whip" => off[0] += 55.0 * p,
            "whip-left" => off[0] -= 55.0 * p,
            "zoom" => off[2] *= 1.0 - 0.55 * p,
            "dissolve" if left < DISSOLVE / 2.0 => {
                let a = ease_fn("smooth", (DISSOLVE / 2.0 - left) / DISSOLVE);
                return vec![(si, local, 1.0 - a, off), (si + 1, 0.0, a, [0.0, 0.0, 1.0])];
            }
            _ => {}
        }
    }
    if si > 0 {
        let p = (1.0 - local / WHIP).clamp(0.0, 1.0).powi(3);
        match scene.shots[si].transition.as_str() {
            "whip" => off[0] -= 55.0 * p,
            "whip-left" => off[0] += 55.0 * p,
            "zoom" => off[2] *= 1.0 + 0.8 * p,
            "dissolve" if local < DISSOLVE / 2.0 => {
                let a = ease_fn("smooth", (DISSOLVE / 2.0 + local) / DISSOLVE);
                return vec![(si - 1, scene.shot_dur(si - 1) + local, 1.0 - a, [0.0, 0.0, 1.0]), (si, local, a, off)];
            }
            _ => {}
        }
    }
    vec![(si, local, 1.0, off)]
}

/// Draws of an animated overlay: (draw slot, uniform [NDC rect, opacity, blur u, blur v, 0, uv rect, clip rect]).
fn overlay_draws(o: &Overlay, local: f32, end: f32, s: &Sprite, w: f32, h: f32, fade: f32) -> Vec<(usize, [f32; 16])> {
    let px = o.size * w / 1080.0;
    let a_out = if o.end.is_some() { ease_fn("smooth", ((end - local) / 0.45).clamp(0.0, 1.0)) } else { 1.0 };
    let (out_blur, out_dy) = ((1.0 - a_out) * 0.15 * px, -(1.0 - a_out) * 0.2 * px);
    let x0 = match o.align.as_str() {
        "left" => o.x * w,
        "right" => o.x * w - s.w,
        _ => o.x * w - s.w / 2.0,
    };
    let y0 = o.y * h - s.h / 2.0;
    let quad = |x: f32, y: f32, qw: f32, qh: f32, op: f32, blur: f32, uv: [f32; 4], clip: [f32; 4]| -> [f32; 16] {
        let b = blur + out_blur;
        [
            x / w * 2.0 - 1.0, 1.0 - y / h * 2.0, (x + qw) / w * 2.0 - 1.0, 1.0 - (y + qh) / h * 2.0,
            op * a_out * fade, b / s.w, b / s.h, 0.0,
            uv[0], uv[1], uv[2], uv[3], clip[0], clip[1], clip[2], clip[3],
        ]
    };
    const FULL: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
    let since = local - o.start;
    if matches!(o.anim.as_str(), "words" | "lines") && !s.words.is_empty() {
        let lines = o.anim == "lines";
        return s
            .words
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let order = if lines { b[4] } else { i as f32 };
                let a = ease_fn("glide", ((since - order * o.stagger) / 0.85).clamp(0.0, 1.0));
                let (bw, bh) = (b[2] - b[0], b[3] - b[1]);
                let uv = [b[0] / s.w, b[1] / s.h, b[2] / s.w, b[3] / s.h];
                let u = if lines {
                    // the line rises into place inside its own box
                    let sh = (1.0 - a) * bh / s.h;
                    quad(x0 + b[0], y0 + b[1] + out_dy, bw, bh, (a * 4.0).min(1.0), 0.0, [uv[0], uv[1] - sh, uv[2], uv[3] - sh], uv)
                } else {
                    quad(x0 + b[0], y0 + b[1] + (1.0 - a) * 0.32 * px + out_dy, bw, bh, a, (1.0 - a) * 0.14 * px, uv, FULL)
                };
                (i + 1, u)
            })
            .collect();
    }
    let a_in = ease_fn("out", (since / 0.6).clamp(0.0, 1.0));
    let g = ease_fn("glide", (since / 0.9).clamp(0.0, 1.0));
    let (mut dx, mut dy, mut scl, mut op, mut blur) = (0.0, 0.0, 1.0, a_in, 0.0);
    match o.anim.as_str() {
        "rise" => dy = (1.0 - a_in) * 50.0 * w / 1080.0,
        "blur" => (scl, op, blur) = (1.04 - 0.04 * g, g, (1.0 - g) * 0.35 * px),
        "scale" => (scl, op) = (1.12 - 0.12 * g, g),
        "pop" => scl = 0.8 + 0.2 * ease_fn("spring", (since / 0.6).clamp(0.0, 1.0)),
        "slide" => dx = -(1.0 - a_in) * 80.0 * w / 1080.0,
        "none" => op = 1.0,
        _ => {}
    }
    let (qw, qh) = (s.w * scl, s.h * scl);
    let (cx, cy) = (x0 + s.w / 2.0 + dx, y0 + s.h / 2.0 + dy + out_dy);
    vec![(0, quad(cx - qw / 2.0, cy - qh / 2.0, qw, qh, op, blur, FULL, FULL))]
}
