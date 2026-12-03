//! A pre-flight review of a scene: what a director would catch on the monitor before rendering.
//! Devices cut by the frame, screens too small to read, titles over devices or under Instagram's
//! bars, and titles without enough contrast against what is behind them.

use crate::media;
use crate::render::{self, Renderer};
use crate::scene::{Overlay, Scene, Track};
use glam::Vec3;

type Rect = [f32; 4]; // x0, y0, x1, y1 in pixels

fn overlap(a: &Rect, b: &Rect) -> f32 {
    let w = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0);
    let h = (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    w * h
}

/// Relative luminance of an sRGB color (0..1 per channel).
fn luminance(c: [f32; 3]) -> f32 {
    let l = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * l(c[0]) + 0.7152 * l(c[1]) + 0.0722 * l(c[2])
}

/// Where a title sits when its animation has settled.
fn title_rect(o: &Overlay, w: f32, h: f32) -> Option<Rect> {
    let (img, _) = media::overlay_image(o, w).ok()?;
    let (sw, sh) = (img.width() as f32, img.height() as f32);
    let x0 = match o.align.as_str() {
        "left" => o.x * w,
        "right" => o.x * w - sw,
        _ => o.x * w - sw / 2.0,
    };
    let y0 = o.y * h - sh / 2.0;
    // the sprite is padded by a quarter of the font size on every side: measure the ink
    let pad = (o.size * w / 1080.0 * 0.25).ceil();
    Some([x0 + pad, y0 + pad, x0 + sw - pad, y0 + sh - pad])
}

/// What `fix` does about a finding.
#[derive(Clone, Copy)]
enum Fix {
    None,
    Wider(usize),
    Closer(usize),
    TitleY(usize, usize, f32),
    TitleSize(usize, usize),
    TitleColor(usize, usize, &'static str),
}

/// Findings, one line each. An empty list means the scene looks clean.
pub fn check(r: &mut Renderer, scene: &Scene) -> Vec<String> {
    review(r, scene).into_iter().map(|f| f.0).collect()
}

fn scale(t: &mut Track, k: f32) {
    match t {
        Track::Const(v) => *v *= k,
        Track::Range(r) => r.iter_mut().for_each(|v| *v *= k),
        Track::Keys(ks) => ks.iter_mut().for_each(|p| p[1] *= k),
    }
}

/// Repairs what it can (camera distance, title position, size and color) and reviews again, up to
/// three times. Returns the fixed scene, what was fixed and what is left for a human.
pub fn fix(r: &mut Renderer, scene: &Scene) -> (Scene, Vec<String>, Vec<String>) {
    let mut s = scene.clone();
    let mut done = vec![];
    for pass in 0..4 {
        let found = review(r, &s);
        if pass == 3 || found.iter().all(|f| matches!(f.1, Fix::None)) {
            return (s, done, found.into_iter().map(|f| f.0).collect());
        }
        let mut camera = std::collections::HashMap::new();
        for (msg, f) in found {
            match f {
                Fix::None => continue,
                Fix::Wider(si) => _ = camera.insert(si, 1.1),
                Fix::Closer(si) => _ = *camera.entry(si).or_insert(0.88),
                Fix::TitleY(si, oi, dy) => {
                    let o = &mut s.shots[si].overlays[oi];
                    o.y = (o.y + dy).clamp(0.04, 0.96);
                }
                Fix::TitleSize(si, oi) => s.shots[si].overlays[oi].size *= 0.88,
                Fix::TitleColor(si, oi, c) => s.shots[si].overlays[oi].color = c.into(),
            }
            if !done.contains(&msg) {
                done.push(msg);
            }
        }
        for (si, k) in camera {
            scale(&mut s.shots[si].camera.distance, k);
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    #[test]
    fn templates_pass_check() {
        // needs a GPU: skipped in CI, where only a software renderer runs (minutes per template)
        if std::env::var_os("CI").is_some() {
            return eprintln!("templates_pass_check skipped in CI");
        }
        let Ok(mut r) = crate::render::Renderer::headless() else { return eprintln!("templates_pass_check skipped: no GPU") };
        for (name, _, json) in crate::mcp::TEMPLATES {
            let s: crate::scene::Scene = serde_json::from_str(json).unwrap();
            assert_eq!(super::check(&mut r, &s), Vec::<String>::new(), "template {name}");
        }
    }
}

fn review(r: &mut Renderer, scene: &Scene) -> Vec<(String, Fix)> {
    let (w, h) = scene.dims();
    let (wf, hf) = (w as f32, h as f32);
    let story = hf / wf > 1.7;
    let mut out = vec![];
    let mut seen = std::collections::HashSet::new();
    let mut note = |si: usize, t: f32, key: String, msg: String, fix: Fix| {
        if seen.insert((si, key)) {
            out.push((format!("shot {} at {:.1} s: {msg}", si + 1, t), fix));
        }
    };
    // a smaller, faster copy of the scene to look at what sits behind the titles
    let mut probe = scene.clone();
    probe.quality = 1;
    let (pw, ph) = ((w / 2).max(16) & !1, (h / 2).max(16) & !1);

    for (si, shot) in scene.shots.iter().enumerate() {
        let dur = scene.shot_dur(si);
        let start = scene.shot_start(si);
        for u in [0.15, 0.5, 0.88] {
            let local = u * dur;
            let t = start + local;
            // devices: their bounding boxes on the frame
            let mut boxes: Vec<(usize, Rect)> = vec![];
            for (di, dev) in shot.devices.iter().enumerate() {
                let st = dev.eval(u, &shot.ease, t, di as f32);
                let m = render::model(&dev.model);
                let mut b = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
                for sx in [-1.0, 1.0] {
                    for sy in [-1.0, 1.0] {
                        for sz in [-1.0, 1.0] {
                            let lp = Vec3::new(sx * m.extent[0], sy * m.extent[1], sz * m.extent[2]) * st.scale;
                            if let Some((x, y)) = render::project(scene, si, local, st.pos + st.rot * lp, wf, hf) {
                                b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
                            }
                        }
                    }
                }
                if !b[0].is_finite() {
                    note(si, t, format!("behind{di}"), format!("device {} is behind the camera", di + 1), Fix::None);
                    continue;
                }
                // a close-up crops the device on purpose, and so does a device move on its way in or out
                let close_up = b[3] - b[1] > hf * 0.7;
                let moving = match dev.motion.as_str() {
                    "rise" | "drop" | "slide-in" => u < 0.5,
                    "slide-out" => u > 0.5,
                    _ => false,
                };
                let (mx, my) = (wf * 0.04, hf * 0.04);
                if !close_up && !moving {
                    for (side, over) in [("left", -b[0] > mx), ("right", b[2] - wf > mx), ("top", -b[1] > my), ("bottom", b[3] - hf > my)] {
                        if over {
                            note(si, t, format!("cut{di}{side}"), format!("device {} runs off the {side} edge; pull back, lower `distance` or adjust `shift`", di + 1), Fix::Wider(si));
                        }
                    }
                }
                if !moving && (b[2] < 0.0 || b[0] > wf || b[3] < 0.0 || b[1] > hf) {
                    note(si, t, format!("out{di}"), format!("device {} is out of frame", di + 1), Fix::None);
                }
                // the hero phone's screen should be big enough to read
                if di == 0 && m.scr[1] > 0.5 && m.scr[1] < 0.8 && dev.screen.is_some() {
                    let top = render::screen_point(scene, si, local, di, 0.5, 0.0, wf, hf);
                    let bot = render::screen_point(scene, si, local, di, 0.5, 1.0, wf, hf);
                    if let (Some(a), Some(c)) = (top, bot) {
                        let frac = ((a.0 - c.0).powi(2) + (a.1 - c.1).powi(2)).sqrt() / hf;
                        if frac < 0.22 {
                            note(si, t, "small".into(), format!("the screen fills only {:.0} % of the frame height: too small to read; move closer or `zoom` into the screen", frac * 100.0), Fix::Closer(si));
                        }
                    }
                }
                boxes.push((di, b));
            }

            // titles
            let shown: Vec<(usize, &Overlay)> = shot.overlays.iter().enumerate().filter(|(_, o)| o.layer != "back" && o.text.is_some() && local >= o.start && local <= o.end.unwrap_or(dur)).collect();
            if shown.is_empty() {
                continue;
            }
            let mut pixels: Option<Vec<u8>> = None;
            for (oi, o) in shown {
                let text = o.text.clone().unwrap_or_default();
                let Some(rc) = title_rect(o, wf, hf) else { continue };
                if o.point.is_none() {
                    for (di, b) in &boxes {
                        let area = (rc[2] - rc[0]) * (rc[3] - rc[1]);
                        if overlap(&rc, b) > area * 0.1 {
                            // clear the device on the side the title is already on
                            let dy = if rc[1] + rc[3] < b[1] + b[3] { (b[1] - rc[3]) / hf - 0.02 } else { (b[3] - rc[1]) / hf + 0.02 };
                            note(si, t, format!("over{di}{text}"), format!("“{text}” overlaps device {}; move it (`y`) or the device (`shift`)", di + 1), Fix::TitleY(si, oi, dy));
                        }
                    }
                }
                if rc[0] < -2.0 || rc[2] > wf + 2.0 || rc[1] < -2.0 || rc[3] > hf + 2.0 {
                    note(si, t, format!("edge{text}"), format!("“{text}” runs off the frame; shorten it or lower `size`"), Fix::TitleSize(si, oi));
                }
                if story && rc[1] < hf * 0.07 {
                    note(si, t, format!("top{text}"), format!("“{text}” sits under Instagram's top bar (keep y ≥ 0.08)"), Fix::TitleY(si, oi, (hf * 0.08 - rc[1]) / hf));
                }
                if story && rc[3] > hf * 0.8 && !o.point.is_some() && rc[1] < hf * 0.95 {
                    note(si, t, format!("bottom{text}"), format!("“{text}” sits under Instagram's caption area (keep it above y 0.78)"), Fix::TitleY(si, oi, (hf * 0.78 - rc[3]) / hf));
                }
                // contrast against what is behind it, frame rendered without its titles
                if pixels.is_none() {
                    let mut s2 = probe.clone();
                    s2.shots[si].overlays.retain(|x| x.layer == "back");
                    if r.render_ex(&s2, t, pw, ph, 1, 1, 0.0).is_ok() {
                        pixels = r.read_pixels().ok();
                    }
                }
                if let Some(px) = &pixels {
                    let k = pw as f32 / wf;
                    let (x0, y0) = ((rc[0] * k).max(0.0) as u32, (rc[1] * k).max(0.0) as u32);
                    let (x1, y1) = ((rc[2] * k).min(pw as f32 - 1.0) as u32, (rc[3] * k).min(ph as f32 - 1.0) as u32);
                    let mut lum = vec![];
                    for y in (y0..y1.max(y0 + 1)).step_by(2) {
                        for x in (x0..x1.max(x0 + 1)).step_by(2) {
                            let i = ((y * pw + x) * 4) as usize;
                            if i + 2 < px.len() {
                                lum.push(luminance([px[i] as f32 / 255.0, px[i + 1] as f32 / 255.0, px[i + 2] as f32 / 255.0]));
                            }
                        }
                    }
                    if !lum.is_empty() {
                        lum.sort_by(|a, b| a.total_cmp(b));
                        // judge against the busiest part behind it: the brightest areas under light text, the darkest under dark text
                        let mid = lum[lum.len() / 2];
                        let pick = |q: f32| lum[((lum.len() - 1) as f32 * q) as usize];
                        let ratio = |fg: f32| {
                            let bg = pick(if fg > mid { 0.85 } else { 0.15 });
                            (fg.max(bg) + 0.05) / (fg.min(bg) + 0.05)
                        };
                        let now = ratio(luminance(crate::scene::color(&o.color)));
                        let need = if o.size * wf / 1080.0 >= 0.03 * hf { 3.0 } else { 4.5 };
                        if now < need {
                            // recolor only when white or near-black clears the bar; a busy background needs a human
                            let (light, dark) = (ratio(luminance(crate::scene::color("#f5f5f7"))), ratio(luminance(crate::scene::color("#111114"))));
                            let fix = if light.max(dark) < need { Fix::None } else if light >= dark { Fix::TitleColor(si, oi, "#f5f5f7") } else { Fix::TitleColor(si, oi, "#111114") };
                            let how = if matches!(fix, Fix::None) { "the background behind it is too busy for any color: darken the backdrop or move it" } else { "change its color, darken the backdrop or move it" };
                            note(si, t, format!("contrast{text}"), format!("“{text}” has {:.1}:1 contrast against its background (needs {need}:1); {how}", (now * 10.0).floor() / 10.0), fix);
                        }
                    }
                }
            }
        }
    }
    out
}
