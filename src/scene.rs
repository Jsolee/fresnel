use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A number that is constant, goes from A to B over the shot, or follows [t, value] keyframes (t in 0..1).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Track {
    Const(f32),
    Range([f32; 2]),
    Keys(Vec<[f32; 2]>),
}

impl Track {
    pub fn at(&self, u: f32, ease: &str) -> f32 {
        match self {
            Track::Const(v) => *v,
            Track::Range([a, b]) => a + (b - a) * ease_fn(ease, u),
            Track::Keys(k) => {
                let Some(first) = k.first() else { return 0.0 };
                if u <= first[0] {
                    return first[1];
                }
                for w in k.windows(2) {
                    if u <= w[1][0] {
                        let s = (u - w[0][0]) / (w[1][0] - w[0][0]).max(1e-6);
                        return w[0][1] + (w[1][1] - w[0][1]) * ease_fn(ease, s);
                    }
                }
                k.last().unwrap()[1]
            }
        }
    }
}

/// A color that is constant ("#hex"), goes from A to B over the shot (["#a", "#b"]),
/// or follows [t, "#hex"] keyframes. Blended in linear light.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Hue {
    Const(String),
    Range([String; 2]),
    Keys(Vec<(f32, String)>),
}

impl Hue {
    /// Linear RGB at shot progress u.
    pub fn lin_at(&self, u: f32, ease: &str) -> [f32; 3] {
        let l = |s: &str| linear(color(s));
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
        match self {
            Hue::Const(c) => l(c),
            Hue::Range([a, b]) => mix(l(a), l(b), ease_fn(ease, u)),
            Hue::Keys(k) => {
                let Some(first) = k.first() else { return [0.0; 3] };
                if u <= first.0 {
                    return l(&first.1);
                }
                for w in k.windows(2) {
                    if u <= w[1].0 {
                        let s = (u - w[0].0) / (w[1].0 - w[0].0).max(1e-6);
                        return mix(l(&w[0].1), l(&w[1].1), ease_fn(ease, s));
                    }
                }
                l(&k.last().unwrap().1)
            }
        }
    }

    /// The color at the start, as written.
    pub fn first(&self) -> &str {
        match self {
            Hue::Const(c) => c,
            Hue::Range([a, _]) => a,
            Hue::Keys(k) => k.first().map(|x| x.1.as_str()).unwrap_or("#000000"),
        }
    }
}

impl From<&str> for Hue {
    fn from(s: &str) -> Self {
        Hue::Const(s.into())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum V3 {
    Const([f32; 3]),
    Range([[f32; 3]; 2]),
}

impl V3 {
    pub fn at(&self, u: f32, ease: &str) -> Vec3 {
        match self {
            V3::Const(v) => Vec3::from(*v),
            V3::Range([a, b]) => Vec3::from(*a).lerp(Vec3::from(*b), ease_fn(ease, u)),
        }
    }
}

/// CSS-style cubic-bezier(x1, y1, x2, y2) at x.
pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let c = |a: f32, b: f32, t: f32| 3.0 * a * t * (1.0 - t) * (1.0 - t) + 3.0 * b * t * t * (1.0 - t) + t * t * t;
    let (mut lo, mut hi, mut t) = (0.0f32, 1.0f32, x);
    for _ in 0..24 {
        let v = c(x1, x2, t);
        if (v - x).abs() < 1e-5 {
            break;
        }
        if v < x { lo = t } else { hi = t }
        t = (lo + hi) / 2.0;
    }
    c(y1, y2, t)
}

pub fn ease_fn(name: &str, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match name {
        "linear" => t,
        // long, even glide of a product film: slow start, settles without a stop
        "cine" => bezier(0.6, 0.0, 0.15, 1.0, t),
        // fast start, long settle (Apple UI motion)
        "glide" => bezier(0.16, 1.0, 0.3, 1.0, t),
        n if n.starts_with("bezier(") => {
            let v: Vec<f32> = n[7..].trim_end_matches(')').split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if v.len() == 4 { bezier(v[0], v[1], v[2], v[3], t) } else { t }
        }
        "in" => t * t * t,
        "out" => 1.0 - (1.0 - t).powi(3),
        "smooth" => t * t * t * (t * (t * 6.0 - 15.0) + 10.0),
        "expo" => {
            if t < 0.5 {
                (2f32.powf(20.0 * t - 10.0)) / 2.0
            } else {
                (2.0 - 2f32.powf(-20.0 * t + 10.0)) / 2.0
            }
        }
        "spring" => {
            let (c1, c3) = (1.70158, 2.70158);
            1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
        }
        _ => {
            if t < 0.5 {
                4.0 * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Scene {
    /// story | post | square | landscape | 4k | "WxH"
    pub size: String,
    /// Tempo of the soundtrack: shots with `beats` last that many beats, so cuts land on the beat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bpm: Option<f32>,
    pub fps: u32,
    /// 1 draft · 2 high (2x supersampling) · 3 cinematic (8 temporal samples: motion blur and clean edges)
    pub quality: u32,
    pub background: Background,
    pub effects: Effects,
    pub shots: Vec<Shot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio: Option<String>,
    /// Fade in/out from black at video start/end, seconds.
    pub fade: f32,
    /// h264 (mp4 for social) · prores (10-bit ProRes 422 HQ master, .mov) · prores4444 (10-bit 4:4:4, .mov)
    pub codec: String,
    /// Seconds into the music where the film starts (set automatically by `sync`).
    pub audio_start: f32,
    /// Find the music's tempo and first beat: fills `bpm` (if missing) and `audio_start`, so cuts land on the beat.
    pub sync: bool,
    /// Built-in sound design: a whoosh on whips and zooms, a swell on dissolves, a low hit on cuts and flashes.
    pub sfx: bool,
    /// Your own sounds: {file, at (seconds), gain}.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<Sound>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Sound {
    pub file: String,
    pub at: f32,
    #[serde(default = "one")]
    pub gain: f32,
}

fn one() -> f32 {
    1.0
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            size: "story".into(),
            bpm: None,
            fps: 60,
            quality: 3,
            background: Background::default(),
            effects: Effects::default(),
            shots: vec![Shot::default()],
            audio: None,
            fade: 0.0,
            codec: "h264".into(),
            audio_start: 0.0,
            sync: false,
            sfx: false,
            sounds: vec![],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Shot {
    pub duration: f32,
    /// Length in beats of the scene's `bpm` (overrides `duration`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beats: Option<f32>,
    /// cine | glide | ease | smooth | linear | in | out | expo | spring | bezier(x1,y1,x2,y2)
    pub ease: String,
    pub camera: Camera,
    pub devices: Vec<Device>,
    pub overlays: Vec<Overlay>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<Background>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effects: Option<Effects>,
    /// How this shot enters: cut | dissolve | whip | whip-left | zoom | blur | flash | dip
    pub transition: String,
}

impl Default for Shot {
    fn default() -> Self {
        Self {
            duration: 4.0,
            beats: None,
            ease: "ease".into(),
            camera: Camera::default(),
            devices: vec![Device::default()],
            overlays: vec![],
            background: None,
            effects: None,
            transition: "cut".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Camera {
    pub yaw: Track,
    pub pitch: Track,
    pub distance: Track,
    pub fov: Track,
    pub roll: Track,
    pub target: V3,
    /// Handheld drift (0 = locked off, 1 = gentle).
    pub shake: f32,
    /// Lens shift in frame units (-1..1): moves the subject in frame without changing perspective.
    pub shift: [f32; 2],
    /// A camera move on top of the tracks, over the shot: push | pull | orbit | orbit-left | rise | descend | drift | dolly-zoom | reveal | spiral
    #[serde(rename = "move", skip_serializing_if = "String::is_empty")]
    pub motion: String,
    /// Strength of `move` (1 = standard).
    pub amount: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: Track::Const(0.0),
            pitch: Track::Const(0.0),
            distance: Track::Const(4.2),
            fov: Track::Const(30.0),
            roll: Track::Const(0.0),
            target: V3::Const([0.0; 3]),
            shake: 0.0,
            shift: [0.0, 0.0],
            motion: String::new(),
            amount: 1.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Device {
    /// iphone | android | ipad | macbook
    pub model: String,
    /// black | silver | orange | blue | white | titanium | green | midnight | #hex
    pub color: String,
    /// Path to a screenshot (png/jpg) or a screen recording (mp4/mov).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen: Option<String>,
    pub position: V3,
    /// Euler degrees [pitch, yaw, roll].
    pub rotation: V3,
    pub scale: Track,
    /// 0 = top of the screenshot, 1 = bottom (for screenshots taller than the screen).
    pub scroll: Track,
    /// Laptop lid opening in degrees (0 closed, ~110 open).
    pub lid: Track,
    /// Idle floating motion amplitude (0 = still, 1 = gentle).
    pub float: f32,
    pub brightness: f32,
    /// Magnifies part of the screen (1 = whole screen); animate it to push into a detail of the UI.
    pub zoom: Track,
    /// Centre of the zoom on the screen, 0..1 (y from the top).
    pub zoom_at: [f32; 2],
    /// A device move on top of the tracks, landing on them at the end of the shot: turn | spin | rise | drop | tilt | slide-in | slide-out | settle
    #[serde(rename = "move", skip_serializing_if = "String::is_empty")]
    pub motion: String,
    /// Strength of `move` (1 = standard).
    pub amount: f32,
}

impl Default for Device {
    fn default() -> Self {
        Self {
            model: "iphone".into(),
            color: "black".into(),
            screen: None,
            position: V3::Const([0.0; 3]),
            rotation: V3::Const([0.0; 3]),
            scale: Track::Const(1.0),
            scroll: Track::Const(0.0),
            lid: Track::Const(110.0),
            float: 0.0,
            brightness: 1.0,
            zoom: Track::Const(1.0),
            zoom_at: [0.5, 0.5],
            motion: String::new(),
            amount: 1.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Overlay {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Anchor position, 0..1 of frame width / height (y from top).
    pub x: f32,
    pub y: f32,
    /// Font size in px at 1080 px frame width.
    pub size: f32,
    /// Max text width (wrap) or image width, as a fraction of frame width.
    pub width: f32,
    pub color: String,
    pub weight: f32,
    /// left | center | right
    pub align: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// Letter spacing in em.
    pub tracking: f32,
    pub line_height: f32,
    /// Seconds into the shot.
    pub start: f32,
    /// Seconds between words (anim "words") or lines (anim "lines").
    pub stagger: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<f32>,
    /// words | letters | lines | blur | rise | fade | scale | pop | slide | none
    pub anim: String,
    /// front (over everything) | back (on the backdrop, behind the devices: parallax, depth of field, hidden by them)
    pub layer: String,
    /// Callout: [device index, x, y] of a point on that device's screen (0..1). The text sits beside it on a line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point: Option<[f32; 3]>,
    /// Side of the callout's text: right | left
    pub side: String,
    /// Length of the callout's line, px at 1080 px frame width.
    pub reach: f32,
}

impl Default for Overlay {
    fn default() -> Self {
        Self {
            text: None,
            image: None,
            x: 0.5,
            y: 0.12,
            size: 76.0,
            width: 0.84,
            color: "#ffffff".into(),
            weight: 700.0,
            align: "center".into(),
            font: None,
            tracking: -0.02,
            line_height: 1.08,
            start: 0.15,
            stagger: 0.08,
            end: None,
            anim: "rise".into(),
            layer: "front".into(),
            point: None,
            side: "right".into(),
            reach: 170.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Background {
    /// Up to four colors (#hex, or animated like a track): the base first, then the lights of `aurora`, `rings` or `beams`.
    pub colors: Vec<Hue>,
    /// linear | radial | aurora (drifting color fields) | rings (a Fresnel lens, lit) | beams (stage light shafts)
    pub kind: String,
    /// Speed of the animated kinds (1 = slow drift, 0 = still).
    pub motion: f32,
    /// world: the backdrop is a wall `depth` units behind the first device, so camera moves show parallax
    /// and the devices reflect it · screen: painted flat on the frame
    pub space: String,
    pub depth: f32,
    /// CSS-like gradient angle in degrees (180 = top to bottom).
    pub angle: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glow: Option<String>,
    pub glow_pos: [f32; 2],
    pub glow_size: f32,
    pub glow_strength: f32,
    /// Photo or graphic behind the devices (png with transparency is composited over the colors).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// cover (fills the frame) | contain (placed at `image_pos`, `image_size` of the frame width)
    pub image_fit: String,
    pub image_pos: [f32; 2],
    pub image_size: f32,
    pub image_opacity: f32,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            colors: vec!["#16161a".into(), "#060607".into()],
            kind: "linear".into(),
            motion: 1.0,
            space: "world".into(),
            depth: 6.0,
            angle: 180.0,
            glow: None,
            glow_pos: [0.5, 0.42],
            glow_size: 0.45,
            glow_strength: 0.25,
            image: None,
            image_fit: "cover".into(),
            image_pos: [0.5, 0.5],
            image_size: 0.9,
            image_opacity: 1.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Effects {
    /// Depth of field aperture (0 = off, 4 subtle, 10 strong). Animate it, or `focus`, for a rack focus.
    pub dof: Track,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<Track>,
    pub bloom: Track,
    pub bloom_threshold: f32,
    pub vignette: Track,
    pub grain: f32,
    /// Shadow opacity on the ground plane.
    pub shadow: f32,
    /// Mirror reflection on the ground plane (0..1).
    pub reflection: Track,
    /// floor | wall | none
    pub ground: String,
    /// Gap between devices and the ground plane.
    pub ground_gap: f32,
    /// Key light direction (animate it to move the light during the shot).
    pub light: V3,
    /// Studio light intensity.
    pub env: Track,
    pub exposure: Track,
    /// void (flat backdrop) | cyc | plinth | arch | blocks | orbs
    pub set: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prop_color: Option<String>,
    /// studio | spotlight | neon | sunset | daylight
    pub lighting: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub haze: Option<Track>,
    /// Shutter as a fraction of the frame (0.5 = 180 degrees). Video only.
    pub motion_blur: f32,
    /// neutral | warm | cool | teal-orange | mono | punch | matte
    pub grade: String,
    /// Tints the key and rim lights (e.g. "#f5d4a1" tungsten, or a brand color).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light_color: Option<Hue>,
    /// A strip light that sweeps across the glass and frame once per shot (0 off, 1 standard).
    pub glint: Track,
    /// Equirectangular studio HDRI (.hdr or .exr) the devices reflect, instead of the built-in softboxes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hdri: Option<String>,
    pub hdri_intensity: f32,
    /// Turns the HDRI around the vertical axis, degrees.
    pub hdri_rotation: f32,
    /// standard | agx (filmic highlight roll-off: bright glass and glints fade to white instead of clipping)
    pub tonemap: String,
    /// A 3D LUT (.cube) applied to the final image, e.g. the brand's grade.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lut: Option<String>,
    pub lut_strength: f32,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            dof: Track::Const(0.0),
            focus: None,
            bloom: Track::Const(0.15),
            bloom_threshold: 0.8,
            vignette: Track::Const(0.25),
            grain: 0.15,
            shadow: 0.6,
            reflection: Track::Const(0.0),
            ground: "floor".into(),
            ground_gap: 0.35,
            light: V3::Const([-0.5, 0.8, 0.6]),
            env: Track::Const(1.0),
            exposure: Track::Const(1.0),
            set: "void".into(),
            set_color: None,
            prop_color: None,
            lighting: "studio".into(),
            haze: None,
            motion_blur: 0.5,
            grade: "neutral".into(),
            light_color: None,
            glint: Track::Const(0.0),
            hdri: None,
            hdri_intensity: 1.0,
            hdri_rotation: 0.0,
            tonemap: "standard".into(),
            lut: None,
            lut_strength: 1.0,
        }
    }
}

impl Scene {
    pub fn dims(&self) -> (u32, u32) {
        match self.size.as_str() {
            "post" | "4:5" => (1080, 1350),
            "square" | "1:1" => (1080, 1080),
            "landscape" | "16:9" => (1920, 1080),
            "4k" => (2160, 3840),
            s => s
                .split_once('x')
                .and_then(|(w, h)| Some((w.trim().parse().ok()?, h.trim().parse().ok()?)))
                .map(|(w, h): (u32, u32)| (w.clamp(16, 8192) & !1, h.clamp(16, 8192) & !1))
                .unwrap_or((1080, 1920)),
        }
    }

    /// Length of shot `i` in seconds (from `beats` when the scene has a `bpm`).
    pub fn shot_dur(&self, i: usize) -> f32 {
        let s = &self.shots[i];
        match (self.bpm, s.beats) {
            (Some(bpm), Some(n)) if bpm > 0.0 => n * 60.0 / bpm,
            _ => s.duration,
        }
        .max(0.1)
    }

    pub fn duration(&self) -> f32 {
        (0..self.shots.len()).map(|i| self.shot_dur(i)).sum::<f32>().max(0.1)
    }

    /// Shot index and local time for a global time.
    pub fn locate(&self, t: f32) -> (usize, f32) {
        let mut acc = 0.0;
        for i in 0..self.shots.len() {
            let d = self.shot_dur(i);
            if t < acc + d || i + 1 == self.shots.len() {
                return (i, (t - acc).clamp(0.0, d));
            }
            acc += d;
        }
        (0, 0.0)
    }

    pub fn shot_start(&self, idx: usize) -> f32 {
        (0..idx.min(self.shots.len())).map(|i| self.shot_dur(i)).sum()
    }
}

pub struct CamState {
    pub pos: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub fwd: Vec3,
    pub tan_y: f32,
    pub distance: f32,
}

impl Camera {
    /// `off`: extra yaw and pitch (degrees) and a distance multiplier, used by transitions.
    pub fn eval(&self, u: f32, ease: &str, time: f32, off: [f32; 3]) -> CamState {
        let sk = self.shake;
        let wob = |a: f32, b: f32| sk * ((time * a).sin() + 0.5 * (time * b + 1.3).sin());
        let (mut dy, mut dp, mut dm, mut fm) = (off[0], off[1], off[2], 1.0);
        let e = ease_fn(ease, u);
        let a = self.amount;
        let lerp = |x: f32, y: f32| x + (y - x) * e;
        match self.motion.as_str() {
            "push" | "push-in" => dm *= 1.0 + a * lerp(0.14, -0.1),
            "pull" | "pull-out" => dm *= 1.0 + a * lerp(-0.1, 0.14),
            "orbit" => dy += a * lerp(-16.0, 16.0),
            "orbit-left" => dy += a * lerp(16.0, -16.0),
            "rise" | "crane" => dp += a * lerp(-9.0, 7.0),
            "descend" => dp += a * lerp(7.0, -9.0),
            "drift" => {
                dy += a * lerp(-4.0, 4.0);
                dm *= 1.0 + a * lerp(0.03, -0.03);
            }
            "dolly-zoom" | "vertigo" => {
                // the subject keeps its size while the background stretches
                let m = 1.0 + a * lerp(0.6, -0.08);
                dm *= m;
                fm = 1.0 / m;
            }
            "reveal" => dy += a * lerp(150.0, 0.0),
            "spiral" => {
                dy += a * lerp(-35.0, 8.0);
                dp += a * lerp(-6.0, 4.0);
                dm *= 1.0 + a * lerp(0.25, -0.04);
            }
            _ => {}
        }
        let (yaw, pitch) = ((self.yaw.at(u, ease) + dy + 0.6 * wob(0.9, 2.3)).to_radians(), (self.pitch.at(u, ease) + dp + 0.4 * wob(1.1, 2.9)).to_radians());
        let distance = (self.distance.at(u, ease) * dm).max(0.2);
        let target = self.target.at(u, ease);
        let pos = target + distance * Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
        let fwd = (target - pos).normalize();
        let roll = (self.roll.at(u, ease) + 0.25 * wob(0.7, 1.9)).to_radians();
        let r0 = fwd.cross(Vec3::Y).normalize_or(Vec3::X);
        let u0 = r0.cross(fwd);
        let (s, c) = roll.sin_cos();
        CamState {
            pos,
            right: r0 * c + u0 * s,
            up: u0 * c - r0 * s,
            fwd,
            tan_y: (self.fov.at(u, ease).clamp(5.0, 120.0).to_radians() * 0.5).tan() * fm,
            distance,
        }
    }
}

pub struct DevState {
    pub pos: Vec3,
    pub rot: Quat,
    pub scale: f32,
    pub scroll: f32,
    pub lid: f32,
}

impl Device {
    pub fn eval(&self, u: f32, ease: &str, time: f32, seed: f32) -> DevState {
        let mut pos = self.position.at(u, ease);
        let mut r = self.rotation.at(u, ease);
        let a = self.amount;
        let e = ease_fn(ease, u);
        let from = |x: f32| a * x * (1.0 - e);
        match self.motion.as_str() {
            "turn" => r.y += from(-180.0),
            "spin" => r.y += from(-360.0),
            "rise" => {
                pos.y += from(-2.0);
                r.x += from(18.0);
            }
            "drop" => {
                pos.y += from(2.0);
                r.x += from(-18.0);
            }
            "tilt" => {
                r.x += from(-28.0);
                r.y += from(-12.0);
            }
            "slide-in" => {
                pos.x += from(-1.8);
                r.y += from(-40.0);
            }
            "slide-out" => {
                pos.x += a * 1.8 * e;
                r.y += a * 40.0 * e;
            }
            "settle" => {
                pos.z += from(-0.6);
                r.y += from(14.0);
                r.x += from(-6.0);
            }
            _ => {}
        }
        if self.float > 0.0 {
            let ph = time * std::f32::consts::TAU / 5.0 + seed * 1.7;
            pos.y += self.float * 0.05 * ph.sin();
            r.x += self.float * 2.0 * (ph * 0.8 + 1.0).sin();
            r.y += self.float * 3.0 * (ph * 0.6).cos();
        }
        DevState {
            pos,
            rot: Quat::from_euler(EulerRot::YXZ, r.y.to_radians(), r.x.to_radians(), r.z.to_radians()),
            scale: self.scale.at(u, ease).max(0.01),
            scroll: self.scroll.at(u, ease).clamp(0.0, 1.0),
            lid: self.lid.at(u, ease).clamp(0.0, 180.0),
        }
    }
}

/// sRGB 0..1 from "#rrggbb", "#rgb" or a named finish.
pub fn color(s: &str) -> [f32; 3] {
    let hex = match s.trim().to_lowercase().as_str() {
        "black" | "space black" => "#2b2c30".to_string(),
        "silver" => "#e3e4e6".into(),
        "orange" | "cosmic orange" => "#e8762f".into(),
        "blue" | "deep blue" => "#3b4b6c".into(),
        "white" => "#f2f2f0".into(),
        "titanium" | "natural" => "#bdb6aa".into(),
        "green" | "sage" => "#a9c4a2".into(),
        "midnight" => "#1f2733".into(),
        "pink" => "#f2c6cf".into(),
        other => other.to_string(),
    };
    let h = hex.trim_start_matches('#');
    let h = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
    let v = u32::from_str_radix(h.get(..6).unwrap_or("ffffff"), 16).unwrap_or(0xffffff);
    [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}

pub fn linear(c: [f32; 3]) -> [f32; 3] {
    c.map(|x| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) })
}

/// Expands `~/`; bare relative names that do not exist resolve against ~/Movies/Fresnel/captures.
pub fn expand(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        return home().join(rest);
    }
    let pb = PathBuf::from(p);
    if pb.is_relative() && !pb.exists() {
        let c = home().join("Movies/Fresnel/captures").join(p);
        if c.exists() {
            return c;
        }
    }
    pb
}

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()))
}

/// ~/Movies/Fresnel, created on demand.
pub fn workdir(sub: &str) -> PathBuf {
    let d = home().join("Movies/Fresnel").join(sub);
    let _ = std::fs::create_dir_all(&d);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_and_timeline() {
        let s: Scene = serde_json::from_str(
            r#"{"size":"post","shots":[{"duration":2,"camera":{"yaw":[-20,20]}},{"duration":3,
            "camera":{"distance":[[0,5],[0.5,4],[1,4]]}}]}"#,
        )
        .unwrap();
        assert_eq!(s.dims(), (1080, 1350));
        assert_eq!(s.duration(), 5.0);
        assert_eq!(s.locate(2.5), (1, 0.5));
        let cam = &s.shots[0].camera;
        assert_eq!(cam.yaw.at(0.0, "ease"), -20.0);
        assert_eq!(cam.yaw.at(1.0, "ease"), 20.0);
        assert_eq!(s.shots[1].camera.distance.at(0.75, "linear"), 4.0);
        assert_eq!(color("#fff"), [1.0, 1.0, 1.0]);
        assert_eq!(Scene { size: "640x480".into(), ..Default::default() }.dims(), (640, 480));
        let s: Scene = serde_json::from_str(r#"{"effects":{"set":"plinth"},"shots":[{},{"transition":"blur","camera":{"shift":[0.4,0]}}]}"#).unwrap();
        assert_eq!((s.effects.set.as_str(), s.effects.lighting.as_str(), s.effects.motion_blur), ("plinth", "studio", 0.5));
        assert_eq!((s.shots[0].transition.as_str(), s.shots[1].transition.as_str()), ("cut", "blur"));
        assert_eq!(s.shots[1].camera.shift, [0.4, 0.0]);
        assert_eq!(s.quality, 3);
        // beats: 120 bpm, 4 beats = 2 s
        let s: Scene = serde_json::from_str(r#"{"bpm":120,"shots":[{"beats":4},{"duration":1.5,"camera":{"move":"push"}}]}"#).unwrap();
        assert_eq!((s.shot_dur(0), s.duration(), s.locate(2.5)), (2.0, 3.5, (1, 0.5)));
        assert_eq!(s.shots[1].camera.motion, "push");
        let d: Device = serde_json::from_str(r#"{"move":"turn","rotation":[0,20,0]}"#).unwrap();
        let yaw = |u: f32| d.eval(u, "linear", 0.0, 0.0).rot.to_euler(EulerRot::YXZ).0.to_degrees();
        assert!((yaw(0.0) + 160.0).abs() < 0.1 && (yaw(1.0) - 20.0).abs() < 0.1);
        // push-in: farther at the start, closer at the end
        let c = &s.shots[1].camera;
        assert!(c.eval(0.0, "cine", 0.0, [0.0, 0.0, 1.0]).distance > c.eval(1.0, "cine", 0.0, [0.0, 0.0, 1.0]).distance);
        assert!((bezier(0.16, 1.0, 0.3, 1.0, 0.5) - 0.972).abs() < 0.005);
        assert_eq!((ease_fn("cine", 0.0), ease_fn("cine", 1.0)), (0.0, 1.0));
        // effects animate like tracks; colors blend
        let s: Scene = serde_json::from_str(r##"{"effects":{"dof":[0,8],"light_color":["#000000","#ffffff"],"glint":1},"background":{"colors":["#000000",[[0,"#000000"],[1,"#ffffff"]]]}}"##).unwrap();
        assert_eq!((s.effects.dof.at(0.0, "linear"), s.effects.dof.at(1.0, "linear")), (0.0, 8.0));
        assert_eq!(s.effects.light_color.as_ref().unwrap().lin_at(1.0, "linear"), [1.0; 3]);
        assert_eq!(s.background.colors[1].lin_at(0.5, "linear")[0], 0.5);
        assert_eq!(s.effects.glint.at(0.3, "linear"), 1.0);
    }
}
