use crate::scene::{self, Overlay};
use ab_glyph::{Font, FontVec, PxScale, ScaleFont, VariableFont, point};
use image::{Rgba, RgbaImage, imageops};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

pub type R<T> = Result<T, String>;

pub fn is_video(p: &str) -> bool {
    let ext = Path::new(p).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    matches!(ext.as_str(), "mp4" | "mov" | "m4v" | "webm" | "gif" | "mkv")
}

pub fn load_image(path: &str, max_dim: u32) -> R<RgbaImage> {
    let img = image::open(scene::expand(path)).map_err(|e| format!("{path}: {e}"))?.to_rgba8();
    Ok(fit(img, max_dim))
}

fn fit(img: RgbaImage, max_dim: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w.max(h) <= max_dim {
        return img;
    }
    let k = max_dim as f32 / w.max(h) as f32;
    imageops::resize(&img, ((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1), imageops::FilterType::Lanczos3)
}

pub fn mip_count(w: u32, h: u32) -> u32 {
    32 - w.max(h).max(1).leading_zeros()
}

/// Full mip chain, level 0 first.
pub fn mips(img: &RgbaImage) -> Vec<RgbaImage> {
    let mut out = vec![img.clone()];
    while out.len() < mip_count(img.width(), img.height()) as usize {
        let p = out.last().unwrap();
        out.push(imageops::resize(p, (p.width() / 2).max(1), (p.height() / 2).max(1), imageops::FilterType::Triangle));
    }
    out
}

// ---------------------------------------------------------------- text & overlays

pub const DEFAULT_FONT: &str = "/System/Library/Fonts/SFNS.ttf";

/// Word boxes of a text image: [x0, y0, x1, y1, line] in pixels.
pub type Words = Vec<[f32; 5]>;

/// Rasterize a text or image overlay as premultiplied sRGB RGBA at its final pixel size, with its word boxes.
pub fn overlay_image(o: &Overlay, frame_w: f32) -> R<(RgbaImage, Words)> {
    if let Some(img) = &o.image {
        let src = load_image(img, 4096)?;
        let w = (o.width * frame_w).max(1.0);
        let h = (src.height() as f32 * w / src.width() as f32).max(1.0);
        let mut out = imageops::resize(&src, w as u32, h as u32, imageops::FilterType::Lanczos3);
        for p in out.pixels_mut() {
            let a = p[3] as f32 / 255.0;
            *p = Rgba([(p[0] as f32 * a) as u8, (p[1] as f32 * a) as u8, (p[2] as f32 * a) as u8, p[3]]);
        }
        return Ok((out, vec![]));
    }
    let text = o.text.as_deref().unwrap_or("");
    text_image(text, o, o.size * frame_w / 1080.0, o.width * frame_w)
}

pub fn text_image(text: &str, o: &Overlay, px: f32, max_w: f32) -> R<(RgbaImage, Words)> {
    let path = o.font.as_deref().map(scene::expand).unwrap_or_else(|| DEFAULT_FONT.into());
    let data = std::fs::read(&path).map_err(|e| format!("font {}: {e}", path.display()))?;
    let mut font = FontVec::try_from_vec_and_index(data, 0).map_err(|e| format!("font: {e}"))?;
    font.set_variation(b"wght", o.weight);
    font.set_variation(b"opsz", (px * 0.75).clamp(17.0, 96.0));
    let sf = font.as_scaled(PxScale::from(px));
    let track = o.tracking * px;
    let measure = |s: &str| {
        let (mut w, mut prev) = (0.0, None);
        for c in s.chars() {
            let id = sf.glyph_id(c);
            if let Some(p) = prev {
                w += sf.kern(p, id);
            }
            w += sf.h_advance(id) + track;
            prev = Some(id);
        }
        (w - track).max(0.0)
    };
    let mut lines = vec![];
    for para in text.split('\n') {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if measure(&cand) > max_w && !cur.is_empty() {
                lines.push(std::mem::replace(&mut cur, word.to_string()));
            } else {
                cur = cand;
            }
        }
        lines.push(cur);
    }
    let lh = px * o.line_height;
    let pad = (px * 0.25).ceil();
    let tw = lines.iter().map(|l| measure(l)).fold(1.0, f32::max);
    let iw = (tw + 2.0 * pad).ceil() as usize;
    let ih = ((lines.len() as f32 - 1.0) * lh + sf.ascent() - sf.descent() + 2.0 * pad).ceil() as usize;
    let mut alpha = vec![0f32; iw * ih];
    let mut words: Words = vec![];
    let m = px * 0.1;
    for (i, line) in lines.iter().enumerate() {
        let lw = measure(line);
        let mut x = pad
            + match o.align.as_str() {
                "left" => 0.0,
                "right" => tw - lw,
                _ => (tw - lw) / 2.0,
            };
        let y = pad + sf.ascent() + i as f32 * lh;
        let (top, bottom) = ((y - sf.ascent() - m).max(0.0), (y - sf.descent() + m).min(ih as f32));
        let mut prev = None;
        let mut start: Option<f32> = None;
        for c in line.chars() {
            if c == ' ' {
                if let Some(x0) = start.take() {
                    words.push([(x0 - m).max(0.0), top, (x + m).min(iw as f32), bottom, i as f32]);
                }
            } else if start.is_none() {
                start = Some(x);
            }
            let id = sf.glyph_id(c);
            if let Some(p) = prev {
                x += sf.kern(p, id);
            }
            if let Some(og) = font.outline_glyph(id.with_scale_and_position(PxScale::from(px), point(x, y))) {
                let b = og.px_bounds();
                og.draw(|gx, gy, cov| {
                    let (px_, py) = (b.min.x as i64 + gx as i64, b.min.y as i64 + gy as i64);
                    if px_ >= 0 && py >= 0 && (px_ as usize) < iw && (py as usize) < ih {
                        let a = &mut alpha[py as usize * iw + px_ as usize];
                        *a = (*a + cov).min(1.0);
                    }
                });
            }
            x += sf.h_advance(id) + track;
            prev = Some(id);
        }
        if let Some(x0) = start {
            words.push([(x0 - m).max(0.0), top, (x + m).min(iw as f32), bottom, i as f32]);
        }
    }
    let [r, g, b] = scene::color(&o.color);
    let img = RgbaImage::from_fn(iw as u32, ih as u32, |x, y| {
        let a = alpha[y as usize * iw + x as usize];
        Rgba([(r * a * 255.0) as u8, (g * a * 255.0) as u8, (b * a * 255.0) as u8, (a * 255.0) as u8])
    });
    Ok((img, words))
}

// ---------------------------------------------------------------- ffmpeg video in / out

fn probe(path: &Path) -> R<(u32, u32, f32)> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height:format=duration", "-of", "default=nw=1"])
        .arg(path)
        .output()
        .map_err(|e| format!("ffprobe: {e} (brew install ffmpeg)"))?;
    let s = String::from_utf8_lossy(&out.stdout);
    let get = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).and_then(|v| v.trim().parse::<f32>().ok());
    match (get("width="), get("height=")) {
        (Some(w), Some(h)) => Ok((w as u32, h as u32, get("duration=").unwrap_or(0.0))),
        _ => Err(format!("{}: not a readable video", path.display())),
    }
}

/// Sequential RGBA frame reader over an ffmpeg pipe; restarts with a seek on random access.
pub struct VideoDecoder {
    path: PathBuf,
    pub w: u32,
    pub h: u32,
    fps: f32,
    duration: f32,
    child: Option<Child>,
    next: u64,
    pub buf: Vec<u8>,
}

impl VideoDecoder {
    pub fn open(path: &str, fps: f32, max_w: u32) -> R<Self> {
        let path = scene::expand(path);
        let (w0, h0, duration) = probe(&path)?;
        let w = w0.min(max_w) & !1;
        let h = ((h0 as f32 * w as f32 / w0 as f32) as u32).max(2) & !1;
        Ok(Self { path, w, h, fps, duration, child: None, next: 0, buf: vec![0; (w * h * 4) as usize] })
    }

    fn spawn(&mut self, frame: u64) -> R<()> {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        let mut ss = frame as f32 / self.fps;
        if self.duration > 0.0 {
            ss %= self.duration;
        }
        let child = Command::new("ffmpeg")
            .args(["-v", "error", "-stream_loop", "-1", "-ss", &format!("{ss:.3}"), "-i"])
            .arg(&self.path)
            .args(["-vf", &format!("fps={},scale={}:{}:flags=lanczos", self.fps, self.w, self.h)])
            .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("ffmpeg: {e}"))?;
        self.child = Some(child);
        self.next = frame;
        Ok(())
    }

    /// RGBA bytes of frame `idx` (frames counted at the scene fps from the start of the clip).
    pub fn frame(&mut self, idx: u64) -> R<&[u8]> {
        if idx + 1 == self.next {
            return Ok(&self.buf);
        }
        if self.child.is_none() || idx < self.next || idx > self.next + 120 {
            self.spawn(idx)?;
        }
        let out = self.child.as_mut().and_then(|c| c.stdout.as_mut()).ok_or("ffmpeg not running")?;
        while self.next <= idx {
            out.read_exact(&mut self.buf).map_err(|e| format!("video decode: {e}"))?;
            self.next += 1;
        }
        Ok(&self.buf)
    }
}

impl Drop for VideoDecoder {
    fn drop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

pub struct Encoder {
    child: Child,
    stdin: Option<ChildStdin>,
}

impl Encoder {
    /// H.264 mp4 tuned for Instagram (bt709, yuv420p, faststart). Optional music track, faded out.
    pub fn new(out: &Path, w: u32, h: u32, fps: u32, audio: Option<&str>, duration: f32) -> R<Self> {
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}"), "-r", &fps.to_string(), "-i", "-"]);
        if let Some(a) = audio {
            cmd.args(["-stream_loop", "-1", "-i"]).arg(scene::expand(a));
            let st = (duration - 1.5).max(0.0);
            cmd.args(["-map", "0:v", "-map", "1:a", "-c:a", "aac", "-b:a", "256k"]);
            cmd.args(["-af", &format!("afade=t=in:st=0:d=0.3,afade=t=out:st={st:.2}:d=1.5")]);
        }
        cmd.args(["-t", &format!("{duration:.3}")]);
        cmd.args(["-vf", "scale=out_color_matrix=bt709:out_range=tv", "-c:v", "libx264", "-preset", "medium", "-crf", "18"]);
        cmd.args(["-profile:v", "high", "-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709"]);
        cmd.args(["-color_trc", "bt709", "-movflags", "+faststart"]).arg(out);
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("ffmpeg: {e} (brew install ffmpeg)"))?;
        let stdin = child.stdin.take();
        Ok(Self { child, stdin })
    }

    pub fn frame(&mut self, rgba: &[u8]) -> R<()> {
        self.stdin.as_mut().ok_or("encoder closed")?.write_all(rgba).map_err(|e| format!("ffmpeg write: {e}"))
    }

    pub fn finish(mut self) -> R<()> {
        drop(self.stdin.take());
        let out = self.child.wait_with_output().map_err(|e| e.to_string())?;
        if out.status.success() { Ok(()) } else { Err(format!("ffmpeg failed: {}", String::from_utf8_lossy(&out.stderr))) }
    }
}

// ---------------------------------------------------------------- capture

pub fn stamp(prefix: &str, ext: &str) -> PathBuf {
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let slug: String = prefix.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    scene::workdir("captures").join(format!("{}-{ts}.{ext}", slug.trim_matches('-')))
}

/// Screenshot (seconds = 0) or screen recording of the booted iOS Simulator.
pub fn capture_simulator(seconds: f32) -> R<PathBuf> {
    if seconds <= 0.0 {
        let out = stamp("simulator", "png");
        let ok = Command::new("xcrun").args(["simctl", "io", "booted", "screenshot"]).arg(&out).stdout(Stdio::null()).stderr(Stdio::null()).status().map_err(|e| e.to_string())?;
        return if ok.success() { Ok(out) } else { Err("no booted simulator".into()) };
    }
    let out = stamp("simulator", "mov");
    let mut child = Command::new("xcrun").args(["simctl", "io", "booted", "recordVideo", "--codec=h264", "--force"]).arg(&out).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    std::thread::sleep(std::time::Duration::from_secs_f32(seconds.min(60.0) + 0.5));
    let _ = Command::new("kill").args(["-INT", &child.id().to_string()]).status();
    let _ = child.wait();
    if out.exists() { Ok(out) } else { Err("recording failed (is a simulator booted?)".into()) }
}

fn fill_rrect(img: &mut RgbaImage, c: [f32; 2], half: [f32; 2], r: f32, col: [u8; 3], hole: bool) {
    let (x0, x1) = ((c[0] - half[0] - 2.0).max(0.0) as u32, (c[0] + half[0] + 2.0) as u32);
    let (y0, y1) = ((c[1] - half[1] - 2.0).max(0.0) as u32, (c[1] + half[1] + 2.0) as u32);
    for y in y0..y1.min(img.height()) {
        for x in x0..x1.min(img.width()) {
            let q = [(x as f32 + 0.5 - c[0]).abs() - half[0] + r, (y as f32 + 0.5 - c[1]).abs() - half[1] + r];
            let d = (q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0) - r).min(9.0);
            let a = if hole { (0.5 - (d.abs() - 1.6)).clamp(0.0, 1.0) } else { (0.5 - d).clamp(0.0, 1.0) };
            let p = img.get_pixel_mut(x, y);
            for i in 0..3 {
                p[i] = (p[i] as f32 * (1.0 - a) + col[i] as f32 * a) as u8;
            }
        }
    }
}

/// Average color of an image's second pixel row.
pub fn top_color(img: &RgbaImage) -> [u8; 3] {
    let w = img.width();
    let mut acc = [0f32; 3];
    for x in 0..w {
        for i in 0..3 {
            acc[i] += img.get_pixel(x, 1.min(img.height() - 1))[i] as f32 / w as f32;
        }
    }
    acc.map(|v| v as u8)
}

/// Stack `strip` on top of `img`.
pub fn add_strip(img: &RgbaImage, strip: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(img.width(), img.height() + strip.height());
    imageops::overlay(&mut out, strip, 0, 0);
    imageops::overlay(&mut out, img, 0, strip.height() as i64);
    out
}

/// iOS status bar (9:41, signal, battery) for a w-px wide screen, sized for the Dynamic Island.
pub fn status_strip(w: u32, bg: [u8; 3]) -> RgbaImage {
    let k = w as f32 / 1206.0;
    let dark = (0.299 * bg[0] as f32 + 0.587 * bg[1] as f32 + 0.114 * bg[2] as f32) < 140.0;
    let fg: [u8; 3] = if dark { [255; 3] } else { [0; 3] };
    let mut out = RgbaImage::from_pixel(w, (162.0 * k).round() as u32, Rgba([bg[0], bg[1], bg[2], 255]));
    let o = Overlay { color: format!("#{:02x}{:02x}{:02x}", fg[0], fg[1], fg[2]), weight: 590.0, tracking: 0.0, ..Default::default() };
    if let Ok((t, _)) = text_image("9:41", &o, 52.0 * k, 1e4) {
        let mut tt = RgbaImage::from_pixel(t.width(), t.height(), Rgba([bg[0], bg[1], bg[2], 255]));
        for (d, s) in tt.pixels_mut().zip(t.pixels()) {
            let a = s[3] as f32 / 255.0;
            for i in 0..3 {
                d[i] = (s[i] as f32 + d[i] as f32 * (1.0 - a)) as u8;
            }
        }
        imageops::overlay(&mut out, &tt, (0.2 * w as f32 - t.width() as f32 / 2.0) as i64, (92.0 * k - t.height() as f32 / 2.0) as i64);
    }
    let cy = 92.0 * k;
    let bx = 0.86 * w as f32;
    for (i, hgt) in [12.0f32, 18.0, 25.0, 33.0].iter().enumerate() {
        let x = bx - 150.0 * k + i as f32 * 15.0 * k;
        fill_rrect(&mut out, [x, cy + 16.5 * k - hgt * k / 2.0], [4.5 * k, hgt * k / 2.0], 2.0 * k, fg, false);
    }
    fill_rrect(&mut out, [bx, cy], [40.0 * k, 19.0 * k], 12.0 * k, fg, true);
    fill_rrect(&mut out, [bx - 4.0 * k, cy], [32.0 * k, 13.0 * k], 7.0 * k, fg, false);
    fill_rrect(&mut out, [bx + 44.0 * k, cy], [3.0 * k, 6.5 * k], 2.5 * k, fg, false);
    out
}
