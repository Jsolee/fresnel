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
    devs: [DevU; 4],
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
    buf: wgpu::Buffer,
    bg: wgpu::BindGroup,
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
struct S { rect: vec4<f32>, p: vec4<f32> };
@group(0) @binding(0) var<uniform> s: S;
@group(0) @binding(1) var sm: sampler;
@group(0) @binding(2) var st: texture_2d<f32>;
struct VO { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) vi: u32) -> VO {
  let c = vec2<f32>(f32(vi & 1u), f32((vi >> 1u) & 1u));
  var o: VO;
  o.pos = vec4<f32>(mix(s.rect.xy, s.rect.zw, c), 0.0, 1.0);
  o.uv = c;
  return o;
}
@fragment fn fs(in: VO) -> @location(0) vec4<f32> { return textureSampleLevel(st, sm, in.uv, 0.0) * s.p.x; }
"#;

const PASSES: [&str; 6] = ["fs_scene", "fs_dof", "fs_bright", "fs_blur_h", "fs_blur_v", "fs_comp"];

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
            label: Some("plato"),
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
        let pipes = PASSES.iter().map(|fs| pipe(&module, &layout, "vs_full", fs, if *fs == "fs_comp" { OUT } else { HDR }, None, tri)).collect();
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
        let ss = ss.clamp(1, 2);
        self.ensure_targets(w, h, ss);
        let (si, local) = scene.locate(t);
        let shot = scene.shots.get(si).ok_or("scene has no shots")?;
        let dur = shot.duration.max(0.1);
        let (u, ease) = (local / dur, shot.ease.as_str());
        let fps = scene.fps.clamp(1, 120) as f32;
        let bg = shot.background.as_ref().unwrap_or(&scene.background);
        let fx = shot.effects.as_ref().unwrap_or(&scene.effects);
        let cam = shot.camera.eval(u, ease);
        let (rw, rh) = ((w * ss) as f32, (h * ss) as f32);

        let mut g: Globals = bytemuck::Zeroable::zeroed();
        let mut slots: Vec<Option<String>> = vec![];
        let mut low = f32::INFINITY;
        let mut back = f32::INFINITY;
        let n = shot.devices.len().min(4);
        for (i, dev) in shot.devices.iter().take(4).enumerate() {
            let st = dev.eval(u, ease, t, i as f32);
            let m = model(&dev.model);
            let screen = dev.screen.as_deref().and_then(|p| self.ensure_media(p, (local * fps) as i64, fps));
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
            // ground plane from the shot's first frame so it does not jitter
            let p0 = dev.position.at(0.0, ease);
            let r = dev.rotation.at(0.0, ease);
            let rot = Mat3::from_quat(Quat::from_euler(EulerRot::YXZ, r.y.to_radians(), r.x.to_radians(), r.z.to_radians()));
            let s0 = dev.scale.at(0.0, ease);
            let ext = |axis: Vec3| (0..3).map(|c| rot.col(c).dot(axis).abs() * m.extent[c]).sum::<f32>() * s0;
            low = low.min(p0.y - ext(Vec3::Y));
            back = back.min(p0.z - ext(Vec3::Z));
        }
        let bg_img = bg.image.as_deref().and_then(|p| self.ensure_media(p, 0, fps));

        let tan_x = cam.tan_y * w as f32 / h as f32;
        g.cam_pos = [cam.pos.x, cam.pos.y, cam.pos.z, t];
        g.cam_right = [cam.right.x, cam.right.y, cam.right.z, tan_x];
        g.cam_up = [cam.up.x, cam.up.y, cam.up.z, cam.tan_y];
        g.cam_fwd = [cam.fwd.x, cam.fwd.y, cam.fwd.z, n as f32];
        g.res = [rw, rh, w as f32, h as f32];
        let c0 = scene::linear(scene::color(bg.colors.first().map(String::as_str).unwrap_or("#111111")));
        let c1 = scene::linear(scene::color(bg.colors.get(1).or(bg.colors.first()).map(String::as_str).unwrap_or("#000000")));
        let kind = if bg_img.is_some() { 2.0 } else if bg.kind == "radial" { 1.0 } else { 0.0 };
        g.bg_a = [c0[0], c0[1], c0[2], bg.angle.to_radians()];
        g.bg_b = [c1[0], c1[1], c1[2], kind];
        let gl = bg.glow.as_deref().map(|c| scene::linear(scene::color(c))).unwrap_or([0.0; 3]);
        g.glow = [gl[0], gl[1], gl[2], if bg.glow.is_some() { bg.glow_strength } else { 0.0 }];
        g.glow_p = [bg.glow_pos[0], bg.glow_pos[1], bg.glow_size, 0.0];
        let l = Vec3::from(fx.light).normalize_or(Vec3::Y);
        g.light = [l.x, l.y, l.z, 1.0];
        let (plane, on) = match fx.ground.as_str() {
            "wall" => ([0.0, 0.0, 1.0, -(back - fx.ground_gap)], n > 0),
            "none" => ([0.0, 1.0, 0.0, 0.0], false),
            _ => ([0.0, 1.0, 0.0, -(low - fx.ground_gap)], n > 0),
        };
        g.plane = plane;
        g.ground = [fx.shadow, fx.reflection, if on { 1.0 } else { 0.0 }, fx.env];
        g.dof = [fx.focus.unwrap_or(cam.distance), fx.dof, 0.014 * rh, if fx.dof > 0.0 { 1.0 } else { 0.0 }];
        g.post = [fx.bloom, fx.bloom_threshold, fx.vignette, fx.grain];
        let total = scene.duration();
        let fade = if scene.fade > 0.0 { ease_fn("smooth", (t / scene.fade).min((total - t) / scene.fade).clamp(0.0, 1.0)) } else { 1.0 };
        g.post2 = [fx.exposure, fade, (t * fps).round(), ss as f32];
        self.queue.write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&g));

        // overlays
        let mut draws = vec![];
        for o in &shot.overlays {
            let end = o.end.unwrap_or(dur);
            if local < o.start || local > end || (o.text.is_none() && o.image.is_none()) {
                continue;
            }
            let key = format!("{}|{w}", serde_json::to_string(o).unwrap_or_default());
            if !self.sprites.contains_key(&key) {
                match media::overlay_image(o, w as f32) {
                    Ok(img) => {
                        let s = self.make_sprite(&img);
                        self.sprites.insert(key.clone(), s);
                    }
                    Err(e) => {
                        self.errors.push(e);
                        continue;
                    }
                }
            }
            let s = &self.sprites[&key];
            let rect = overlay_rect(o, local, end, s.w, s.h, w as f32, h as f32);
            self.queue.write_buffer(&s.buf, 0, bytemuck::cast_slice(&[rect[0], rect[1], rect[2], rect[3], rect[4] * fade, 0.0, 0.0, 0.0]));
            draws.push(key);
        }

        let tg = self.targets.as_ref().unwrap();
        let view_of = |k: Option<&String>| k.and_then(|k| self.media.get(k)).map(|m| &m.view).unwrap_or(&self.dummy);
        let sv = |i: usize| view_of(slots.get(i).and_then(|s| s.as_ref()));
        let bgv = view_of(bg_img.as_ref().map(|b| &b.0));
        let d = &self.dummy;
        let groups = [
            self.bind([sv(0), sv(1), sv(2), sv(3), bgv]),
            self.bind([&tg.hdr.1, d, d, d, d]),
            self.bind([&tg.dof.1, d, d, d, d]),
            self.bind([&tg.bright.1, d, d, d, d]),
            self.bind([&tg.blur.1, d, d, d, d]),
            self.bind([&tg.dof.1, &tg.bright.1, d, d, d]),
        ];
        let outs = [&tg.hdr.1, &tg.dof.1, &tg.bright.1, &tg.blur.1, &tg.bright.1, &tg.out_view];
        let mut enc = self.device.create_command_encoder(&Default::default());
        for i in 0..6 {
            let mut rp = begin(&mut enc, outs[i], true);
            rp.set_pipeline(&self.pipes[i]);
            rp.set_bind_group(0, &groups[i], &[]);
            rp.draw(0..3, 0..1);
        }
        if !draws.is_empty() {
            let mut rp = begin(&mut enc, &tg.out_view, false);
            rp.set_pipeline(&self.sprite_pipe);
            for k in &draws {
                rp.set_bind_group(0, &self.sprites[k].bg, &[]);
                rp.draw(0..4, 0..1);
            }
        }
        self.queue.submit([enc.finish()]);
        Ok(())
    }

    fn make_sprite(&self, img: &image::RgbaImage) -> Sprite {
        let (tex, view) = Self::make_tex(&self.device, img.width(), img.height(), 1, wgpu::TextureFormat::Rgba8Unorm);
        self.upload(&tex, img, false);
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 32,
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
        Sprite { buf, bg, w: img.width() as f32, h: img.height() as f32, _tex: tex }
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

/// NDC rect [x0, y0, x1, y1] and opacity of an animated overlay.
fn overlay_rect(o: &Overlay, local: f32, end: f32, sw: f32, sh: f32, w: f32, h: f32) -> [f32; 5] {
    let k = w / 1080.0;
    let tin = ((local - o.start) / 0.6).clamp(0.0, 1.0);
    let tout = if o.end.is_some() { ((end - local) / 0.4).clamp(0.0, 1.0) } else { 1.0 };
    let (a_in, a_out) = (ease_fn("out", tin), ease_fn("smooth", tout));
    let (mut dx, mut dy, mut scl, mut op) = (0.0, 0.0, 1.0, a_in * a_out);
    match o.anim.as_str() {
        "rise" => dy = (1.0 - a_in) * 50.0 * k - (1.0 - a_out) * 20.0 * k,
        "pop" => scl = 0.8 + 0.2 * ease_fn("spring", tin),
        "slide" => dx = -(1.0 - a_in) * 80.0 * k,
        "none" => op = 1.0,
        _ => {}
    }
    let (sw, sh) = (sw * scl, sh * scl);
    let cx = o.x * w + dx;
    let x0 = match o.align.as_str() {
        "left" => cx,
        "right" => cx - sw,
        _ => cx - sw / 2.0,
    };
    let y0 = o.y * h + dy - sh / 2.0;
    [x0 / w * 2.0 - 1.0, 1.0 - y0 / h * 2.0, (x0 + sw) / w * 2.0 - 1.0, 1.0 - (y0 + sh) / h * 2.0, op]
}
