use crate::render::Renderer;
use crate::scene::{self, Device, Overlay, Scene, Shot, Track, V3};
use crate::{check, export, mcp};
use eframe::egui::{self, Color32, DragValue, RichText, Ui, pos2, vec2};
use eframe::wgpu;
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

// Fresnel palette (DESIGN.md): warm blacks, bone text, one tungsten light for action and selection.
const INK: Color32 = Color32::from_rgb(0x0b, 0x0a, 0x08);
const INK_2: Color32 = Color32::from_rgb(0x14, 0x12, 0x10);
const INK_3: Color32 = Color32::from_rgb(0x25, 0x22, 0x20);
const INK_4: Color32 = Color32::from_rgb(0x31, 0x2e, 0x2b);
const ASH: Color32 = Color32::from_rgb(0xa8, 0xa4, 0x9e);
const BONE: Color32 = Color32::from_rgb(0xf3, 0xf0, 0xea);
const TUNGSTEN: Color32 = Color32::from_rgb(0xf5, 0xd4, 0xa1);
const MODELS: [&str; 4] = ["iphone", "android", "ipad", "macbook"];
const FINISHES: [&str; 9] = ["black", "silver", "white", "orange", "blue", "titanium", "green", "midnight", "pink"];
const EASES: [&str; 9] = ["cine", "glide", "smooth", "ease", "linear", "in", "out", "expo", "spring"];
const ANIMS: [&str; 10] = ["words", "letters", "lines", "blur", "rise", "scale", "fade", "pop", "slide", "none"];
const SETS: [&str; 6] = ["void", "cyc", "plinth", "arch", "blocks", "orbs"];
const LIGHTS: [&str; 6] = ["keynote", "studio", "spotlight", "neon", "sunset", "daylight"];
const GRADES: [&str; 7] = ["neutral", "warm", "cool", "teal-orange", "mono", "punch", "matte"];
const TRANSITIONS: [&str; 8] = ["cut", "dissolve", "whip", "whip-left", "zoom", "blur", "flash", "dip"];
const DEVICE_MOVES: [&str; 9] = ["", "turn", "spin", "rise", "drop", "tilt", "slide-in", "slide-out", "settle"];
const MOVES: [&str; 11] = ["", "push", "pull", "orbit", "orbit-left", "rise", "descend", "drift", "dolly-zoom", "reveal", "spiral"];
const SIZES: [(&str, &str); 5] = [("story", "Story 9:16"), ("post", "Post 4:5"), ("square", "Square 1:1"), ("landscape", "Landscape 16:9"), ("4k", "Story 4K")];

pub fn run(path: PathBuf) -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1480.0, 960.0]).with_min_inner_size([960.0, 640.0]).with_title("Fresnel"),
        ..Default::default()
    };
    eframe::run_native("Fresnel", opts, Box::new(move |cc| Ok(Box::new(App::new(cc, path)))))
}

type Job = Arc<Mutex<(f32, Option<Result<PathBuf, String>>)>>;

type Review = Arc<Mutex<Option<Result<(Scene, Vec<String>, Vec<String>), String>>>>;

#[derive(Clone, Copy, PartialEq)]
enum Out {
    Still,
    Video,
    Board,
}

struct App {
    path: PathBuf,
    scene: Scene,
    saved: Scene,
    mtime: Option<SystemTime>,
    last_check: Instant,
    last_edit: Instant,
    r: Renderer,
    tex: Option<(egui::TextureId, (u32, u32, u32))>,
    last: Option<(Scene, f32, u32, u32, u32)>,
    t: f32,
    playing: bool,
    tick: Instant,
    shot: usize,
    json: String,
    json_err: Option<String>,
    show_json: bool,
    job: Option<(Job, Out)>,
    /// A running or finished `check`: the scene it looked at, then the fixed scene, what it fixed and what is left.
    review: Option<(Review, Scene)>,
    status: String,
    done: Option<PathBuf>,
    wordmark: Option<egui::TextureHandle>,
    /// FRESNEL_SNAPSHOT=out.png [FRESNEL_SNAPSHOT_T=seconds]: save a window screenshot and quit (README images)
    snapshot: Option<(String, u32)>,
}

fn theme(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, path, family) in [
        ("sf", "/System/Library/Fonts/SFNS.ttf".to_string(), egui::FontFamily::Proportional),
        ("plex", format!("{}/Library/Fonts/IBMPlexMono-Regular.ttf", scene::home().display()), egui::FontFamily::Monospace),
    ] {
        if let Ok(data) = std::fs::read(path) {
            fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(data)));
            fonts.families.entry(family).or_default().insert(0, name.into());
        }
    }
    ctx.set_fonts(fonts);
    let mut v = egui::Visuals::dark();
    v.panel_fill = INK_2;
    v.window_fill = INK_2;
    v.extreme_bg_color = INK;
    v.faint_bg_color = INK_3;
    v.window_stroke = egui::Stroke::new(1.0, INK_3);
    v.selection.bg_fill = TUNGSTEN;
    v.selection.stroke = egui::Stroke::new(1.0, INK);
    v.hyperlink_color = TUNGSTEN;
    let r = egui::CornerRadius::same(6);
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, ASH);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, INK_3);
    for (w, fill) in [(&mut v.widgets.inactive, INK_3), (&mut v.widgets.hovered, INK_4), (&mut v.widgets.active, INK_4), (&mut v.widgets.open, INK_3)] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = egui::Stroke::NONE;
        w.fg_stroke = egui::Stroke::new(1.0, BONE);
        w.corner_radius = r;
        w.expansion = 0.0;
    }
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(10.0, 4.0);
        s.spacing.interact_size.y = 22.0;
        s.spacing.slider_width = 150.0;
        for (style, size) in [(egui::TextStyle::Body, 13.0), (egui::TextStyle::Button, 13.0), (egui::TextStyle::Small, 11.0), (egui::TextStyle::Heading, 15.0), (egui::TextStyle::Monospace, 12.0)] {
            if let Some(f) = s.text_styles.get_mut(&style) {
                f.size = size;
            }
        }
    });
}

fn mtime(p: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn blank_template() -> Scene {
    let mut s: Scene = mcp::TEMPLATES.iter().find(|t| t.0 == "hero_orbit").and_then(|t| serde_json::from_str(t.2).ok()).unwrap_or_default();
    for sh in &mut s.shots {
        for d in &mut sh.devices {
            d.screen = None;
        }
    }
    s
}

impl App {
    fn new(cc: &eframe::CreationContext, path: PathBuf) -> Self {
        let rs = cc.wgpu_render_state.as_ref().expect("Fresnel needs the wgpu renderer");
        rs.device.on_uncaptured_error(Arc::new(|e: wgpu::Error| eprintln!("wgpu: {e}")));
        let r = Renderer::new(rs.device.clone(), rs.queue.clone());
        theme(&cc.egui_ctx);
        let wordmark = image::load_from_memory(include_bytes!("../brand/logo/wordmark-ui.png")).ok().map(|i| {
            let i = i.to_rgba8();
            cc.egui_ctx.load_texture("wordmark", egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()), egui::TextureOptions::LINEAR)
        });
        let scene = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(blank_template);
        let _ = std::fs::write(scene::workdir("").join(".gui.pid"), std::process::id().to_string());
        let mut app = Self {
            path,
            saved: scene.clone(),
            json: serde_json::to_string_pretty(&scene).unwrap_or_default(),
            scene,
            mtime: None,
            last_check: Instant::now(),
            last_edit: Instant::now(),
            r,
            tex: None,
            last: None,
            t: 0.0,
            playing: true,
            tick: Instant::now(),
            shot: 0,
            json_err: None,
            show_json: false,
            job: None,
            review: None,
            status: String::new(),
            done: None,
            wordmark,
            snapshot: std::env::var("FRESNEL_SNAPSHOT").ok().map(|p| (p, 0)),
        };
        if app.snapshot.is_some() {
            app.playing = false;
            app.t = std::env::var("FRESNEL_SNAPSHOT_T").ok().and_then(|t| t.parse().ok()).unwrap_or(1.5);
        }
        if !app.path.exists() {
            app.save();
        }
        app.mtime = mtime(&app.path);
        app
    }

    fn save(&mut self) {
        match std::fs::write(&self.path, serde_json::to_string_pretty(&self.scene).unwrap_or_default()) {
            Ok(()) => {
                self.saved = self.scene.clone();
                self.mtime = mtime(&self.path);
            }
            Err(e) => self.status = format!("save failed: {e}"),
        }
    }

    fn open(&mut self, path: PathBuf) {
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str::<Scene>(&s).map_err(|e| e.to_string())) {
            Ok(s) => {
                self.path = path;
                self.set_scene(s);
                self.saved = self.scene.clone();
                self.mtime = mtime(&self.path);
            }
            Err(e) => self.status = format!("{}: {e}", path.display()),
        }
    }

    fn set_scene(&mut self, s: Scene) {
        self.scene = s;
        self.json = serde_json::to_string_pretty(&self.scene).unwrap_or_default();
        self.shot = self.shot.min(self.scene.shots.len().saturating_sub(1));
        self.r.clear_cache();
    }

    /// Follow edits made on disk (e.g. by the MCP server) and autosave ours.
    fn sync_file(&mut self) {
        if self.scene != self.saved && self.last_edit.elapsed().as_secs_f32() > 0.6 {
            self.json = serde_json::to_string_pretty(&self.scene).unwrap_or_default();
            self.save();
        }
        if self.last_check.elapsed().as_secs_f32() < 0.4 {
            return;
        }
        self.last_check = Instant::now();
        let m = mtime(&self.path);
        if m.is_some() && m != self.mtime {
            self.mtime = m;
            if let Some(s) = std::fs::read_to_string(&self.path).ok().and_then(|s| serde_json::from_str::<Scene>(&s).ok()) {
                if s != self.scene {
                    self.set_scene(s.clone());
                    self.saved = s;
                    self.t = 0.0;
                    self.status = "Scene updated from disk".into();
                }
            }
        }
    }

    fn drops(&mut self, ctx: &egui::Context) {
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        for f in files {
            let p = f.path().to_path_buf();
            if p.as_os_str().is_empty() {
                continue;
            }
            let s = p.display().to_string();
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if ext == "json" {
                self.open(p);
            } else if matches!(ext.as_str(), "mp3" | "m4a" | "wav" | "aac") {
                self.scene.audio = Some(s);
            } else if let Some(shot) = self.scene.shots.get_mut(self.shot) {
                if shot.devices.is_empty() {
                    shot.devices.push(Device::default());
                }
                let i = shot.devices.iter().position(|d| d.screen.is_none()).unwrap_or(0);
                let d = &mut shot.devices[i];
                d.screen = Some(s);
            }
            self.last_edit = Instant::now();
        }
    }

    fn start_export(&mut self, ctx: &egui::Context, kind: Out) {
        let out = if kind == Out::Board {
            let stem = self.path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or("scene".into());
            scene::workdir("renders").join(format!("{stem}-storyboard.png"))
        } else {
            let ext = if kind == Out::Still { "png" } else { "mp4" };
            let Some(out) = rfd::FileDialog::new().set_directory(scene::workdir("renders")).set_file_name(format!("fresnel.{ext}")).save_file() else { return };
            out
        };
        let job: Job = Arc::new(Mutex::new((0.0, None)));
        let (j, scene, t, ctx) = (job.clone(), self.scene.clone(), self.t, ctx.clone());
        std::thread::spawn(move || {
            let res = (|| -> Result<PathBuf, String> {
                let mut r = Renderer::headless()?;
                if kind == Out::Board {
                    export::storyboard(&mut r, &scene)?.save(&out).map_err(|e| e.to_string())?;
                    let _ = std::process::Command::new("open").arg(&out).status();
                } else if kind == Out::Still {
                    export::render_png(&mut r, &scene, t, &out)?;
                } else {
                    let jj = j.clone();
                    let c = ctx.clone();
                    export::render_video(&mut r, &scene, &out, &mut |p| {
                        jj.lock().unwrap().0 = p;
                        c.request_repaint();
                    })?;
                }
                Ok(out)
            })();
            j.lock().unwrap().1 = Some(res);
            ctx.request_repaint();
        });
        self.job = Some((job, kind));
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            match &self.wordmark {
                Some(t) => {
                    ui.add(egui::Image::new((t.id(), vec2(12.0 * 8.16, 12.0))));
                }
                None => {
                    ui.label(RichText::new("FRESNEL").color(BONE));
                }
            }
            ui.add_space(12.0);
            if ui.button("Open…").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("scene", &["json"]).set_directory(scene::workdir("")).pick_file() {
                    self.open(p);
                }
            }
            if ui.button("Save as…").clicked() {
                if let Some(p) = rfd::FileDialog::new().set_directory(scene::workdir("")).set_file_name("scene.json").save_file() {
                    self.path = p;
                    self.save();
                }
            }
            ui.menu_button("Templates", |ui| {
                for (name, desc, json) in mcp::TEMPLATES {
                    if ui.button(name).on_hover_text(desc).clicked() {
                        if let Ok(mut s) = serde_json::from_str::<Scene>(json) {
                            let screens: Vec<String> = self.scene.shots.iter().flat_map(|s| s.devices.iter().filter_map(|d| d.screen.clone())).collect();
                            let mut i = 0;
                            for sh in &mut s.shots {
                                for d in &mut sh.devices {
                                    d.screen = screens.get(i % screens.len().max(1)).cloned();
                                    i += 1;
                                }
                            }
                            self.set_scene(s);
                            self.last_edit = Instant::now();
                            self.t = 0.0;
                        }
                        ui.close();
                    }
                }
            });
            ui.label(RichText::new(self.path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()).weak());
            ui.separator();
            egui::ComboBox::from_id_salt("size").selected_text(SIZES.iter().find(|s| s.0 == self.scene.size).map(|s| s.1).unwrap_or(&self.scene.size)).show_ui(ui, |ui| {
                for (k, l) in SIZES {
                    ui.selectable_value(&mut self.scene.size, k.to_string(), l);
                }
            });
            egui::ComboBox::from_id_salt("fps").selected_text(format!("{} fps", self.scene.fps)).width(70.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.scene.fps, 30, "30 fps");
                ui.selectable_value(&mut self.scene.fps, 60, "60 fps");
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.toggle_value(&mut self.show_json, "JSON").on_hover_text("Edit the scene as JSON");
                let busy = self.job.is_some();
                if ui.add_enabled(!busy, egui::Button::new(RichText::new("Render video").color(INK)).fill(TUNGSTEN)).on_hover_text("Export the whole scene as mp4, or as a looping .gif or .webp").clicked() {
                    self.start_export(ui.ctx(), Out::Video);
                }
                if ui.add_enabled(!busy, egui::Button::new("Still")).on_hover_text("Export this frame as png").clicked() {
                    self.start_export(ui.ctx(), Out::Still);
                }
                if ui.add_enabled(!busy, egui::Button::new("Storyboard")).on_hover_text("The whole film on one image: start, middle and end of every shot").clicked() {
                    self.start_export(ui.ctx(), Out::Board);
                }
                if ui.add_enabled(self.review.is_none(), egui::Button::new("Check")).on_hover_text("Review every shot like a director: cropped devices, unreadable screens, titles over a device or without contrast").clicked() {
                    self.start_check(ui.ctx());
                }
                if let Some((job, _)) = &self.job {
                    let (p, res) = { let g = job.lock().unwrap(); (g.0, g.1.clone()) };
                    match res {
                        None => {
                            ui.add(egui::ProgressBar::new(p).desired_width(160.0).show_percentage());
                        }
                        Some(r) => {
                            match r {
                                Ok(p) => {
                                    self.status = format!("Exported {}", p.display());
                                    self.done = Some(p);
                                }
                                Err(e) => self.status = format!("Export failed: {e}"),
                            }
                            self.job = None;
                        }
                    }
                }
            });
        });
    }

    fn inspector(&mut self, ui: &mut Ui) {
        let before = self.scene.clone();
        let sc = &mut self.scene;
        egui::CollapsingHeader::new("Backdrop").default_open(true).show(ui, |ui| {
            if sc.background.colors.len() < 2 {
                let c = sc.background.colors.first().cloned().unwrap_or("#111111".into());
                sc.background.colors = vec![c.clone(), c];
            }
            let bg = &mut sc.background;
            let lights = matches!(bg.kind.as_str(), "aurora" | "rings" | "beams");
            if lights && bg.colors.len() < 4 {
                // the lights of the animated backdrops start from Fresnel's own tungsten
                let defaults = ["#0b0a08", "#f5d4a1", "#ff9a52", "#3a2a1c"];
                bg.colors.extend(defaults[bg.colors.len()..].iter().map(|c| scene::Hue::from(*c)));
            }
            ui.horizontal(|ui| {
                ui.label("Colors");
                let n = if lights { bg.colors.len().min(4) } else { 2 };
                for c in bg.colors.iter_mut().take(n) {
                    hue_ui(ui, c);
                }
                egui::ComboBox::from_id_salt("bgkind").selected_text(bg.kind.clone()).width(80.0).show_ui(ui, |ui| {
                    for k in ["linear", "radial", "aurora", "rings", "beams"] {
                        ui.selectable_value(&mut bg.kind, k.into(), k);
                    }
                });
            });
            if bg.kind == "linear" {
                ui.add(egui::Slider::new(&mut bg.angle, 0.0..=360.0).text("angle"));
            }
            if lights {
                ui.add(egui::Slider::new(&mut bg.motion, 0.0..=3.0).text("motion"));
            }
            ui.horizontal(|ui| {
                let mut on = bg.glow.is_some();
                if ui.checkbox(&mut on, "Glow").changed() {
                    bg.glow = on.then(|| "#b8f5a0".into());
                }
                if let Some(g) = &mut bg.glow {
                    color_hex(ui, g);
                }
            });
            if bg.glow.is_some() {
                ui.add(egui::Slider::new(&mut bg.glow_strength, 0.0..=1.0).text("strength"));
                ui.add(egui::Slider::new(&mut bg.glow_size, 0.05..=1.2).text("size"));
                ui.add(egui::Slider::new(&mut bg.glow_pos[1], 0.0..=1.0).text("height"));
            }
            file_row(ui, "Photo", &mut bg.image, &["png", "jpg", "jpeg", "webp"]);
        });
        egui::CollapsingHeader::new("Lights and lens").default_open(true).show(ui, |ui| {
            let fx = &mut sc.effects;
            ui.horizontal(|ui| {
                ui.label("Set");
                combo(ui, "set", &mut fx.set, &SETS);
                ui.label("Light");
                combo(ui, "lighting", &mut fx.lighting, &LIGHTS);
            });
            if fx.set != "void" {
                ui.horizontal(|ui| {
                    ui.label("Set color");
                    opt_color(ui, &mut fx.set_color, "#1a1a1d");
                    ui.label("Props");
                    opt_color(ui, &mut fx.prop_color, "#2a2a2e");
                });
                let mut haze = fx.haze.clone().unwrap_or(Track::Const(0.0));
                let before = haze.clone();
                track(ui, "Haze", &mut haze, 0.0..=1.0, 0.01);
                if haze != before {
                    fx.haze = Some(haze);
                }
            }
            ui.horizontal(|ui| {
                ui.label("Grade");
                combo(ui, "grade", &mut fx.grade, &GRADES);
            });
            ui.add(egui::Slider::new(&mut fx.motion_blur, 0.0..=1.0).text("motion blur"));
            track(ui, "Glint", &mut fx.glint, 0.0..=2.0, 0.02);
            track(ui, "Depth", &mut fx.dof, 0.0..=30.0, 0.05);
            track(ui, "Bloom", &mut fx.bloom, 0.0..=1.0, 0.01);
            track(ui, "Vignette", &mut fx.vignette, 0.0..=1.0, 0.01);
            ui.add(egui::Slider::new(&mut fx.grain, 0.0..=0.6).text("grain"));
            ui.horizontal(|ui| {
                ui.label("Ground");
                for g in ["floor", "wall", "none"] {
                    ui.selectable_value(&mut fx.ground, g.into(), g);
                }
            });
            ui.add(egui::Slider::new(&mut fx.shadow, 0.0..=1.0).text("shadow"));
            track(ui, "Reflection", &mut fx.reflection, 0.0..=1.0, 0.01);
            ui.add(egui::Slider::new(&mut fx.ground_gap, 0.0..=1.5).text("gap"));
            track(ui, "Studio", &mut fx.env, 0.0..=3.0, 0.02);
            track(ui, "Exposure", &mut fx.exposure, 0.1..=3.0, 0.01);
            v3(ui, "Light", &mut fx.light, 0.02);
            ui.horizontal(|ui| {
                ui.label("Tone map");
                combo(ui, "tonemap", &mut fx.tonemap, &["standard", "agx"]);
            });
            file_row(ui, "HDRI", &mut fx.hdri, &["hdr", "exr"]);
            if fx.hdri.is_some() {
                ui.add(egui::Slider::new(&mut fx.hdri_intensity, 0.0..=3.0).text("HDRI intensity"));
                ui.add(egui::Slider::new(&mut fx.hdri_rotation, -180.0..=180.0).text("HDRI turn"));
            }
            file_row(ui, "LUT", &mut fx.lut, &["cube"]);
            if fx.lut.is_some() {
                ui.add(egui::Slider::new(&mut fx.lut_strength, 0.0..=1.0).text("LUT strength"));
            }
            ui.add(egui::Slider::new(&mut sc.fade, 0.0..=1.5).text("fade in/out"));
            file_row(ui, "Music", &mut sc.audio, &["mp3", "m4a", "wav", "aac"]);
            ui.horizontal(|ui| {
                ui.checkbox(&mut sc.sync, "cut on the beat").on_hover_text("Find the music's tempo and first beat");
                ui.checkbox(&mut sc.sfx, "sound design").on_hover_text("Whoosh on whips and zooms, swell on dissolves, hit on cuts");
            });
            ui.horizontal(|ui| {
                ui.label("Master");
                combo(ui, "codec", &mut sc.codec, &["h264", "prores", "prores4444"]);
            });
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Shots").color(BONE));
            for i in 0..sc.shots.len() {
                if ui.selectable_label(self.shot == i, format!(" {} ", i + 1)).clicked() {
                    self.shot = i;
                    self.t = sc.shot_start(i) + 0.01;
                }
            }
            if ui.button("+").on_hover_text("Duplicate this shot").clicked() {
                let s = sc.shots.get(self.shot).cloned().unwrap_or_default();
                sc.shots.insert(self.shot + 1, s);
                self.shot += 1;
            }
            if sc.shots.len() > 1 && ui.button("×").on_hover_text("Delete this shot").clicked() {
                sc.shots.remove(self.shot);
                self.shot = self.shot.min(sc.shots.len() - 1);
            }
        });
        if let Some(shot) = sc.shots.get_mut(self.shot) {
            shot_ui(ui, shot, self.shot);
        }
        if self.scene != before {
            self.last_edit = Instant::now();
        }
    }

    fn timeline(&mut self, ui: &mut Ui) {
        let dur = self.scene.duration();
        ui.horizontal(|ui| {
            if ui.button(if self.playing { "⏸" } else { "▶" }).clicked() {
                self.playing = !self.playing;
            }
            ui.monospace(format!("{:5.2} / {:.2}s", self.t, dur));
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), egui::Sense::click_and_drag());
            let p = ui.painter();
            p.rect_filled(rect, 6.0, INK);
            let mut x = rect.left();
            for i in 0..self.scene.shots.len() {
                let sd = self.scene.shot_dur(i);
                let w = sd / dur * rect.width();
                let r = egui::Rect::from_min_size(pos2(x + 1.0, rect.top()), vec2(w - 2.0, rect.height()));
                p.rect_filled(r, 5.0, if i == self.shot { INK_4 } else { INK_3 });
                if i == self.shot {
                    p.rect_filled(egui::Rect::from_min_size(r.left_top(), vec2(r.width(), 2.0)), 0.0, TUNGSTEN);
                }
                p.text(r.left_center() + vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, format!("Shot {}  {:.1} s", i + 1, sd), egui::FontId::proportional(12.0), if i == self.shot { BONE } else { ASH });
                x += w;
            }
            let px = rect.left() + self.t / dur * rect.width();
            p.line_segment([pos2(px, rect.top() - 3.0), pos2(px, rect.bottom() + 3.0)], (2.0, TUNGSTEN));
            if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
                self.t = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0) * dur;
                self.shot = self.scene.locate(self.t).0;
                self.playing = false;
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.status).weak());
            if let Some(p) = self.done.clone() {
                if ui.small_button("Reveal in Finder").clicked() {
                    let _ = std::process::Command::new("open").arg("-R").arg(p).status();
                }
            }
        });
    }

    fn start_check(&mut self, ctx: &egui::Context) {
        let rv: Review = Arc::new(Mutex::new(None));
        let (rv2, sc, ctx) = (rv.clone(), self.scene.clone(), ctx.clone());
        std::thread::spawn(move || {
            let res = Renderer::headless().map(|mut r| check::fix(&mut r, &sc));
            *rv2.lock().unwrap() = Some(res);
            ctx.request_repaint();
        });
        self.review = Some((rv, self.scene.clone()));
    }

    fn review_ui(&mut self, ui: &mut Ui) {
        let Some((rv, src)) = self.review.clone() else { return };
        let res = rv.lock().unwrap().clone();
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Check").color(BONE));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| close = ui.small_button("×").clicked());
        });
        ui.separator();
        match res {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Reviewing every shot…");
                });
            }
            Some(Err(e)) => {
                ui.label(e);
            }
            Some(Ok((fixed, done, left))) => {
                if done.is_empty() && left.is_empty() {
                    ui.label("No problems found. Ready to render.");
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if !done.is_empty() {
                        ui.label(RichText::new(format!("{} Fresnel can fix", done.len())).color(TUNGSTEN));
                        for f in &done {
                            ui.label(RichText::new(f).weak());
                        }
                        let fresh = self.scene == src;
                        if ui.add_enabled(fresh, egui::Button::new(RichText::new("Apply fixes").color(INK)).fill(TUNGSTEN)).on_disabled_hover_text("The scene changed since: check again").clicked() {
                            self.status = format!("Applied {} fixes", done.len());
                            self.set_scene(fixed.clone());
                            self.last_edit = Instant::now();
                            close = true;
                        }
                        ui.add_space(10.0);
                    }
                    if !left.is_empty() {
                        ui.label(RichText::new(format!("{} to fix by hand", left.len())).color(BONE));
                        for f in &left {
                            ui.label(RichText::new(f).weak());
                        }
                    }
                });
            }
        }
        if close {
            self.review = None;
        }
    }

    fn json_ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.button("Apply").clicked() {
                match serde_json::from_str::<Scene>(&self.json) {
                    Ok(s) => {
                        self.set_scene(s);
                        self.last_edit = Instant::now();
                        self.json_err = None;
                    }
                    Err(e) => self.json_err = Some(e.to_string()),
                }
            }
            if ui.button("Refresh").clicked() {
                self.json = serde_json::to_string_pretty(&self.scene).unwrap_or_default();
            }
        });
        if let Some(e) = &self.json_err {
            ui.colored_label(Color32::LIGHT_RED, e);
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut self.json).code_editor().desired_width(f32::INFINITY));
        });
    }

    fn preview(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        let avail = ui.available_rect_before_wrap();
        let (sw, sh) = self.scene.dims();
        let k = (avail.width() / sw as f32).min(avail.height() / sh as f32) * 0.96;
        let rect = egui::Rect::from_center_size(avail.center(), vec2(sw as f32 * k, sh as f32 * k));
        let ppp = ui.ctx().pixels_per_point();
        let pw = ((rect.width() * ppp) as u32).clamp(16, sw) & !1;
        let ph = ((rect.height() * ppp) as u32).clamp(16, sh) & !1;
        let ss = if self.playing { 1 } else { 2 };
        let key = (self.scene.clone(), self.t, pw, ph, ss);
        if self.last.as_ref() != Some(&key) {
            if let Err(e) = self.r.render(&self.scene, self.t, pw, ph, ss) {
                self.status = e;
            }
            if let Some(e) = self.r.errors.pop() {
                self.status = e;
                self.r.errors.clear();
            }
            self.last = Some(key);
            if let (Some(rs), Some(view)) = (frame.wgpu_render_state(), self.r.output_view()) {
                let mut er = rs.renderer.write();
                match self.tex {
                    Some((id, dims)) if dims != (pw, ph, ss) => {
                        er.update_egui_texture_from_wgpu_texture(&rs.device, view, wgpu::FilterMode::Linear, id);
                        self.tex = Some((id, (pw, ph, ss)));
                    }
                    Some(_) => {}
                    None => self.tex = Some((er.register_native_texture(&rs.device, view, wgpu::FilterMode::Linear), (pw, ph, ss))),
                }
            }
        }
        let p = ui.painter();
        p.rect_filled(rect.expand(1.0), 4.0, INK_2);
        if let Some((id, _)) = self.tex {
            p.image(id, rect, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        if ui.ctx().input(|i| !i.raw.hovered_files.is_empty()) {
            p.rect_filled(rect, 6.0, Color32::from_black_alpha(160));
            p.text(rect.center(), egui::Align2::CENTER_CENTER, "Drop a screenshot or a recording", egui::FontId::proportional(22.0), Color32::WHITE);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some((path, n)) = &mut self.snapshot {
            ctx.request_repaint();
            // FRESNEL_SNAPSHOT_CHECK=1 opens the check panel and waits for it
            if std::env::var("FRESNEL_SNAPSHOT_CHECK").is_ok() && self.review.is_none() && *n == 0 {
                *n = 1;
                self.start_check(&ctx);
                return;
            }
            if !self.review.as_ref().is_some_and(|(r, _)| r.lock().unwrap().is_none()) {
                *n += 1;
            }
            if *n == 60 {
                let path = path.clone();
                ctx.request_screenshot(move |img| {
                    let px: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                    if let Some(i) = image::RgbaImage::from_raw(img.resolution()[0] as u32, img.resolution()[1] as u32, px) {
                        let _ = i.save(&path);
                    }
                    std::process::exit(0);
                });
            }
        }
        self.sync_file();
        self.drops(&ctx);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            self.save();
        }
        let dt = self.tick.elapsed().as_secs_f32().min(0.1);
        self.tick = Instant::now();
        let dur = self.scene.duration();
        if self.playing {
            self.t += dt;
            if self.t >= dur {
                self.t = 0.0;
            }
            self.shot = self.scene.locate(self.t).0;
            ctx.request_repaint();
        }
        self.t = self.t.min(dur);
        if self.job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        egui::Panel::top("top").show(ui, |ui| self.toolbar(ui));
        egui::Panel::left("inspector").resizable(true).default_size(360.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.inspector(ui));
        });
        if self.show_json {
            egui::Panel::right("json").resizable(true).default_size(420.0).show(ui, |ui| self.json_ui(ui));
        }
        if self.review.is_some() {
            egui::Panel::right("review").resizable(true).default_size(340.0).show(ui, |ui| self.review_ui(ui));
        }
        egui::Panel::bottom("timeline").show(ui, |ui| self.timeline(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(INK)).show(ui, |ui| self.preview(ui, frame));
    }
}

// ---------------------------------------------------------------- widgets

fn shot_ui(ui: &mut Ui, shot: &mut Shot, si: usize) {
    ui.horizontal(|ui| {
        ui.label("Duration");
        ui.add(DragValue::new(&mut shot.duration).speed(0.05).range(0.3..=30.0).suffix(" s"));
        egui::ComboBox::from_id_salt(("ease", si)).selected_text(shot.ease.clone()).width(80.0).show_ui(ui, |ui| {
            for e in EASES {
                ui.selectable_value(&mut shot.ease, e.into(), e);
            }
        });
        if si > 0 {
            ui.label("in");
            combo(ui, &format!("tr{si}"), &mut shot.transition, &TRANSITIONS);
        }
    });
    egui::CollapsingHeader::new("Camera").id_salt(("cam", si)).default_open(true).show(ui, |ui| {
        let c = &mut shot.camera;
        track(ui, "Yaw", &mut c.yaw, -360.0..=360.0, 0.5);
        track(ui, "Pitch", &mut c.pitch, -89.0..=89.0, 0.3);
        track(ui, "Distance", &mut c.distance, 0.5..=30.0, 0.02);
        track(ui, "FOV", &mut c.fov, 5.0..=120.0, 0.2);
        track(ui, "Roll", &mut c.roll, -180.0..=180.0, 0.2);
        v3(ui, "Target", &mut c.target, 0.01);
        ui.horizontal(|ui| {
            ui.label("Move");
            egui::ComboBox::from_id_salt(("move", si)).selected_text(if c.motion.is_empty() { "none" } else { c.motion.as_str() }).width(96.0).show_ui(ui, |ui| {
                for m in MOVES {
                    ui.selectable_value(&mut c.motion, m.into(), if m.is_empty() { "none" } else { m });
                }
            });
            if !c.motion.is_empty() {
                ui.add(DragValue::new(&mut c.amount).speed(0.02).range(0.0..=3.0).prefix("× "));
            }
        });
        ui.add(egui::Slider::new(&mut c.shake, 0.0..=2.0).text("handheld"));
    });
    let mut remove = None;
    for (i, d) in shot.devices.iter_mut().enumerate() {
        egui::CollapsingHeader::new(format!("{} {}", d.model, i + 1)).id_salt(("dev", si, i)).default_open(i == 0).show(ui, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt(("model", si, i)).selected_text(d.model.clone()).width(90.0).show_ui(ui, |ui| {
                    for m in MODELS {
                        ui.selectable_value(&mut d.model, m.into(), m);
                    }
                });
                egui::ComboBox::from_id_salt(("finish", si, i)).selected_text(d.color.clone()).width(90.0).show_ui(ui, |ui| {
                    for f in FINISHES {
                        ui.selectable_value(&mut d.color, f.into(), f);
                    }
                });
                color_hex(ui, &mut d.color);
                if ui.small_button("×").clicked() {
                    remove = Some(i);
                }
            });
            file_row(ui, "Screen", &mut d.screen, &["png", "jpg", "jpeg", "webp", "mp4", "mov", "m4v"]);
            v3(ui, "Position", &mut d.position, 0.01);
            v3(ui, "Rotation", &mut d.rotation, 0.5);
            track(ui, "Scale", &mut d.scale, 0.05..=5.0, 0.01);
            track(ui, "Scroll", &mut d.scroll, 0.0..=1.0, 0.005);
            if d.model == "macbook" {
                track(ui, "Lid", &mut d.lid, 0.0..=180.0, 0.5);
            }
            track(ui, "Zoom", &mut d.zoom, 1.0..=6.0, 0.01);
            ui.horizontal(|ui| {
                ui.label("Move");
                egui::ComboBox::from_id_salt(("dmove", si, i)).selected_text(if d.motion.is_empty() { "none" } else { d.motion.as_str() }).width(96.0).show_ui(ui, |ui| {
                    for m in DEVICE_MOVES {
                        ui.selectable_value(&mut d.motion, m.into(), if m.is_empty() { "none" } else { m });
                    }
                });
                if !d.motion.is_empty() {
                    ui.add(DragValue::new(&mut d.amount).speed(0.02).range(0.0..=3.0).prefix("× "));
                }
            });
            ui.add(egui::Slider::new(&mut d.float, 0.0..=2.0).text("float"));
            ui.add(egui::Slider::new(&mut d.brightness, 0.2..=1.6).text("brightness"));
        });
    }
    if let Some(i) = remove {
        shot.devices.remove(i);
    }
    let mut remove = None;
    for (i, o) in shot.overlays.iter_mut().enumerate() {
        let title = o.text.clone().or(o.image.clone()).unwrap_or_default();
        egui::CollapsingHeader::new(format!("Title · {}", title.chars().take(24).collect::<String>())).id_salt(("ov", si, i)).show(ui, |ui| {
            if let Some(t) = &mut o.text {
                ui.add(egui::TextEdit::multiline(t).desired_rows(2).desired_width(f32::INFINITY));
            } else {
                file_row(ui, "Image", &mut o.image, &["png", "jpg", "jpeg", "webp"]);
            }
            ui.horizontal(|ui| {
                ui.label("x");
                ui.add(DragValue::new(&mut o.x).speed(0.005).range(0.0..=1.0));
                ui.label("y");
                ui.add(DragValue::new(&mut o.y).speed(0.005).range(0.0..=1.0));
                ui.label("width");
                ui.add(DragValue::new(&mut o.width).speed(0.005).range(0.05..=1.0));
            });
            if o.text.is_some() {
                ui.horizontal(|ui| {
                    ui.label("size");
                    ui.add(DragValue::new(&mut o.size).speed(0.5).range(8.0..=400.0));
                    ui.label("weight");
                    ui.add(DragValue::new(&mut o.weight).speed(5.0).range(100.0..=1000.0));
                    color_hex(ui, &mut o.color);
                });
            }
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt(("anim", si, i)).selected_text(o.anim.clone()).width(70.0).show_ui(ui, |ui| {
                    for a in ANIMS {
                        ui.selectable_value(&mut o.anim, a.into(), a);
                    }
                });
                egui::ComboBox::from_id_salt(("layer", si, i)).selected_text(o.layer.clone()).width(56.0).show_ui(ui, |ui| {
                    for l in ["front", "back"] {
                        ui.selectable_value(&mut o.layer, l.into(), l);
                    }
                });
                ui.label("from");
                ui.add(DragValue::new(&mut o.start).speed(0.02).range(0.0..=60.0).suffix(" s"));
                let mut has_end = o.end.is_some();
                if ui.checkbox(&mut has_end, "until").changed() {
                    o.end = has_end.then_some(o.start + 2.0);
                }
                if let Some(e) = &mut o.end {
                    ui.add(DragValue::new(e).speed(0.02).range(0.0..=60.0).suffix(" s"));
                }
                if ui.small_button("×").clicked() {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        shot.overlays.remove(i);
    }
    ui.horizontal(|ui| {
        if shot.devices.len() < 4 && ui.button("+ Device").clicked() {
            let mut d = shot.devices.last().cloned().unwrap_or_default();
            d.position = V3::Const([shot.devices.len() as f32 * 0.6, 0.0, -0.4]);
            shot.devices.push(d);
        }
        if ui.button("+ Title").clicked() {
            shot.overlays.push(Overlay { text: Some("New headline".into()), ..Default::default() });
        }
        if ui.button("+ Logo").clicked() {
            if let Some(p) = rfd::FileDialog::new().add_filter("image", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                shot.overlays.push(Overlay { image: Some(p.display().to_string()), width: 0.25, y: 0.45, anim: "pop".into(), ..Default::default() });
            }
        }
    });
}

fn track(ui: &mut Ui, label: &str, t: &mut Track, range: RangeInclusive<f32>, speed: f32) {
    ui.horizontal(|ui| {
        ui.add_sized([62.0, 18.0], egui::Label::new(label));
        let mut new = None;
        match t {
            Track::Const(v) => {
                ui.add(DragValue::new(v).speed(speed).range(range));
                if ui.small_button("◆").on_hover_text("Animate over the shot").clicked() {
                    new = Some(Track::Range([*v, *v]));
                }
            }
            Track::Range([a, b]) => {
                ui.add(DragValue::new(a).speed(speed).range(range.clone()));
                ui.label("→");
                ui.add(DragValue::new(b).speed(speed).range(range));
                if ui.small_button("×").on_hover_text("Stop animating").clicked() {
                    new = Some(Track::Const(*a));
                }
            }
            Track::Keys(k) => {
                ui.label(RichText::new(format!("{} keyframes", k.len())).color(TUNGSTEN));
                if ui.small_button("×").clicked() {
                    new = Some(Track::Const(k.first().map(|x| x[1]).unwrap_or(0.0)));
                }
            }
        }
        if let Some(n) = new {
            *t = n;
        }
    });
}

fn v3(ui: &mut Ui, label: &str, v: &mut V3, speed: f32) {
    ui.horizontal(|ui| {
        ui.add_sized([62.0, 18.0], egui::Label::new(label));
        let mut new = None;
        match v {
            V3::Const(a) => {
                for x in a.iter_mut() {
                    ui.add(DragValue::new(x).speed(speed));
                }
                if ui.small_button("◆").on_hover_text("Animate over the shot").clicked() {
                    new = Some(V3::Range([*a, *a]));
                }
            }
            V3::Range([a, b]) => {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        for x in a.iter_mut() {
                            ui.add(DragValue::new(x).speed(speed));
                        }
                    });
                    ui.horizontal(|ui| {
                        for x in b.iter_mut() {
                            ui.add(DragValue::new(x).speed(speed));
                        }
                    });
                });
                if ui.small_button("×").clicked() {
                    new = Some(V3::Const(*a));
                }
            }
        }
        if let Some(n) = new {
            *v = n;
        }
    });
}

fn combo(ui: &mut Ui, id: &str, v: &mut String, options: &[&str]) {
    egui::ComboBox::from_id_salt(id).selected_text(v.clone()).width(92.0).show_ui(ui, |ui| {
        for o in options {
            ui.selectable_value(v, o.to_string(), *o);
        }
    });
}

/// A color swatch for a constant color; an animated one shows its first color and can be frozen.
fn hue_ui(ui: &mut Ui, h: &mut scene::Hue) {
    match h {
        scene::Hue::Const(s) => color_hex(ui, s),
        other => {
            let first = other.first().to_string();
            if ui.small_button(RichText::new("◆").color(TUNGSTEN)).on_hover_text(format!("Animated from {first}. Click to hold it")).clicked() {
                *other = scene::Hue::Const(first);
            }
        }
    }
}

fn opt_color(ui: &mut Ui, v: &mut Option<String>, fallback: &str) {
    let mut s = v.clone().unwrap_or_else(|| fallback.into());
    let before = s.clone();
    color_hex(ui, &mut s);
    if s != before {
        *v = Some(s);
    }
}

fn color_hex(ui: &mut Ui, s: &mut String) {
    let c = scene::color(s);
    let mut c32 = Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8);
    if ui.color_edit_button_srgba(&mut c32).changed() {
        *s = format!("#{:02x}{:02x}{:02x}", c32.r(), c32.g(), c32.b());
    }
}

fn file_row(ui: &mut Ui, label: &str, v: &mut Option<String>, exts: &[&str]) {
    ui.horizontal(|ui| {
        ui.add_sized([62.0, 18.0], egui::Label::new(label));
        let name = v.as_deref().map(|p| std::path::Path::new(p).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default());
        let missing = v.as_deref().is_some_and(|p| !scene::expand(p).exists());
        let text = name.clone().unwrap_or("—".into());
        ui.label(if missing { RichText::new(text).color(Color32::LIGHT_RED) } else { RichText::new(text).weak() }).on_hover_text(v.clone().unwrap_or_default());
        if ui.small_button("Choose…").clicked() {
            if let Some(p) = rfd::FileDialog::new().add_filter(label, exts).set_directory(scene::workdir("captures")).pick_file() {
                *v = Some(p.display().to_string());
            }
        }
        if v.is_some() && ui.small_button("×").clicked() {
            *v = None;
        }
    });
}
