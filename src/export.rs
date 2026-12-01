use crate::media::{Encoder, R};
use crate::render::Renderer;
use crate::scene::Scene;
use image::{RgbaImage, imageops};
use std::path::Path;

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
    let mut enc = Encoder::new(out, w, h, fps, scene.audio.as_deref(), dur)?;
    let (tw, th) = (360, (360 * h / w).max(1));
    let mut sheet = RgbaImage::new(tw * 3, th * 2);
    let picks: Vec<u32> = (0..6).map(|i| ((i as f32 + 0.5) / 6.0 * frames as f32) as u32).collect();
    let (ss, k, sh) = sampling(scene, true);
    for f in 0..frames {
        r.render_ex(scene, f as f32 / fps as f32, w, h, ss, k, sh)?;
        let px = r.read_pixels()?;
        if let Some(i) = picks.iter().position(|&p| p == f) {
            let img = RgbaImage::from_raw(w, h, px.clone()).ok_or("bad frame")?;
            let small = imageops::resize(&img, tw, th, imageops::FilterType::Triangle);
            imageops::overlay(&mut sheet, &small, (i as u32 % 3 * tw) as i64, (i as u32 / 3 * th) as i64);
        }
        enc.frame(&px)?;
        if f % 10 == 0 {
            progress(f as f32 / frames as f32);
        }
    }
    enc.finish()?;
    progress(1.0);
    Ok(sheet)
}
