//! MCP server over stdio (JSON-RPC 2.0, one message per line). stdout carries protocol only.

use crate::render::Renderer;
use crate::scene::{self, Scene};
use crate::{browser, check, export, media};
use base64::Engine;
use image::RgbaImage;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const GUIDE: &str = include_str!("../GUIDE.md");

pub const TEMPLATES: [(&str, &str, &str); 7] = [
    ("keynote", "Apple-style product ad, ~16 s at 96 bpm: lights come up as the camera reveals the phone from behind in front of a lit lens, whip to the app in use (record_url) with a zoom into the UI, dissolve to two phones under stage beams with a rack focus, zoom to a spiral with the app's name huge behind the phone, end card over the logo. 9:16.", include_str!("../templates/keynote.json")),
    ("hero_orbit", "One phone settling into place as the camera orbits, over a drifting aurora; headline and a supporting line. 5 s, 9:16.", include_str!("../templates/hero_orbit.json")),
    ("scroll_reveal", "Light studio: a phone tilts up while its scrolling recording (record_url) plays and three captions change. 7 s, 9:16.", include_str!("../templates/scroll_reveal.json")),
    ("duo_tilt", "Two phones rising and dropping into place among warm orbs, different screens. 5 s, 4:5 feed post.", include_str!("../templates/duo_tilt.json")),
    ("laptop_open", "MacBook lid opens under stage beams while the camera pushes in on a web app (capture_url desktop). 5.5 s, 16:9.", include_str!("../templates/laptop_open.json")),
    ("spin_reveal", "Phone spins a full turn under a neon arch, then a flash cut and a title spelled out letter by letter. 6 s, 9:16.", include_str!("../templates/spin_reveal.json")),
    ("promo_reel", "Fast social ad at 120 bpm with sound design: the phone rises into a hook, whip to the app in use with a zoom, whip to two phones with a rack focus, zoom to an end card over the logo. 12 s, 9:16.", include_str!("../templates/promo_reel.json")),
];

fn tools() -> Value {
    let scene_prop = json!({ "type": "object", "description": "Scene JSON (see the `guide` tool). Start from `list_templates`." });
    let steps = json!({ "type": "array", "items": { "type": "object" }, "description": "Interaction steps: {wait:ms} {scroll:px|\"bottom\", duration:ms} {scroll_by:px, duration} {click:\"css selector, visible text or aria-label\", after:ms} {type:\"css\", text:\"…\"} {eval:\"js\"}" });
    let device = json!({ "type": "string", "enum": ["phone", "tablet", "desktop"], "default": "phone" });
    json!([
        { "name": "guide", "description": "Read first. Scene format reference, coordinate system and art direction for premium Instagram mockup videos.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "list_templates", "description": "Ready-made aesthetic scenes (JSON) to adapt: replace the `screen` paths with your captures.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "capture_url", "description": "Screenshot a live web app in a real headless Chrome (waits for intro animations). Phone = iPhone 17 Pro 1206x2622 with iOS status bar. Optional steps run before the shot (e.g. tap a button). full_page=true captures the whole page for scroll animations.",
          "inputSchema": { "type": "object", "required": ["url"], "properties": { "url": { "type": "string" }, "device": device, "steps": steps, "wait_ms": { "type": "integer", "default": 4000 }, "full_page": { "type": "boolean", "default": false } } } },
        { "name": "record_url", "description": "Record a real interaction with a live web app as a frame-perfect 60 fps mp4 (the page runs on a virtual clock, one exact frame per screenshot): scrolls, taps with touch indicators, typing and the app's own animations come out perfectly fluid. Use the mp4 as a device `screen` to show the app in use.",
          "inputSchema": { "type": "object", "required": ["url", "steps"], "properties": { "url": { "type": "string" }, "device": device, "setup": { "type": "array", "items": { "type": "object" }, "description": "Steps run before recording starts (e.g. jump to a section)." }, "steps": steps, "wait_ms": { "type": "integer", "default": 4000 } } } },
        { "name": "capture_simulator", "description": "Screenshot (seconds=0) or screen recording of the booted iOS Simulator, for native apps.",
          "inputSchema": { "type": "object", "properties": { "seconds": { "type": "number", "default": 0 } } } },
        { "name": "capture_mac_app", "description": "Screenshot (seconds=0) or record the main window of a Mac app that is open on screen, for a MacBook `screen`. Use it to show desktop apps. macOS asks once for Screen Recording permission.",
          "inputSchema": { "type": "object", "required": ["app"], "properties": { "app": { "type": "string", "description": "App name as in the Dock, e.g. \"Figma\"" }, "seconds": { "type": "number", "default": 0 } } } },
        { "name": "render_image", "description": "Render one frame of a scene to PNG and return it so you can check the look. Use it to iterate before rendering video.",
          "inputSchema": { "type": "object", "required": ["scene"], "properties": { "scene": scene_prop, "time": { "type": "number", "description": "Seconds into the scene (default: middle)" }, "output": { "type": "string" } } } },
        { "name": "storyboard", "description": "The whole film on one image: a row per shot (start, middle, end) labelled with its timing, transition and moves. Use it to judge the edit and pacing before render_video.",
          "inputSchema": { "type": "object", "required": ["scene"], "properties": { "scene": scene_prop, "output": { "type": "string" } } } },
        { "name": "render_video", "description": "Render the scene to an Instagram-ready H.264 mp4 on a background thread. Short renders come back in this call; longer ones return a job id for render_status. draft=true renders fast (30 fps, one sample, no motion blur). An `output` ending in .gif or .webp makes a looping GIF or animated WebP (for a README, Dribbble or chat).",
          "inputSchema": { "type": "object", "required": ["scene"], "properties": { "scene": scene_prop, "output": { "type": "string" }, "draft": { "type": "boolean", "default": false },
            "formats": { "type": "array", "items": { "type": "string" }, "description": "Also render these sizes from the same scene: story, post, square, landscape, 4k. Titles keep their size relative to the frame." },
            "versions": { "type": "array", "items": { "type": "number" }, "description": "Cut-downs in seconds (e.g. [6, 15]): keeps the opening and the end card." } } } },
        { "name": "check", "description": "Review a scene before rendering, like a director at the monitor: devices cut by the frame, a screen too small to read, titles over a device, under Instagram's bars or without enough contrast. Call it after render_image and before render_video. With `fix: true` it repairs what it can (camera distance, title position, size and color), reviews again and returns the fixed scene.",
          "inputSchema": { "type": "object", "required": ["scene"], "properties": { "scene": scene_prop, "fix": { "type": "boolean" } } } },
        { "name": "brand", "description": "Read or save the brand kit that list_templates fills in: name, url, tagline, logo (png path), colors {base, accent, accent2, accent3, text}, font (path), lut (.cube), music (audio path). Pass `kit` to save it; call without arguments to read it.",
          "inputSchema": { "type": "object", "properties": { "kit": { "type": "object" } } } },
        { "name": "render_status", "description": "Wait for a render_video job (up to ~45 s per call). Returns the mp4 path and a contact sheet when done, or the progress so far.",
          "inputSchema": { "type": "object", "required": ["job"], "properties": { "job": { "type": "integer" } } } },
        { "name": "open_in_app", "description": "Open the scene in the Fresnel Mac app for manual fine-tuning (live preview, timeline, export). The app follows later edits made through this server.",
          "inputSchema": { "type": "object", "required": ["scene"], "properties": { "scene": scene_prop } } }
    ])
}

fn jpeg_b64(img: &RgbaImage, max: u32) -> String {
    let img = if img.width().max(img.height()) > max {
        let k = max as f32 / img.width().max(img.height()) as f32;
        image::imageops::resize(img, (img.width() as f32 * k) as u32, (img.height() as f32 * k) as u32, image::imageops::FilterType::Triangle)
    } else {
        img.clone()
    };
    let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
    let mut buf = vec![];
    let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 85).encode_image(&rgb);
    base64::engine::general_purpose::STANDARD.encode(buf)
}

fn text(s: impl Into<String>) -> Value {
    json!({ "type": "text", "text": s.into() })
}

fn image_content(img: &RgbaImage, max: u32) -> Value {
    json!({ "type": "image", "data": jpeg_b64(img, max), "mimeType": "image/jpeg" })
}

fn stamp() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

fn output(args: &Value, ext: &str) -> PathBuf {
    match args["output"].as_str() {
        Some(p) => {
            let p = scene::expand(p);
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            if matches!(p.extension().and_then(|e| e.to_str()), Some("gif" | "webp")) { p } else { p.with_extension(ext) }
        }
        None => scene::workdir("renders").join(format!("fresnel-{}.{ext}", stamp())),
    }
}

fn parse_scene(args: &Value) -> Result<Scene, String> {
    let mut s: Scene = serde_json::from_value(args["scene"].clone()).map_err(|e| format!("invalid scene: {e}. Call `guide` for the format."))?;
    if let Some(e) = export::prepare(&mut s) {
        return Err(format!("sync: {e}"));
    }
    if s.shots.is_empty() {
        return Err("scene needs at least one shot".into());
    }
    // the app watches this file, so AI edits land in the open editor
    let _ = std::fs::write(scene::workdir("").join("current.json"), serde_json::to_string_pretty(&s).unwrap_or_default());
    Ok(s)
}

fn brand_kit() -> Option<Value> {
    std::fs::read_to_string(scene::workdir("").join("brand.json")).ok().and_then(|t| serde_json::from_str(&t).ok())
}

/// Fills a template with the brand kit: its colors replace the neutral palette, its logo, url, tagline,
/// font, LUT and music go where the template expects them.
fn apply_brand(template: &str, kit: Option<&Value>) -> String {
    let Some(k) = kit else { return template.to_string() };
    let c = |name: &str| k["colors"][name].as_str().map(String::from);
    let mut t = template.to_string();
    for (from, key) in [("#e6e8f0", "accent"), ("#4f5fd6", "accent"), ("#9fb4ff", "accent2"), ("#8890a8", "accent2"), ("#1c1e26", "accent3"), ("#14183a", "accent3"), ("#f5f5f7", "text")] {
        if let Some(v) = c(key) {
            t = t.replace(from, &v);
        }
    }
    if let Some(v) = c("base") {
        t = t.replace("\"#000000\"", &format!("\"{v}\""));
    }
    for (from, key) in [("LOGO_PNG", "logo"), ("yourapp.com", "url"), ("The promise in one line", "tagline"), ("Your App", "name")] {
        if let Some(v) = k[key].as_str() {
            t = t.replace(from, v);
        }
    }
    let Ok(mut s) = serde_json::from_str::<Value>(&t) else { return t };
    if let Some(font) = k["font"].as_str() {
        for shot in s["shots"].as_array_mut().into_iter().flatten() {
            for o in shot["overlays"].as_array_mut().into_iter().flatten() {
                o["font"] = json!(font);
            }
        }
    }
    if let Some(lut) = k["lut"].as_str() {
        s["effects"]["lut"] = json!(lut);
    }
    if let Some(m) = k["music"].as_str() {
        s["audio"] = json!(m);
        s["sync"] = json!(true);
        s["sfx"] = json!(true);
    }
    serde_json::to_string_pretty(&s).unwrap_or(t)
}

fn warnings(r: &mut Renderer) -> Vec<Value> {
    r.errors.drain(..).map(|e| text(format!("warning: {e}"))).collect()
}

/// A video render running on its own thread: progress 0..1, then the result.
type Job = Arc<Mutex<(f32, Option<Result<Vec<Value>, String>>)>>;

struct Server {
    renderer: Option<Renderer>,
    jobs: Vec<Job>,
}

impl Server {
    fn gpu(&mut self) -> Result<&mut Renderer, String> {
        if self.renderer.is_none() {
            self.renderer = Some(Renderer::headless()?);
        }
        let r = self.renderer.as_mut().unwrap();
        r.clear_cache();
        Ok(r)
    }

    /// Wait up to `secs` for job `id`; returns its result, or one text line with its progress.
    fn status(&mut self, id: usize, secs: f32, progress: &mut dyn FnMut(f32)) -> Result<Vec<Value>, String> {
        let job = self.jobs.get(id).ok_or("unknown job")?.clone();
        let t0 = std::time::Instant::now();
        loop {
            let (p, done) = {
                let g = job.lock().unwrap();
                (g.0, g.1.clone())
            };
            if let Some(r) = done {
                return r;
            }
            progress(p);
            if t0.elapsed().as_secs_f32() > secs {
                return Ok(vec![text(format!("Job {id}: {:.0}% rendered. Call render_status again.", p * 100.0))]);
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }

    fn call(&mut self, name: &str, args: &Value, progress: &mut dyn FnMut(f32)) -> Result<Vec<Value>, String> {
        let steps = args.get("steps").cloned().unwrap_or(json!([]));
        let device = args["device"].as_str().unwrap_or("phone");
        let wait = args["wait_ms"].as_u64().unwrap_or(4000).min(30000) as u32;
        match name {
            "guide" => Ok(vec![text(GUIDE)]),
            "list_templates" => {
                let kit = brand_kit();
                Ok(TEMPLATES.iter().map(|(n, d, j)| text(format!("## {n}\n{d}\n```json\n{}\n```", apply_brand(j, kit.as_ref())))).collect())
            }
            "check" => {
                let sc = parse_scene(args)?;
                let r = self.gpu()?;
                if args["fix"].as_bool().unwrap_or(false) {
                    let (fixed, done, left) = check::fix(r, &sc);
                    let mut msg = if done.is_empty() { "Nothing to fix automatically.".to_string() } else { format!("Fixed:\n- {}", done.join("\n- ")) };
                    if !left.is_empty() {
                        msg += &format!("\n\nStill to fix by hand:\n- {}", left.join("\n- "));
                    }
                    let _ = std::fs::write(scene::workdir("").join("current.json"), serde_json::to_string_pretty(&fixed).unwrap_or_default());
                    return Ok(vec![text(format!("{msg}\n\nFixed scene:\n```json\n{}\n```", serde_json::to_string(&fixed).unwrap_or_default()))]);
                }
                let found = check::check(r, &sc);
                Ok(vec![text(if found.is_empty() { "No problems found. Ready to render.".to_string() } else { format!("{} things to fix:\n- {}", found.len(), found.join("\n- ")) })])
            }
            "brand" => {
                let path = scene::workdir("").join("brand.json");
                if let Some(kit) = args.get("kit").filter(|k| k.is_object()) {
                    std::fs::write(&path, serde_json::to_string_pretty(kit).unwrap_or_default()).map_err(|e| e.to_string())?;
                }
                Ok(vec![text(match brand_kit() {
                    Some(k) => format!("Brand kit ({}):\n{}", path.display(), serde_json::to_string_pretty(&k).unwrap_or_default()),
                    None => "No brand kit yet. Pass `kit` to save one.".into(),
                })])
            }
            "capture_url" => {
                let url = args["url"].as_str().ok_or("url is required")?;
                let p = browser::capture_url(url, device, &steps, wait, args["full_page"].as_bool().unwrap_or(false))?;
                let img = image::open(&p).map_err(|e| e.to_string())?.to_rgba8();
                Ok(vec![text(format!("{} ({}x{})", p.display(), img.width(), img.height())), image_content(&img, 900)])
            }
            "record_url" => {
                let url = args["url"].as_str().ok_or("url is required")?;
                let p = browser::record_url(url, device, &args.get("setup").cloned().unwrap_or(json!([])), &steps, wait)?;
                Ok(vec![text(format!("{} — use it as a device `screen`.", p.display()))])
            }
            "capture_mac_app" => {
                let app = args["app"].as_str().ok_or("app is required")?;
                let p = media::capture_mac_app(app, args["seconds"].as_f64().unwrap_or(0.0) as f32)?;
                Ok(vec![text(format!("{} — use it as a MacBook `screen`.", p.display()))])
            }
            "capture_simulator" => {
                let p = media::capture_simulator(args["seconds"].as_f64().unwrap_or(0.0) as f32)?;
                Ok(vec![text(p.display().to_string())])
            }
            "render_image" => {
                let sc = parse_scene(args)?;
                let t = args["time"].as_f64().map(|t| t as f32).unwrap_or(sc.duration() * 0.5);
                let out = output(args, "png");
                let r = self.gpu()?;
                let img = export::render_png(r, &sc, t, &out)?;
                let mut c = vec![text(out.display().to_string()), image_content(&img, 1100)];
                c.extend(warnings(r));
                Ok(c)
            }
            "storyboard" => {
                let sc = parse_scene(args)?;
                let out = output(args, "png");
                let r = self.gpu()?;
                let img = export::storyboard(r, &sc)?;
                img.save(&out).map_err(|e| e.to_string())?;
                Ok(vec![text(out.display().to_string()), image_content(&img, 1400)])
            }
            "render_video" => {
                let mut sc = parse_scene(args)?;
                if args["draft"].as_bool().unwrap_or(false) {
                    sc.fps = 30;
                    sc.quality = 1;
                }
                let out = output(args, if sc.codec.starts_with("prores") { "mov" } else { "mp4" });
                let formats: Vec<String> = args["formats"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).filter(|v: &Vec<String>| !v.is_empty()).unwrap_or_else(|| vec![sc.size.clone()]);
                let versions: Vec<Option<f32>> = args["versions"].as_array().map(|a| a.iter().filter_map(|v| v.as_f64()).map(|v| Some(v as f32)).collect()).filter(|v: &Vec<Option<f32>>| !v.is_empty()).unwrap_or(vec![None]);
                let job: Job = Arc::new(Mutex::new((0.0, None)));
                let (j, sc2, out2) = (job.clone(), sc.clone(), out.clone());
                std::thread::spawn(move || {
                    let res = (|| -> Result<Vec<Value>, String> {
                        let mut r = Renderer::headless()?;
                        let jj = j.clone();
                        let total = (formats.len() * versions.len()) as f32;
                        let many = total > 1.0;
                        let mut c = vec![];
                        let mut k = 0.0;
                        for f in &formats {
                            for v in &versions {
                                let mut s = export::reframe(&sc2, f);
                                if let Some(secs) = v {
                                    s = export::cutdown(&s, *secs);
                                }
                                let o = if many {
                                    let stem = out2.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                                    let ext = out2.extension().map(|x| x.to_string_lossy().to_string()).unwrap_or("mp4".into());
                                    out2.with_file_name(format!("{stem}-{f}{}.{ext}", v.map(|x| format!("-{x}s")).unwrap_or_default()))
                                } else {
                                    out2.clone()
                                };
                                let base = k;
                                let sheet = export::render_video(&mut r, &s, &o, &mut |p| jj.lock().unwrap().0 = (base + p) / total)?;
                                let _ = std::fs::write(o.with_extension("json"), serde_json::to_string_pretty(&s).unwrap_or_default());
                                c.push(text(format!("{} ({:.1}s, {}x{} @ {} fps)", o.display(), s.duration(), s.dims().0, s.dims().1, s.fps)));
                                if k == 0.0 {
                                    c.push(image_content(&sheet, 1400));
                                }
                                k += 1.0;
                            }
                        }
                        c.extend(warnings(&mut r));
                        Ok(c)
                    })();
                    j.lock().unwrap().1 = Some(res);
                });
                self.jobs.push(job);
                let (ss, k, _) = export::sampling(&sc, true);
                let est = sc.duration() * sc.fps as f32 * k as f32 * (ss * ss) as f32 * 0.02 + 2.0;
                let id = self.jobs.len() - 1;
                // wait a little: short renders come back in one call
                self.status(id, 40.0, progress).map(|mut c| {
                    if c.len() == 1 {
                        c[0] = text(format!("Rendering {} (about {:.0} s). Call render_status with job {id} to wait for it.", out.display(), est));
                    }
                    c
                })
            }
            "render_status" => {
                let id = args["job"].as_u64().ok_or("job is required")? as usize;
                self.status(id, 45.0, progress)
            }
            "open_in_app" => {
                parse_scene(args)?;
                open_app()?;
                Ok(vec![text("Opened in Fresnel. The app reloads whenever you render or open a new scene.")])
            }
            _ => Err(format!("unknown tool {name}")),
        }
    }
}

/// Launch the editor on ~/Movies/Fresnel/current.json unless it is already running.
pub fn open_app() -> Result<(), String> {
    let pidf = scene::workdir("").join(".gui.pid");
    if let Some(pid) = std::fs::read_to_string(&pidf).ok().and_then(|s| s.trim().parse::<i32>().ok()) {
        if unsafe { libc::kill(pid, 0) } == 0 {
            return Ok(());
        }
    }
    let file = scene::workdir("").join("current.json");
    for app in ["/Applications/Fresnel.app", &format!("{}/Applications/Fresnel.app", scene::home().display())] {
        if std::path::Path::new(app).exists() {
            std::process::Command::new("open").arg("-a").arg(app).arg("--args").arg(&file).status().map_err(|e| e.to_string())?;
            return Ok(());
        }
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    use std::os::unix::process::CommandExt;
    let mut cmd = std::process::Command::new(exe);
    cmd.arg(&file).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn send(out: &mut impl Write, v: &Value) {
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

pub fn serve() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    let mut srv = Server { renderer: None, jobs: vec![] };
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        let Some(id) = msg.get("id").cloned() else { continue };
        let params = &msg["params"];
        let reply = match msg["method"].as_str().unwrap_or("") {
            "initialize" => json!({
                "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "fresnel", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Fresnel renders premium 3D device mockups and promo videos of live apps. Call `guide` first, capture the app with `capture_url`/`record_url`, adapt a template from `list_templates`, preview with `render_image` and `storyboard`, run `check` with `fix: true`, then `render_video`."
            }),
            "ping" => json!({}),
            "tools/list" => json!({ "tools": tools() }),
            "tools/call" => {
                let token = params["_meta"]["progressToken"].clone();
                let mut stdout = std::io::stdout();
                let mut progress = |p: f32| {
                    if !token.is_null() {
                        send(&mut stdout, &json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": { "progressToken": token, "progress": p, "total": 1.0 } }));
                    }
                };
                match srv.call(params["name"].as_str().unwrap_or(""), &params["arguments"], &mut progress) {
                    Ok(content) => json!({ "content": content }),
                    Err(e) => json!({ "content": [text(e)], "isError": true }),
                }
            }
            m => {
                send(&mut out, &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("method not found: {m}") } }));
                continue;
            }
        };
        send(&mut out, &json!({ "jsonrpc": "2.0", "id": id, "result": reply }));
    }
}
