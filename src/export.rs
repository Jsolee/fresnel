use crate::media::{self, Encoder, R};
use crate::scene;
use crate::render::Renderer;
use crate::scene::Scene;
use image::{RgbaImage, imageops};
use std::path::Path;

/// Resolves what depends on files: the music's tempo and first beat when `sync` is on.
pub fn prepare(scene: &mut Scene) -> Option<String> {
    if !scene.sync {
        return None;
    }
    let a = scene.audio.clone()?;
    match media::beats(&a) {
        Ok((bpm, first)) => {
            if scene.bpm.is_none() {
                scene.bpm = Some(bpm);
            }
            scene.audio_start = first;
            None
        }
        Err(e) => Some(e),
    }
}

/// The sound track: music from `audio_start`, built-in effects at the transitions, and the scene's own sounds.
pub fn audio_plan(scene: &Scene) -> media::AudioPlan {
    let mut plan = media::AudioPlan { music: scene.audio.clone().map(|a| (a, scene.audio_start)), sfx: vec![] };
    if scene.sfx {
        for i in 1..scene.shots.len() {
            let cut = scene.shot_start(i);
            let (name, lead, gain) = match scene.shots[i].transition.as_str() {
                "whip" | "whip-left" | "zoom" => ("whoosh", 0.42, 0.8),
                "dissolve" => ("swell", 0.6, 0.5),
                "cut" | "flash" => ("hit", 0.0, 0.7),
                _ => continue,
            };
            if let Ok(f) = media::sfx_file(name) {
                plan.sfx.push((f, (cut - lead).max(0.0), gain));
            }
        }
    }
    for s in &scene.sounds {
        plan.sfx.push((scene::expand(&s.file), s.at, s.gain));
    }
    plan
}

/// (supersampling, temporal samples, shutter) for a scene's quality.
pub fn sampling(scene: &Scene, video: bool) -> (u32, u32, f32) {
    match scene.quality {
        0 | 1 => (1, 1, 0.0),
        2 => (2, 1, 0.0),
        _ => (1, 8, if video { scene.effects.motion_blur.clamp(0.0, 1.0) } else { 0.0 }),
    }
}

pub fn render_png(r: &mut Renderer, scene: &Scene, t: f32, out: &Path) -> R<RgbaImage> {
    let (w, h) = scene.dims();
    let (ss, k, sh) = sampling(scene, false);
    r.render_ex(scene, t, w, h, ss, k, sh)?;
    let img = RgbaImage::from_raw(w, h, r.read_pixels()?).ok_or("bad frame")?;
    img.save(out).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(img)
}

/// Encode the whole scene to mp4. Returns a 3x2 contact sheet of evenly spaced frames.
pub fn render_video(r: &mut Renderer, scene: &Scene, out: &Path, progress: &mut dyn FnMut(f32)) -> R<RgbaImage> {
    let (w, h) = scene.dims();
    let fps = scene.fps.clamp(1, 120);
    let dur = scene.duration();
    let frames = (dur * fps as f32).round().max(1.0) as u32;
    let deep = scene.codec.starts_with("prores");
    let mut enc = Encoder::with_plan(out, w, h, fps, &audio_plan(scene), dur, &scene.codec)?;
    r.deep = deep;
    let (tw, th) = (360, (360 * h / w).max(1));
    let mut sheet = RgbaImage::new(tw * 3, th * 2);
    let picks: Vec<u32> = (0..6).map(|i| ((i as f32 + 0.5) / 6.0 * frames as f32) as u32).collect();
    let (ss, k, sh) = sampling(scene, true);
    for f in 0..frames {
        let done = r.render_ex(scene, f as f32 / fps as f32, w, h, ss, k, sh);
        if done.is_err() {
            r.deep = false;
        }
        done?;
        let (px, px8) = if deep {
            let p = r.read_pixels16()?;
            let p8: Vec<u8> = p.chunks(2).map(|b| b[1]).collect();
            (p, p8)
        } else {
            let p = r.read_pixels()?;
            (p.clone(), p)
        };
        if let Some(i) = picks.iter().position(|&p| p == f) {
            let img = RgbaImage::from_raw(w, h, px8).ok_or("bad frame")?;
            let small = imageops::resize(&img, tw, th, imageops::FilterType::Triangle);
            imageops::overlay(&mut sheet, &small, (i as u32 % 3 * tw) as i64, (i as u32 / 3 * th) as i64);
        }
        enc.frame(&px)?;
        if f % 10 == 0 {
            progress(f as f32 / frames as f32);
        }
    }
    r.deep = false;
    enc.finish()?;
    progress(1.0);
    Ok(sheet)
}

/// The same scene in another frame size: titles, logos and callouts keep their size relative to the frame height.
pub fn reframe(scene: &Scene, size: &str) -> Scene {
    let mut s = scene.clone();
    let (w0, h0) = scene.dims();
    s.size = size.to_string();
    let (w1, h1) = s.dims();
    let k = (h1 as f32 / w1 as f32) / (h0 as f32 / w0 as f32);
    for sh in &mut s.shots {
        for o in &mut sh.overlays {
            o.size *= k;
            o.width = (o.width * k).min(0.95);
            o.reach *= k;
        }
    }
    s
}

/// A shorter version: keeps the opening and the end card and as many shots between as fit; with no
/// music to stay on, it then scales every shot to land exactly on `secs`.
pub fn cutdown(scene: &Scene, secs: f32) -> Scene {
    let mut s = scene.clone();
    let n = scene.shots.len();
    if n <= 1 || scene.duration() <= secs + 0.05 {
        return s;
    }
    let last = n - 1;
    let mut keep = vec![0];
    let mut total = scene.shot_dur(0) + scene.shot_dur(last);
    for i in 1..last {
        let d = scene.shot_dur(i);
        if total + d <= secs + 0.25 {
            keep.push(i);
            total += d;
        }
    }
    keep.push(last);
    let durs: Vec<f32> = keep.iter().map(|&i| scene.shot_dur(i)).collect();
    s.shots = keep.iter().map(|&i| scene.shots[i].clone()).collect();
    let on_beat = scene.bpm.is_some() && total <= secs + 0.3;
    if !on_beat {
        let k = secs / total;
        for (sh, d) in s.shots.iter_mut().zip(durs) {
            sh.beats = None;
            sh.duration = d * k;
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cutdowns_and_reframes() {
        let s: Scene = serde_json::from_str(r#"{"bpm":96,"shots":[{"beats":4},{"beats":6},{"beats":5},{"beats":5},{"beats":6,"overlays":[{"text":"x","size":90}]}]}"#).unwrap();
        // 6 s keeps the opening and the end card, still on the beat
        let c = cutdown(&s, 6.0);
        assert_eq!(c.shots.len(), 2);
        assert!((c.duration() - 6.25).abs() < 1e-3);
        // without music the shots scale to the exact length
        let mut free = s.clone();
        free.bpm = None;
        for sh in &mut free.shots {
            sh.duration = 3.0;
        }
        assert!((cutdown(&free, 6.0).duration() - 6.0).abs() < 1e-3);
        // story to landscape: titles keep their size relative to the frame height
        let l = reframe(&s, "landscape");
        let k = (1080.0 / 1920.0) / (1920.0 / 1080.0);
        assert!((l.shots[4].overlays[0].size - 90.0 * k).abs() < 1e-3);
    }
}
