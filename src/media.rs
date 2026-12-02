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
    let letters = o.anim == "letters";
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
            if letters {
            } else if c == ' ' {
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
            if letters && c != ' ' {
                let adv = sf.h_advance(id);
                words.push([(x - m * 0.4).max(0.0), top, (x + adv + m * 0.4).min(iw as f32), bottom, i as f32]);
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
        if let (Some(x0), false) = (start, letters) {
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

/// Parses a .cube 3D LUT: (size, rgb triples with red changing fastest).
pub fn parse_cube(text: &str) -> R<(u32, Vec<f32>)> {
    let mut n = 0u32;
    let mut rgb = vec![];
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if let Some(v) = l.strip_prefix("LUT_3D_SIZE") {
            n = v.trim().parse().map_err(|_| "bad LUT_3D_SIZE")?;
            continue;
        }
        if l.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            continue; // TITLE, DOMAIN_MIN/MAX, LUT_1D_SIZE…
        }
        let v: Vec<f32> = l.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        if v.len() == 3 {
            rgb.extend(v);
        }
    }
    if n < 2 || rgb.len() != (n * n * n * 3) as usize {
        return Err(format!("expected a 3D LUT of {n}³ entries, found {}", rgb.len() / 3));
    }
    Ok((n, rgb))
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
        Self::with_codec(out, w, h, fps, audio, duration, "h264")
    }

    /// `codec`: h264 (8-bit rgba frames) · prores / prores4444 (16-bit rgba64le frames, 10-bit master).
    /// `codec`: h264 (8-bit rgba frames) · prores / prores4444 (16-bit rgba64le frames, 10-bit master).
    pub fn with_codec(out: &Path, w: u32, h: u32, fps: u32, audio: Option<&str>, duration: f32, codec: &str) -> R<Self> {
        let plan = AudioPlan { music: audio.map(|a| (a.to_string(), 0.0)), sfx: vec![] };
        Self::with_plan(out, w, h, fps, &plan, duration, codec)
    }

    pub fn with_plan(out: &Path, w: u32, h: u32, fps: u32, audio: &AudioPlan, duration: f32, codec: &str) -> R<Self> {
        let pro = codec.starts_with("prores");
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", if pro { "rgba64le" } else { "rgba" }, "-s", &format!("{w}x{h}"), "-r", &fps.to_string(), "-i", "-"]);
        // music (from `audio_start`, faded) and sound effects, mixed into one track
        let mut chains = vec![];
        let mut labels = String::new();
        let mut n = 1;
        if let Some((m, start)) = &audio.music {
            cmd.args(["-stream_loop", "-1", "-ss", &format!("{:.3}", start.max(0.0)), "-i"]).arg(scene::expand(m));
            let st = (duration - 1.5).max(0.0);
            let vol = if audio.sfx.is_empty() { 1.0 } else { 0.85 };
            chains.push(format!("[{n}:a]aformat=channel_layouts=stereo,afade=t=in:st=0:d=0.3,afade=t=out:st={st:.2}:d=1.5,volume={vol}[a{n}]"));
            labels += &format!("[a{n}]");
            n += 1;
        }
        for (f, at, gain) in &audio.sfx {
            cmd.arg("-i").arg(f);
            let ms = (at.max(0.0) * 1000.0) as u32;
            chains.push(format!("[{n}:a]aformat=channel_layouts=stereo,adelay=delays={ms}:all=1,volume={gain:.3}[a{n}]"));
            labels += &format!("[a{n}]");
            n += 1;
        }
        if n > 1 {
            let fc = format!("{};{labels}amix=inputs={}:normalize=0:duration=longest[aout]", chains.join(";"), n - 1);
            cmd.args(["-filter_complex", &fc, "-map", "0:v", "-map", "[aout]"]);
            if pro {
                cmd.args(["-c:a", "pcm_s24le"]);
            } else {
                cmd.args(["-c:a", "aac", "-b:a", "256k"]);
            }
        }
        cmd.args(["-t", &format!("{duration:.3}")]);
        if pro {
            let (profile, pix) = if codec == "prores4444" { ("4", "yuv444p10le") } else { ("3", "yuv422p10le") };
            cmd.args(["-vf", "scale=out_color_matrix=bt709:out_range=tv", "-c:v", "prores_ks", "-profile:v", profile, "-vendor", "apl0", "-pix_fmt", pix]);
            cmd.args(["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"]);
            cmd.arg(out);
        } else {
            cmd.args(["-vf", "scale=out_color_matrix=bt709:out_range=tv", "-c:v", "libx264", "-preset", "medium", "-crf", "18"]);
            cmd.args(["-profile:v", "high", "-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709"]);
            cmd.args(["-color_trc", "bt709", "-movflags", "+faststart"]).arg(out);
        }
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

// ---------------------------------------------------------------- music and sound

/// What goes on the film's sound track: the music (path, start in seconds) and effects (file, at, gain).
#[derive(Default)]
pub struct AudioPlan {
    pub music: Option<(String, f32)>,
    pub sfx: Vec<(PathBuf, f32, f32)>,
}

/// Tempo (bpm) of a music file and the time of its first strong beat, from the first 90 s.
pub fn beats(path: &str) -> R<(f32, f32)> {
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<std::collections::HashMap<String, (f32, f32)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(v) = cache.lock().ok().and_then(|c| c.get(path).copied()) {
        return Ok(v);
    }
    let sr = 22050.0f32;
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(scene::expand(path))
        .args(["-t", "90", "-ac", "1", "-ar", "22050", "-f", "f32le", "-"])
        .output()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    let x: Vec<f32> = out.stdout.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    let v = tempo(&x, sr).ok_or("music too short to find its beat")?;
    if let Ok(mut c) = cache.lock() {
        c.insert(path.to_string(), v);
    }
    Ok(v)
}

/// Onset strength (rise of log energy in a pre-emphasised signal), autocorrelated over 70–180 bpm with a
/// preference for ~110, then the phase that best lines a beat grid up with the onsets.
pub fn tempo(x: &[f32], sr: f32) -> Option<(f32, f32)> {
    let (hop, win) = (512usize, 1024usize);
    if x.len() < (sr * 4.0) as usize {
        return None;
    }
    let fr = sr / hop as f32;
    let hp: Vec<f32> = std::iter::once(0.0).chain(x.windows(2).map(|w| w[1] - 0.97 * w[0])).collect();
    let n = (hp.len() - win) / hop;
    let mut onset = vec![0f32; n];
    let mut last = 0f32;
    for (i, o) in onset.iter_mut().enumerate() {
        let e: f32 = hp[i * hop..i * hop + win].iter().map(|v| v * v).sum();
        let l = (e + 1e-6).ln();
        *o = (l - last).max(0.0);
        last = l;
    }
    // soften the one-frame spikes so fractional lags line up
    let onset: Vec<f32> = (0..n).map(|i| 0.25 * onset[i.saturating_sub(1)] + 0.5 * onset[i] + 0.25 * onset[(i + 1).min(n - 1)]).collect();
    let at = |f: f32| {
        let i = f as usize;
        if i + 1 >= n { 0.0 } else { onset[i] * (1.0 - f.fract()) + onset[i + 1] * f.fract() }
    };
    let corr = |bpm: f32| {
        let lag = 60.0 * fr / bpm;
        (0..n.saturating_sub(lag as usize + 2)).map(|i| onset[i] * at(i as f32 + lag)).sum::<f32>()
    };
    // coarse, with a preference for ~110 bpm against octave errors; then fine, unbiased
    let mut best = (0.0f32, 120.0f32);
    for b in 140..=360 {
        let bpm = b as f32 / 2.0;
        let prior = (-(bpm / 110.0).ln().powi(2) / (2.0 * 0.35f32.powi(2))).exp();
        let score = corr(bpm) * (0.6 + 0.4 * prior);
        if score > best.0 {
            best = (score, bpm);
        }
    }
    // fine: fit a straight beat grid through the onset peaks (least squares), which pins tempo and phase
    let mean = onset.iter().sum::<f32>() / n as f32;
    let sd = (onset.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n as f32).sqrt();
    let peaks: Vec<f32> = (1..n - 1)
        .filter(|&i| onset[i] > onset[i - 1] && onset[i] >= onset[i + 1] && onset[i] > mean + 1.5 * sd)
        .map(|i| {
            let (a, b, c) = (onset[i - 1], onset[i], onset[i + 1]);
            let d = a - 2.0 * b + c;
            i as f32 + if d.abs() > 1e-9 { 0.5 * (a - c) / d } else { 0.0 }
        })
        .collect();
    let (mut period, mut t0) = (60.0 * fr / best.1, *peaks.first()?);
    for _ in 0..4 {
        // number the beats from one peak to the next, so a small tempo error cannot add up across the excerpt
        let mut pts: Vec<(f32, f32)> = vec![];
        let mut k = 0.0;
        let mut prev: Option<f32> = None;
        for &t in &peaks {
            if let Some(p) = prev {
                let step = ((t - p) / period).round();
                if step < 1.0 || ((t - p) - step * period).abs() > period * 0.25 {
                    continue;
                }
                k += step;
            }
            pts.push((k, t));
            prev = Some(t);
        }
        if pts.len() < 4 {
            break;
        }
        let m = pts.len() as f32;
        let (sk, st) = pts.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
        let (mk, mt) = (sk / m, st / m);
        let (cov, var) = pts.iter().fold((0.0, 0.0), |a, p| (a.0 + (p.0 - mk) * (p.1 - mt), a.1 + (p.0 - mk).powi(2)));
        if var <= 0.0 {
            break;
        }
        period = cov / var;
        t0 = mt - period * mk;
    }
    // frame index → time at the centre of its window; first beat folded into the first period
    let first = ((t0 * hop as f32 + win as f32 / 2.0) / sr).rem_euclid(period * hop as f32 / sr);
    Some((((60.0 * fr / period) * 10.0).round() / 10.0, first))
}

/// The built-in sounds, synthesised once with ffmpeg: whoosh, swell, hit.
pub fn sfx_file(name: &str) -> R<PathBuf> {
    let dir = scene::workdir(".sfx");
    let out = dir.join(format!("{name}.wav"));
    if out.exists() {
        return Ok(out);
    }
    let (src, af) = match name {
        "whoosh" => ("anoisesrc=color=pink:d=0.7:a=0.9", "highpass=f=380,lowpass=f=4200,afade=t=in:d=0.42:curve=exp,afade=t=out:st=0.42:d=0.28:curve=exp,volume=1.3"),
        "swell" => ("anoisesrc=color=brown:d=1.0:a=0.8", "lowpass=f=900,afade=t=in:d=0.7:curve=qsin,afade=t=out:st=0.7:d=0.3,volume=0.9"),
        _ => ("aevalsrc=0.9*sin(2*PI*(46+42*exp(-12*t))*t)*exp(-7*t):d=0.6", "lowpass=f=600,volume=1.1"),
    };
    let ok = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", src, "-af", af, "-ar", "48000", "-ac", "2"])
        .arg(&out)
        .status()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    if ok.success() { Ok(out) } else { Err(format!("could not make the {name} sound")) }
}

// ---------------------------------------------------------------- capture

pub fn stamp(prefix: &str, ext: &str) -> PathBuf {
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let slug: String = prefix.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    scene::workdir("captures").join(format!("{}-{ts}.{ext}", slug.trim_matches('-')))
}

/// Finds the largest on-screen window of a Mac app: (window id, x, y, w, h) in points.
const WINDOWS_SWIFT: &str = r#"
import CoreGraphics
import Foundation
let want = CommandLine.arguments.dropFirst().joined(separator: " ").lowercased()
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
var best: (Int, CGRect)? = nil
for w in list {
    guard let owner = (w[kCGWindowOwnerName as String] as? String)?.lowercased(), owner.contains(want),
          (w[kCGWindowLayer as String] as? Int) == 0,
          let id = w[kCGWindowNumber as String] as? Int,
          let b = w[kCGWindowBounds as String] as? [String: CGFloat],
          let r = Optional(CGRect(x: b["X"] ?? 0, y: b["Y"] ?? 0, width: b["Width"] ?? 0, height: b["Height"] ?? 0)),
          r.width > 200, r.height > 150 else { continue }
    if best == nil || r.width * r.height > best!.1.width * best!.1.height { best = (id, r) }
}
if let (id, r) = best { print(id, Int(r.minX), Int(r.minY), Int(r.width), Int(r.height)) } else { exit(1) }
"#;

fn mac_window(app: &str) -> R<(u32, [i64; 4])> {
    let dir = scene::workdir(".bin");
    let bin = dir.join("fresnel-windows");
    if !bin.exists() {
        let src = dir.join("windows.swift");
        std::fs::write(&src, WINDOWS_SWIFT).map_err(|e| e.to_string())?;
        let ok = Command::new("swiftc").args(["-O", "-o"]).arg(&bin).arg(&src).status().map_err(|e| format!("swiftc (Xcode command line tools): {e}"))?;
        if !ok.success() {
            return Err("could not build the window finder".into());
        }
    }
    let out = Command::new(&bin).arg(app).output().map_err(|e| e.to_string())?;
    let v: Vec<i64> = String::from_utf8_lossy(&out.stdout).split_whitespace().filter_map(|x| x.parse().ok()).collect();
    if !out.status.success() || v.len() != 5 {
        return Err(format!("no visible window of “{app}”: open it and keep it on screen"));
    }
    Ok((v[0] as u32, [v[1], v[2], v[3], v[4]]))
}

/// A still (seconds = 0) or a screen recording of a Mac app's main window, for a MacBook `screen`.
/// Needs Screen Recording permission for the app that runs Fresnel (System Settings › Privacy & Security).
pub fn capture_mac_app(app: &str, seconds: f32) -> R<PathBuf> {
    let _ = Command::new("osascript").args(["-e", &format!("tell application \"{}\" to activate", app.replace('"', ""))]).status();
    std::thread::sleep(std::time::Duration::from_millis(600));
    let (id, [x, y, w, h]) = mac_window(app)?;
    let slug = app.to_lowercase().replace(' ', "-");
    if seconds <= 0.0 {
        let out = stamp(&slug, "png");
        let ok = Command::new("screencapture").args(["-x", "-o", &format!("-l{id}")]).arg(&out).status().map_err(|e| e.to_string())?;
        return if ok.success() && out.exists() { Ok(out) } else { Err("screencapture failed: allow Screen Recording for the app running Fresnel".into()) };
    }
    let out = stamp(&slug, "mov");
    let ok = Command::new("screencapture")
        .args(["-x", "-v", "-V", &format!("{}", seconds.ceil() as u32), &format!("-R{x},{y},{w},{h}")])
        .arg(&out)
        .status()
        .map_err(|e| e.to_string())?;
    if ok.success() && out.exists() { Ok(out) } else { Err("screen recording failed: allow Screen Recording for the app running Fresnel".into()) }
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

#[cfg(test)]
mod tests {
    #[test]
    fn finds_tempo_and_first_beat() {
        // noise clicks at 120 bpm, the first one 0.13 s in
        let sr = 22050.0;
        let mut seed = 1u32;
        let x: Vec<f32> = (0..(sr as usize * 20))
            .map(|i| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let n = (seed >> 9) as f32 / 8388608.0 - 1.0;
                let t = i as f32 / sr - 0.13;
                if t < 0.0 { 0.0 } else { n * (-(t % 0.5) * 60.0).exp() }
            })
            .collect();
        let (bpm, first) = super::tempo(&x, sr).unwrap();
        assert!((bpm - 120.0).abs() < 1.5, "bpm {bpm}");
        assert!((first - 0.13).abs() < 0.04, "first beat {first}");
    }
}
