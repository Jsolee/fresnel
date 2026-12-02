// Fresnel renderer: SDF raymarched devices and sets, studio lights, post (DoF, motion blur accumulation, bloom, grade).

struct Dev {
  inv_rot: mat4x4<f32>,   // world -> local rotation
  pos: vec4<f32>,         // xyz, w: scale
  half: vec4<f32>,        // body half extents, w: corner radius
  scr: vec4<f32>,         // screen half xy, z: corner radius, w: center y
  uvp: vec4<f32>,         // uv scale x, uv scale y, uv offset y, brightness
  color: vec4<f32>,       // linear rgb, w: model id
  misc: vec4<f32>,        // edge radius, lid angle (rad), texture slot, bound radius
};

struct G {
  cam_pos: vec4<f32>,     // w: time
  cam_right: vec4<f32>,   // w: tan half fov x
  cam_up: vec4<f32>,      // w: tan half fov y
  cam_fwd: vec4<f32>,     // w: device count
  res: vec4<f32>,         // render w, h, output w, h
  bg_a: vec4<f32>,        // w: gradient angle (rad)
  bg_b: vec4<f32>,        // w: kind 0 linear 1 radial 2 aurora 3 rings 4 beams
  glow: vec4<f32>,        // w: strength
  glow_p: vec4<f32>,      // x, y, size
  light: vec4<f32>,       // key dir
  plane: vec4<f32>,       // ground plane n.xyz, offset
  ground: vec4<f32>,      // shadow, reflection, enabled, env intensity
  dof: vec4<f32>,         // focus, aperture, max coc px, enabled
  post: vec4<f32>,        // bloom, threshold, vignette, grain
  post2: vec4<f32>,       // exposure, fade, frame, ss
  set0: vec4<f32>,        // set kind (0 void 1 cyc 2 plinth 3 arch 4 blocks 5 orbs), room radius, floor y, cove radius
  set_col: vec4<f32>,     // set albedo, w: key shadow softness
  prop_col: vec4<f32>,    // prop albedo, w: prop size
  anchor: vec4<f32>,      // hero center, w: plinth top y
  key_pos: vec4<f32>,     // key light position, w: intensity
  key_dir: vec4<f32>,     // key aim, w: cos outer cone
  key_col: vec4<f32>,     // key color, w: cos inner cone
  rim_l: vec4<f32>,       // left rim color x intensity
  rim_r: vec4<f32>,       // right rim color x intensity
  wash: vec4<f32>,        // backdrop wash color x intensity, w: key falloff norm
  wash_pos: vec4<f32>,    // wash light position, w: wash radius
  fill: vec4<f32>,        // ambient fill color x intensity, w: haze
  grade0: vec4<f32>,      // lift, w: saturation
  grade1: vec4<f32>,      // gain, w: contrast
  fx: vec4<f32>,          // jitter px, accumulation scale, dof taps
  trans: vec4<f32>,       // transition blur px, flash, dip, screen protection
  sweep: vec4<f32>,       // glint strip light direction, w: intensity
  bg_c: vec4<f32>,        // third background color, w: motion speed
  bg_d: vec4<f32>,        // fourth background color, w: image opacity
  bg_e: vec4<f32>,        // image position xy, size (frame widths), w: 0 none 1 cover 2 contain
  bd0: vec4<f32>,         // world backdrop plane: normal, offset
  bd1: vec4<f32>,         // backdrop right axis, w: world height of one frame at the backdrop
  bd2: vec4<f32>,         // backdrop origin (the first device), w: 1 when the backdrop lives in the world
  look: vec4<f32>,        // LUT size (0 none), LUT strength, tone map (0 standard 1 agx), HDRI intensity (0 none)
  look2: vec4<f32>,       // HDRI rotation (rad), HDRI top mip
  devs: array<Dev, 4>,
};

@group(0) @binding(0) var<uniform> g: G;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var tex0: texture_2d<f32>;
@group(0) @binding(3) var tex1: texture_2d<f32>;
@group(0) @binding(4) var tex2: texture_2d<f32>;
@group(0) @binding(5) var tex3: texture_2d<f32>;
@group(0) @binding(6) var texbg: texture_2d<f32>;
@group(0) @binding(7) var texhdri: texture_2d<f32>;
@group(0) @binding(8) var texlut: texture_3d<f32>;

// An equirectangular studio HDRI, blurred with roughness through its mips.
fn hdri(d: vec3<f32>, rough: f32) -> vec3<f32> {
  let a = g.look2.x;
  let r = vec3<f32>(d.x * cos(a) - d.z * sin(a), d.y, d.x * sin(a) + d.z * cos(a));
  let uv = vec2<f32>(atan2(r.x, -r.z) / 6.2831853 + 0.5, acos(clamp(r.y, -1.0, 1.0)) / 3.14159265);
  return textureSampleLevel(texhdri, samp, uv, sqrt(rough) * g.look2.y).rgb;
}

struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> VOut {
  let x = f32((vi << 1u) & 2u);
  let y = f32(vi & 2u);
  var o: VOut;
  o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
  o.uv = vec2<f32>(x, y);
  return o;
}

// ---------------------------------------------------------------- SDF

fn sd_rrect(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
  let q = abs(p) - b + vec2<f32>(r);
  return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// Rounded rect (half b, corner r) in xy, extruded to half thickness h, edges rounded by e.
fn sd_slab(p: vec3<f32>, b: vec2<f32>, r: f32, h: f32, e: f32) -> f32 {
  let d2 = sd_rrect(p.xy, b - vec2<f32>(e), max(r - e, 0.001));
  let w = vec2<f32>(d2, abs(p.z) - (h - e));
  return min(max(w.x, w.y), 0.0) + length(max(w, vec2<f32>(0.0))) - e;
}

fn sd_rbox(p: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
  let q = abs(p) - b + vec3<f32>(r);
  return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0) - r;
}

fn sd_cyl(p: vec3<f32>, r: f32, h: f32) -> f32 {
  let d = vec2<f32>(length(p.xy) - r, abs(p.z) - h);
  return min(max(d.x, d.y), 0.0) + length(max(d, vec2<f32>(0.0)));
}

fn model_of(d: Dev) -> i32 { return i32(d.color.w + 0.5); }

fn sd_cyl_y(p: vec3<f32>, r: f32, h: f32, e: f32) -> f32 {
  let d = vec2<f32>(length(p.xz) - r + e, abs(p.y) - h + e);
  return min(max(d.x, d.y), 0.0) + length(max(d, vec2<f32>(0.0))) - e;
}

fn set_kind() -> i32 { return i32(g.set0.x + 0.5); }

// The room: a floor that sweeps into a round wall (a cyclorama), seen from inside.
fn sd_room(p: vec3<f32>) -> f32 {
  let r = g.set0.w;
  let a = g.set0.y - length(p.xz);
  let b = p.y - g.set0.z;
  if (a < r && b < r) { return r - length(vec2<f32>(r - a, r - b)); }
  return min(a, b);
}

fn sd_props(p: vec3<f32>) -> f32 {
  let k = set_kind();
  let s = g.prop_col.w;
  let a = g.anchor.xyz;
  let top = g.anchor.w;
  let fl = g.set0.z;
  var d = 1e9;
  if (k == 2 || k == 3) {
    d = sd_cyl_y(p - vec3<f32>(a.x, (fl + top) * 0.5, a.z), 0.62 * s, (top - fl) * 0.5, 0.03);
  }
  if (k == 3) {
    let q = p - vec3<f32>(a.x, fl, a.z - 1.55 * s);
    let w = 1.15 * s;
    let hs = 2.5 * s;
    let qx = abs(q.x);
    var d2 = max(qx - w, -q.y);
    if (q.y > hs) { d2 = length(vec2<f32>(qx, q.y - hs)) - w; }
    let dd = vec2<f32>(d2, abs(q.z) - 0.1 * s);
    d = min(d, min(max(dd.x, dd.y), 0.0) + length(max(dd, vec2<f32>(0.0))) - 0.01);
  }
  if (k == 4) {
    d = sd_rbox(p - vec3<f32>(a.x, (fl + top) * 0.5, a.z), vec3<f32>(0.78 * s, (top - fl) * 0.5, 0.62 * s), 0.035);
    d = min(d, sd_rbox(p - vec3<f32>(a.x - 1.3 * s, fl + 1.15 * s, a.z - 0.75 * s), vec3<f32>(0.46 * s, 1.15 * s, 0.46 * s), 0.035));
    d = min(d, sd_rbox(p - vec3<f32>(a.x + 1.2 * s, fl + 0.32 * s, a.z + 0.15 * s), vec3<f32>(0.42 * s, 0.32 * s, 0.42 * s), 0.035));
  }
  if (k == 5) {
    d = length(p - (a + vec3<f32>(-1.25, 0.6, -0.35) * s)) - 0.28 * s;
    d = min(d, length(p - (a + vec3<f32>(1.6, 1.0, -1.5) * s)) - 0.16 * s);
    d = min(d, length(p - vec3<f32>(a.x + 2.0 * s, fl + 0.6 * s, a.z - 2.0 * s)) - 0.6 * s);
  }
  return d;
}

fn sd_buttons(p: vec3<f32>, hb: vec3<f32>, model: i32) -> f32 {
  var d = 1e9;
  if (model == 0) {
    d = min(d, sd_rbox(p - vec3<f32>(-hb.x, 0.45, 0.0), vec3<f32>(0.006, 0.032, 0.0125), 0.005));
    d = min(d, sd_rbox(p - vec3<f32>(-hb.x, 0.30, 0.0), vec3<f32>(0.006, 0.055, 0.0125), 0.005));
    d = min(d, sd_rbox(p - vec3<f32>(-hb.x, 0.155, 0.0), vec3<f32>(0.006, 0.055, 0.0125), 0.005));
    d = min(d, sd_rbox(p - vec3<f32>(hb.x, 0.30, 0.0), vec3<f32>(0.006, 0.085, 0.0125), 0.005));
    d = min(d, sd_rbox(p - vec3<f32>(hb.x, -0.17, 0.0), vec3<f32>(0.0035, 0.06, 0.011), 0.003));
  } else if (model == 1) {
    d = min(d, sd_rbox(p - vec3<f32>(hb.x, 0.38, 0.0), vec3<f32>(0.006, 0.045, 0.0125), 0.005));
    d = min(d, sd_rbox(p - vec3<f32>(hb.x, 0.16, 0.0), vec3<f32>(0.006, 0.09, 0.0125), 0.005));
  } else if (model == 2) {
    d = min(d, sd_rbox(p - vec3<f32>(0.62, hb.y, 0.0), vec3<f32>(0.06, 0.005, 0.008), 0.004));
  }
  return d;
}

fn sd_module(p: vec3<f32>, hb: vec3<f32>, model: i32) -> f32 {
  let z = -hb.z;
  if (model == 0) {
    var d = sd_slab(p - vec3<f32>(0.0, 0.545, z), vec2<f32>(0.335, 0.17), 0.1, 0.013, 0.008);
    let lz = z - 0.013;
    d = min(d, sd_cyl(p - vec3<f32>(-0.2, 0.635, lz), 0.066, 0.009) - 0.003);
    d = min(d, sd_cyl(p - vec3<f32>(-0.2, 0.455, lz), 0.066, 0.009) - 0.003);
    d = min(d, sd_cyl(p - vec3<f32>(-0.055, 0.545, lz), 0.066, 0.009) - 0.003);
    return d;
  } else if (model == 1) {
    return sd_slab(p - vec3<f32>(0.0, 0.52, z), vec2<f32>(0.345, 0.085), 0.084, 0.017, 0.014);
  } else if (model == 2) {
    var d = sd_slab(p - vec3<f32>(-0.71, 1.07, z), vec2<f32>(0.11, 0.11), 0.06, 0.008, 0.005);
    d = min(d, sd_cyl(p - vec3<f32>(-0.75, 1.11, z - 0.008), 0.042, 0.004) - 0.002);
    return d;
  }
  return 1e9;
}

// Laptop: local origin at the visual center; hinge sits at q = 0, base extends to +z.
fn laptop_q(p: vec3<f32>) -> vec3<f32> { return p + vec3<f32>(0.0, 0.95, 0.7); }

fn lid_frame(q: vec3<f32>, ang: f32) -> vec3<f32> {
  let a = ang - 1.5707963;
  let c = cos(a);
  let s = sin(a);
  return vec3<f32>(q.x, q.y * c - q.z * s, q.y * s + q.z * c);
}

const KEY_CELL = vec2<f32>(2.66 / 15.0, 0.96 / 6.0);

fn sd_keys(q: vec3<f32>) -> f32 {
  let kb = vec2<f32>(q.x, q.z - 0.62);
  var id = clamp(floor((kb + vec2<f32>(1.33, 0.48)) / KEY_CELL), vec2<f32>(0.0), vec2<f32>(14.0, 5.0));
  var half = KEY_CELL * 0.5 - vec2<f32>(0.016);
  if (id.y == 0.0) { half.y = KEY_CELL.y * 0.3 - 0.016; }
  if (id.y == 5.0 && abs(id.x - 7.0) <= 2.0) {
    // the space bar spans five keys
    id.x = 7.0;
    half.x = KEY_CELL.x * 2.5 - 0.016;
  }
  let f = kb - ((id + 0.5) * KEY_CELL - vec2<f32>(1.33, 0.48));
  return sd_slab(vec3<f32>(f, q.y + 0.0035), half, 0.022, 0.0025, 0.0015);
}

fn sd_base(q: vec3<f32>) -> f32 {
  let base = sd_slab(vec3<f32>(q.x, q.z - 1.106, q.y + 0.05), vec2<f32>(1.563, 1.106), 0.09, 0.05, 0.022);
  if (q.y < -0.02 || q.y > 0.03) { return base; }
  // the keyboard sits in a shallow well, its caps just below the deck
  let well = max(sd_rrect(vec2<f32>(q.x, q.z - 0.62), vec2<f32>(1.345, 0.495), 0.03), -(q.y + 0.006));
  return min(max(base, -well), sd_keys(q));
}

fn sd_lid(l: vec3<f32>) -> f32 {
  return sd_slab(vec3<f32>(l.x, l.y - 1.106, l.z + 0.025), vec2<f32>(1.563, 1.106), 0.09, 0.025, 0.012);
}

fn sd_device(p: vec3<f32>, d: Dev) -> f32 {
  let model = model_of(d);
  if (model == 3) {
    let q = laptop_q(p);
    return min(sd_base(q), sd_lid(lid_frame(q, d.misc.y)));
  }
  let hb = d.half.xyz;
  var s = sd_slab(p, hb.xy, d.half.w, hb.z, d.misc.x);
  if (abs(p.x) > hb.x - 0.03 || abs(p.y) > hb.y - 0.03) { s = min(s, sd_buttons(p, hb, model)); }
  if (p.z < -hb.z + 0.02) { s = min(s, sd_module(p, hb, model)); }
  return s;
}

fn map(p: vec3<f32>) -> vec2<f32> { return map_m(p, 0.05, true); }

// margin: distance below which the exact SDF replaces the bounding-sphere estimate
fn map_m(p: vec3<f32>, margin: f32, room: bool) -> vec2<f32> {
  var best = 1e9;
  var id = -1.0;
  let n = i32(g.cam_fwd.w);
  for (var i = 0; i < n; i++) {
    let d = g.devs[i];
    let c = p - d.pos.xyz;
    let s = d.pos.w;
    var di = length(c) - d.misc.w * s;
    if (di < margin) {
      let lp = (d.inv_rot * vec4<f32>(c, 0.0)).xyz / s;
      di = sd_device(lp, d) * s;
    }
    if (di < best) { best = di; id = f32(i); }
  }
  if (set_kind() > 0) {
    if (room) {
      let dr = sd_room(p);
      if (dr < best) { best = dr; id = 10.0; }
    }
    let dp = sd_props(p);
    if (dp < best) { best = dp; id = 11.0; }
  }
  return vec2<f32>(best, id);
}

fn calc_normal(p: vec3<f32>) -> vec3<f32> {
  let e = vec2<f32>(1.0, -1.0) * 0.0003;
  return normalize(e.xyy * map(p + e.xyy).x + e.yyx * map(p + e.yyx).x +
                   e.yxy * map(p + e.yxy).x + e.xxx * map(p + e.xxx).x);
}

fn march(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec2<f32> {
  var t = 0.02;
  for (var i = 0; i < 240; i++) {
    let h = map(ro + rd * t);
    if (h.x < 0.00012 * t) { return vec2<f32>(t, h.y); }
    t += h.x;
    if (t > tmax) { break; }
  }
  return vec2<f32>(-1.0, -1.0);
}

fn soft_shadow(ro: vec3<f32>, rd: vec3<f32>, k: f32, j: f32, tmax: f32) -> f32 {
  var res = 1.0;
  var t = 0.005 + j * 0.04;
  var ph = 1e10;
  for (var i = 0; i < 96; i++) {
    let h = map_m(ro + rd * t, 1.2, false).x;
    // beyond the margin h is only a bounding-sphere estimate: skip it to avoid sphere-shaped penumbras
    if (h < 1.2) {
      let y = h * h / (2.0 * ph);
      let dd = sqrt(max(h * h - y * y, 0.0));
      res = min(res, k * dd / max(t - y, 1e-4));
    }
    ph = h;
    t += clamp(h, 0.01, 0.18) * (0.85 + 0.3 * j);
    if (res < 0.001 || t > tmax || h > 2.5) { break; }
  }
  res = clamp(res, 0.0, 1.0);
  return res * res * (3.0 - 2.0 * res);
}

fn calc_ao(p: vec3<f32>, n: vec3<f32>, r: f32, k: f32) -> f32 {
  var occ = 0.0;
  var sca = 1.0;
  for (var i = 0; i < 5; i++) {
    let h = 0.004 + r * f32(i);
    occ += (h - map_m(p + n * h, 1.0, true).x) * sca;
    sca *= 0.8;
  }
  return clamp(1.0 - k * occ, 0.0, 1.0);
}

// ---------------------------------------------------------------- lighting

fn softbox(d: vec3<f32>, l: vec3<f32>, size: vec2<f32>, rough: f32) -> f32 {
  let c = dot(d, l);
  if (c <= 0.05) { return 0.0; }
  let upv = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), abs(l.y) > 0.9);
  let rt = normalize(cross(upv, l));
  let up = cross(l, rt);
  let q = vec2<f32>(dot(d, rt), dot(d, up)) / c;
  let blur = 0.02 + rough * rough * 2.0;
  let k = abs(q) - size;
  let f = (1.0 - smoothstep(-blur, blur, k.x)) * (1.0 - smoothstep(-blur, blur, k.y));
  return f / (1.0 + rough * 3.0);
}

const RIGHT_L = vec3<f32>(0.9578, 0.2520, -0.2016);
const LEFT_L = vec3<f32>(-0.9339, 0.2949, -0.2015);
const TOP_L = vec3<f32>(0.0, 0.9578, -0.2873);
const SWEEP_L = vec3<f32>(0.5571, 0.3714, 0.7428);

fn sky_tint() -> vec3<f32> { return mix(g.bg_b.rgb, g.bg_a.rgb, 0.5) * 0.55 + g.glow.rgb * g.glow.w * 0.15; }

// Key: a spot light with a soft cone and inverse-square falloff, normalized to 1 at the subject.
fn key_light(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
  let lv = g.key_pos.xyz - p;
  let d2 = dot(lv, lv);
  let l = lv * inverseSqrt(d2);
  let cone = smoothstep(g.key_dir.w, g.key_col.w, dot(-l, g.key_dir.xyz));
  return g.key_col.rgb * g.key_pos.w * g.wash.w / (d2 + 1.0) * cone * max(dot(n, l), 0.0);
}

fn wash_light(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
  let lv = g.wash_pos.xyz - p;
  let d2 = dot(lv, lv);
  let r2 = g.wash_pos.w * g.wash_pos.w;
  return g.wash.rgb * r2 / (d2 + r2) * max(dot(n, lv * inverseSqrt(d2)), 0.0);
}

fn hemi(n: vec3<f32>) -> vec3<f32> {
  return g.fill.rgb * (0.55 + 0.45 * n.y);
}

// What a mirror sees: the room (or the void's tint) plus the softboxes.
fn env(d: vec3<f32>, rough: f32) -> vec3<f32> {
  let k = g.ground.w;
  var c: vec3<f32>;
  if (g.look.w > 0.0) {
    c = hdri(d, rough) * g.look.w * k;
    if (g.sweep.w > 0.0) {
      c += g.sweep.w * 9.0 * mix(vec3<f32>(1.0), g.key_col.rgb, 0.3) * softbox(d, g.sweep.xyz, vec2<f32>(0.02, 2.2), rough);
    }
    return c;
  }
  if (set_kind() > 0) {
    let room = g.set_col.rgb * (g.fill.rgb + g.key_col.rgb * g.key_pos.w * 0.3);
    c = mix(room * 0.6, room, smoothstep(-0.6, 0.1, d.y)) * mix(1.0, 0.35, smoothstep(0.3, 1.0, d.y));
    c += g.wash.rgb * 0.35 * smoothstep(0.2, 0.9, -d.z);
  } else {
    c = mix(vec3<f32>(0.004), sky_tint() + vec3<f32>(0.025), smoothstep(-0.4, 0.9, d.y)) * k;
  }
  c += k * 5.0 * g.key_col.rgb * min(g.key_pos.w, 2.0) * softbox(d, normalize(g.light.xyz), vec2<f32>(0.55, 0.38), rough);
  c += k * 3.0 * g.rim_r.rgb * softbox(d, RIGHT_L, vec2<f32>(0.14, 1.3), rough);
  c += k * 3.0 * g.rim_l.rgb * softbox(d, LEFT_L, vec2<f32>(0.12, 1.3), rough);
  c += k * 1.4 * g.fill.rgb * softbox(d, TOP_L, vec2<f32>(1.0, 0.09), rough);
  c += k * 1.0 * softbox(d, SWEEP_L, vec2<f32>(0.45, 0.3), rough) * (g.fill.rgb + vec3<f32>(0.3));
  if (set_kind() == 0) {
    // a large, dim card front-left: the soft sheen a studio leaves on glass
    c += k * 0.35 * softbox(d, normalize(vec3<f32>(-0.35, 0.55, 0.76)), vec2<f32>(1.1, 0.8), max(rough, 0.25)) * vec3<f32>(1.0, 0.98, 0.95);
  }
  if (g.sweep.w > 0.0) {
    c += g.sweep.w * 9.0 * mix(vec3<f32>(1.0), g.key_col.rgb, 0.3) * softbox(d, g.sweep.xyz, vec2<f32>(0.02, 2.2), rough);
  }
  return c;
}

fn irradiance(p: vec3<f32>, n: vec3<f32>, sh: f32) -> vec3<f32> {
  let k = g.ground.w;
  if (g.look.w > 0.0) {
    return hdri(n, 1.0) * g.look.w * k + k * 1.7 * key_light(p, n) * sh * 0.5;
  }
  var c = hemi(n) * k;
  if (set_kind() == 0) {
    c += mix(vec3<f32>(0.02), sky_tint() + vec3<f32>(0.06), n.y * 0.5 + 0.5) * k * 0.6;
  }
  c += k * 1.7 * key_light(p, n) * sh;
  c += k * 0.5 * g.rim_r.rgb * max(dot(n, RIGHT_L), 0.0);
  c += k * 0.5 * g.rim_l.rgb * max(dot(n, LEFT_L), 0.0);
  c += wash_light(p, n);
  return c;
}

// ---------------------------------------------------------------- materials

// coat: when set, the reflectance of a coated optic (a lens) instead of the metal / dielectric rule
// cover: 1 on the glass over a display, whose studio reflection is held back so screens stay deep
struct Mat { albedo: vec3<f32>, metal: f32, rough: f32, emit: vec3<f32>, aniso: f32, coat: vec3<f32>, cover: f32 };

fn screen_sample(slot: i32, uv: vec2<f32>, lod: f32) -> vec3<f32> {
  switch slot {
    case 0: { return textureSampleLevel(tex0, samp, uv, lod).rgb; }
    case 1: { return textureSampleLevel(tex1, samp, uv, lod).rgb; }
    case 2: { return textureSampleLevel(tex2, samp, uv, lod).rgb; }
    case 3: { return textureSampleLevel(tex3, samp, uv, lod).rgb; }
    default: { return vec3<f32>(0.0); }
  }
}

fn screen_tex_h(slot: i32) -> f32 {
  switch slot {
    case 0: { return f32(textureDimensions(tex0, 0).y); }
    case 1: { return f32(textureDimensions(tex1, 0).y); }
    case 2: { return f32(textureDimensions(tex2, 0).y); }
    case 3: { return f32(textureDimensions(tex3, 0).y); }
    default: { return 1.0; }
  }
}

// sp: point relative to the screen center (local units). Returns linear emitted color.
fn screen_color(sp: vec2<f32>, d: Dev, t: f32, nov: f32) -> vec3<f32> {
  // screen zoom: centre and factor ride in the rotation's unused 4th column
  let z = max(d.inv_rot[3].z, 1.0);
  let zc = d.inv_rot[3].xy;
  let su = zc.x + (sp.x / d.scr.x * 0.5 + 0.5 - zc.x) / z;
  let sv = zc.y + (0.5 - sp.y / d.scr.y * 0.5 - zc.y) / z;
  let uv = vec2<f32>(0.5 + (su - 0.5) * d.uvp.x, d.uvp.z + sv * d.uvp.y);
  let slot = i32(round(d.misc.z));
  if (slot < 0) {
    return mix(vec3<f32>(0.02, 0.02, 0.035), vec3<f32>(0.09, 0.07, 0.16), sv) * d.uvp.w;
  }
  let pix_world = 2.0 * t * g.cam_up.w / g.res.y;
  let texel_world = 2.0 * d.scr.y * d.pos.w / (screen_tex_h(slot) * d.uvp.y);
  let lod = max(log2(pix_world / texel_world) + 0.5 * log2(1.0 / max(nov, 0.2)) - 0.25 - log2(z), 0.0);
  return screen_sample(slot, uv, lod) * d.uvp.w;
}

fn coverage(dist: f32, pw: f32) -> f32 { return clamp(0.5 - dist / pw, 0.0, 1.0); }

fn mat_phone(lp: vec3<f32>, ln: vec3<f32>, d: Dev, t: f32, nov: f32) -> Mat {
  let model = model_of(d);
  let hb = d.half.xyz;
  let col = d.color.rgb;
  let pw = 2.0 * t * g.cam_up.w / g.res.y / d.pos.w;
  var m: Mat;
  m.emit = vec3<f32>(0.0);
  m.albedo = col;
  m.metal = 1.0;
  m.rough = 0.22;
  // the frame: brushed titanium, polished chamfers where it meets the glass, antenna bands
  let on_face = abs(lp.z) > hb.z - 0.004 && abs(ln.z) > 0.3;
  if (!on_face) {
    m.aniso = 1.0;
    m.rough = 0.26;
    if (abs(ln.z) > 0.25) { m.rough = 0.07; m.aniso = 0.0; m.albedo = col * 1.06 + vec3<f32>(0.015); }
    if (model <= 1) {
      let long_side = abs(ln.x) > 0.6;
      let band = select(abs(abs(lp.x) - (hb.x - 0.13)), abs(abs(lp.y) - (hb.y - 0.17)), long_side);
      if (band < 0.0045 && (long_side || abs(ln.y) > 0.6)) {
        m.albedo = col * 0.42 + vec3<f32>(0.01); m.metal = 0.0; m.rough = 0.45; m.aniso = 0.0;
      }
    }
  }
  if (lp.z < -hb.z + 0.004 && ln.z < -0.3) {
    // frosted back glass: matte, with a fine grain that catches the light
    m.albedo = col * 0.82 * (0.97 + 0.06 * hash12(lp.xy * 3700.0));
    m.metal = 0.0;
    m.rough = 0.38;
    var lenses = array<vec3<f32>, 3>(vec3<f32>(9.0), vec3<f32>(9.0), vec3<f32>(9.0));
    if (model == 0) {
      if (sd_rrect(lp.xy - vec2<f32>(0.0, 0.545), vec2<f32>(0.335, 0.17), 0.1) < 0.0) {
        m.albedo = col; m.metal = 1.0; m.rough = 0.26;
      }
      lenses = array<vec3<f32>, 3>(vec3<f32>(-0.2, 0.635, 0.069), vec3<f32>(-0.2, 0.455, 0.069), vec3<f32>(-0.055, 0.545, 0.069));
      // the flash diffuser is itself a tiny Fresnel lens; LiDAR and the mic beside it
      let fl = length(lp.xy - vec2<f32>(0.1, 0.63));
      if (fl < 0.022) { m.albedo = vec3<f32>(0.92, 0.86, 0.72) * (0.86 + 0.14 * sin(fl * 900.0)); m.metal = 0.0; m.rough = 0.32; }
      if (length(lp.xy - vec2<f32>(0.1, 0.46)) < 0.017) { m.albedo = vec3<f32>(0.005); m.metal = 0.0; m.rough = 0.05; m.coat = vec3<f32>(0.05, 0.03, 0.06); }
      if (length(lp.xy - vec2<f32>(0.1, 0.545)) < 0.0045) { m.albedo = vec3<f32>(0.01); m.metal = 0.0; m.rough = 0.6; }
    } else if (model == 1) {
      if (abs(lp.y - 0.52) < 0.085) {
        // a polished metal visor holding a black glass window
        m.albedo = col * 0.7 + vec3<f32>(0.05); m.metal = 1.0; m.rough = 0.1;
        if (sd_rrect(lp.xy - vec2<f32>(-0.05, 0.52), vec2<f32>(0.24, 0.058), 0.058) < 0.0) {
          m.albedo = vec3<f32>(0.006); m.metal = 0.0; m.rough = 0.03;
        }
        if (length(lp.xy - vec2<f32>(0.255, 0.52)) < 0.016) { m.albedo = vec3<f32>(0.92, 0.86, 0.72); m.metal = 0.0; m.rough = 0.32; }
      }
      lenses = array<vec3<f32>, 3>(vec3<f32>(-0.2, 0.52, 0.045), vec3<f32>(-0.07, 0.52, 0.045), vec3<f32>(0.06, 0.52, 0.03));
    } else if (model == 2) {
      lenses[0] = vec3<f32>(-0.75, 1.11, 0.044);
      if (length(lp.xy - vec2<f32>(-0.67, 1.11)) < 0.022) { m.albedo = vec3<f32>(0.005); m.metal = 0.0; m.rough = 0.05; m.coat = vec3<f32>(0.05, 0.03, 0.06); }
      let fl = length(lp.xy - vec2<f32>(-0.67, 1.03));
      if (fl < 0.016) { m.albedo = vec3<f32>(0.92, 0.86, 0.72) * (0.86 + 0.14 * sin(fl * 900.0)); m.metal = 0.0; m.rough = 0.32; }
      if (length(lp.xy - vec2<f32>(-0.75, 1.03)) < 0.004) { m.albedo = vec3<f32>(0.01); m.metal = 0.0; m.rough = 0.6; }
    }
    for (var i = 0; i < 3; i++) {
      let dl = length(lp.xy - lenses[i].xy);
      let r = lenses[i].z;
      if (dl < r) {
        let f = dl / r;
        m.aniso = 0.0;
        if (f > 0.86) {
          // polished ring
          m.albedo = col * 0.85 + vec3<f32>(0.06); m.metal = 1.0; m.rough = 0.07;
        } else if (f > 0.8) {
          // black gasket
          m.albedo = vec3<f32>(0.01); m.metal = 0.0; m.rough = 0.5;
        } else {
          // sapphire over the lens stack: deep black, element rings, and a coated purple-green reflection
          m.metal = 0.0; m.rough = 0.02;
          let rings = smoothstep(0.025, 0.0, abs(f - 0.63)) * 0.6 + smoothstep(0.02, 0.0, abs(f - 0.43)) * 0.4 + smoothstep(0.015, 0.0, abs(f - 0.3)) * 0.3;
          m.albedo = vec3<f32>(0.003, 0.003, 0.006) + vec3<f32>(0.035, 0.035, 0.045) * rings;
          m.coat = mix(vec3<f32>(0.07, 0.035, 0.11), vec3<f32>(0.03, 0.09, 0.06), smoothstep(0.15, 0.75, f));
          if (f < 0.24) { m.albedo = vec3<f32>(0.0); }
        }
      }
    }
  } else if (lp.z > hb.z - 0.004 && ln.z > 0.3) {
    m.albedo = vec3<f32>(0.004);
    m.metal = 0.0;
    m.rough = 0.03;
    m.cover = 1.0;
    let sp = lp.xy - vec2<f32>(0.0, d.scr.w);
    let ds = sd_rrect(sp, d.scr.xy, d.scr.z);
    if (ds < pw) {
      var cut = 1.0;
      if (model == 0) { cut = sd_rrect(sp - vec2<f32>(0.0, d.scr.y - 0.05), vec2<f32>(0.066, 0.0195), 0.0195); }
      else if (model == 1) { cut = length(sp - vec2<f32>(0.0, d.scr.y - 0.045)) - 0.017; }
      m.emit = screen_color(sp, d, t, nov) * coverage(ds, pw) * (1.0 - coverage(cut, pw));
    }
  }
  return m;
}

fn mat_laptop(lp: vec3<f32>, ln: vec3<f32>, d: Dev, t: f32, nov: f32) -> Mat {
  let q = laptop_q(lp);
  let ang = d.misc.y;
  let l = lid_frame(q, ang);
  let lnl = lid_frame(ln, ang);
  let col = d.color.rgb;
  let pw = 2.0 * t * g.cam_up.w / g.res.y / d.pos.w;
  var m: Mat;
  m.emit = vec3<f32>(0.0);
  m.albedo = col;
  m.metal = 1.0;
  m.rough = 0.3;
  if (sd_lid(l) < sd_base(q)) {
    if (l.z > -0.006 && lnl.z > 0.3) {
      m.albedo = vec3<f32>(0.004);
      m.metal = 0.0;
      m.rough = 0.05;
      m.cover = 1.0;
      let sp = vec2<f32>(l.x, l.y - d.scr.w);
      let ds = sd_rrect(sp, d.scr.xy, d.scr.z);
      if (ds < pw) {
        let cut = sd_rrect(sp - vec2<f32>(0.0, d.scr.y), vec2<f32>(0.105, 0.06), 0.025);
        m.emit = screen_color(sp, d, t, nov) * coverage(ds, pw) * (1.0 - coverage(cut, pw));
      }
    }
  } else if (q.y > -0.009 && ln.y > 0.3) {
    let kb = vec2<f32>(q.x, q.z - 0.62);
    if (sd_keys(q) < 0.001) {
      m.albedo = vec3<f32>(0.01); m.metal = 0.0; m.rough = 0.55;
    } else if (sd_rrect(kb, vec2<f32>(1.345, 0.495), 0.03) < 0.0) {
      m.albedo = col * 0.45; m.rough = 0.42;
    } else if (abs(abs(q.x) - 1.45) < 0.065 && abs(kb.y) < 0.46) {
      // speaker grilles: a field of tiny holes, averaged out once they shrink below a pixel
      let hole = smoothstep(0.3, 0.2, length(fract(vec2<f32>(q.x, q.z) * 70.0) - 0.5));
      m.albedo = col * mix(1.0, 0.2, mix(hole, 0.25, smoothstep(0.004, 0.012, pw)));
    }
    let tp = sd_rrect(vec2<f32>(q.x, q.z - 1.66), vec2<f32>(0.62, 0.39), 0.05);
    if (tp < 0.0) { m.rough = 0.18; m.albedo = col * 0.95; }
    else if (tp < 0.006) { m.albedo = col * 0.7; }
  }
  return m;
}

fn shade(p: vec3<f32>, rd: vec3<f32>, di: i32, t: f32, full: bool, j: f32) -> vec4<f32> {
  let d = g.devs[di];
  let n = calc_normal(p);
  let lp = (d.inv_rot * vec4<f32>(p - d.pos.xyz, 0.0)).xyz / d.pos.w;
  let ln = (d.inv_rot * vec4<f32>(n, 0.0)).xyz;
  let nov = max(dot(n, -rd), 0.001);
  var m: Mat;
  if (model_of(d) == 3) { m = mat_laptop(lp, ln, d, t, nov); } else { m = mat_phone(lp, ln, d, t, nov); }
  var sh = 1.0;
  var occ = 1.0;
  if (full) {
    let lv = g.key_pos.xyz - p;
    sh = soft_shadow(p + n * 0.003, normalize(lv), g.set_col.w * 1.5, j, length(lv));
    occ = calc_ao(p, n, 0.03, 3.0);
  }
  // dark metals (space black titanium) still reflect about a sixth of the light
  var f0 = mix(vec3<f32>(0.04), max(m.albedo, vec3<f32>(0.16)), m.metal);
  if (dot(m.coat, vec3<f32>(1.0)) > 0.0) { f0 = vec3<f32>(0.04) + m.coat; }
  let fr = f0 + (max(vec3<f32>(1.0 - m.rough), f0) - f0) * pow(1.0 - nov, 5.0);
  let r = reflect(rd, n);
  var envc: vec3<f32>;
  if (m.aniso > 0.0) {
    // brushed metal: the reflection smears along the frame's length
    let tw = vec3<f32>(d.inv_rot[0][1], d.inv_rot[1][1], d.inv_rot[2][1]);
    let t = normalize(tw - n * dot(tw, n) + vec3<f32>(1e-5));
    let s = 0.32 * m.aniso;
    // the studio smears along the frame; the far backdrop is looked up once
    envc = (env(normalize(r - t * s), m.rough) + env(r, m.rough * 0.5) * 2.0 + env(normalize(r + t * s), m.rough)) * 0.25 + backdrop_refl(p, r, m.rough);
  } else {
    envc = env_at(p, r, m.rough);
  }
  var spec = envc * fr * occ * mix(0.55, 1.0, sh);
  if (m.cover > 0.0) {
    // a screen keeps its blacks: the studio shows on it as a soft sheen (sharp strip lights would read as
    // stripes across the app), and the glint still crosses it
    var glint = vec3<f32>(0.0);
    if (g.sweep.w > 0.0) { glint = g.sweep.w * 9.0 * mix(vec3<f32>(1.0), g.key_col.rgb, 0.3) * softbox(r, g.sweep.xyz, vec2<f32>(0.02, 2.2), m.rough) * fr; }
    spec = env_at(p, r, 0.45) * fr * occ * 0.15 + glint * 0.6;
  }
  let diff = (1.0 - m.metal) * m.albedo * irradiance(p, n, sh) * occ * (vec3<f32>(1.0) - fr);
  let mask = select(0.0, 1.0, dot(m.emit, vec3<f32>(1.0)) > 0.0);
  return vec4<f32>(diff + spec + m.emit * (vec3<f32>(1.0) - fr) / 0.96, mask);
}

fn set_albedo(id: i32) -> vec3<f32> {
  if (id == 11) { return g.prop_col.rgb; }
  return g.set_col.rgb;
}

// Set and props without reflections (used inside reflections).
fn shade_set_simple(p: vec3<f32>, id: i32) -> vec3<f32> {
  let n = calc_normal(p);
  return set_albedo(id) * (key_light(p, n) * 1.7 + wash_light(p, n) + hemi(n)) * g.ground.w;
}

fn shade_set(p: vec3<f32>, rd: vec3<f32>, id: i32, t: f32, j: f32) -> vec3<f32> {
  let n = calc_normal(p);
  let lv = g.key_pos.xyz - p;
  let sh = soft_shadow(p + n * 0.004, normalize(lv), g.set_col.w, j, length(lv));
  let oc = calc_ao(p, n, 0.09, 1.5);
  let alb = set_albedo(id);
  var col = alb * (key_light(p, n) * 1.7 * sh + wash_light(p, n) + hemi(n) * oc) * g.ground.w;
  if (id == 11) {
    let r = reflect(rd, n);
    col += env(r, 0.45) * 0.04 * oc;
  }
  if (id == 10 && n.y > 0.9 && g.ground.y > 0.0) {
    let r = reflect(rd, n);
    let rh = march(p + n * 0.004, r, 30.0);
    var rc = vec3<f32>(0.0);
    if (rh.x > 0.0) {
      let q = p + r * rh.x;
      if (rh.y < 9.5) { rc = shade(q, r, i32(rh.y), t + rh.x, false, j).rgb; } else { rc = shade_set_simple(q, i32(rh.y)); }
    }
    let fres = 0.25 + 0.75 * pow(1.0 - max(dot(n, -rd), 0.0), 3.0);
    col = mix(col, rc, g.ground.y * fres);
  }
  return col;
}

// Drifting fields of light in the second to fourth colors over the first (Apple-style wallpaper).
fn bg_aurora(p: vec2<f32>, t: f32) -> vec3<f32> {
  let k = t * 0.22 * g.bg_c.w;
  let a = vec2<f32>(0.30 * sin(k * 1.1 + 0.4), -0.20 + 0.20 * cos(k * 0.9));
  let b = vec2<f32>(-0.34 * cos(k * 0.8 + 1.7), 0.16 * sin(k * 1.3 + 0.6));
  let c = vec2<f32>(0.24 * sin(k * 0.7 + 2.9), 0.30 + 0.12 * cos(k * 1.2 + 2.0));
  var col = g.bg_a.rgb;
  col += g.bg_b.rgb * exp(-dot(p - a, p - a) / 0.10);
  col += g.bg_c.rgb * exp(-dot(p - b, p - b) / 0.13);
  col += g.bg_d.rgb * exp(-dot(p - c, p - c) / 0.08);
  return col;
}

// A giant Fresnel lens behind the subject: concentric facets catching a light that circles slowly.
fn bg_rings(p: vec2<f32>, t: f32) -> vec3<f32> {
  let r = length(p);
  let period = 0.052;
  let f = fract(r / period);
  let ang = atan2(p.y, p.x);
  let face = 0.5 + 0.5 * cos(ang - (2.2 + t * 0.3 * g.bg_c.w));
  let lit = pow(face, 2.0);
  let edge = smoothstep(0.86, 0.995, f) * (1.0 - smoothstep(0.995, 1.0, f));
  let fall = exp(-r * 1.4);
  var col = g.bg_a.rgb;
  col += g.bg_b.rgb * (f * f * 0.55 + edge * 1.8) * lit * fall;
  col += g.bg_c.rgb * pow(face, 8.0) * exp(-r * 2.6) * 0.8;
  col += g.bg_d.rgb * (1.0 - lit) * edge * 0.5 * fall;
  return col;
}

// Stage light shafts fanning down from above.
fn bg_beams(uv: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
  var col = g.bg_a.rgb;
  let y = uv.y;
  for (var i = 0; i < 5; i++) {
    let fi = f32(i);
    let x0 = (fi - 2.0) * 0.16 + 0.03 * sin(t * 0.25 * g.bg_c.w + fi * 1.9);
    let spread = (fi - 2.0) * 0.22;
    let x = (uv.x - 0.5) * aspect - (x0 + spread * y);
    let w = 0.035 + 0.09 * y;
    let beam = exp(-x * x / (w * w)) * (1.0 - smoothstep(0.1, 1.05, y)) * (0.6 + 0.4 * sin(fi * 2.3 + 1.0));
    col += select(g.bg_b.rgb, g.bg_c.rgb, i % 2 == 1) * beam * 0.9;
  }
  return col;
}

// Distance along a ray to the world backdrop (negative when it misses).
fn backdrop_t(ro: vec3<f32>, rd: vec3<f32>) -> f32 {
  let den = dot(rd, g.bd0.xyz);
  if (g.bd2.w < 0.5 || den > -1e-4) { return -1.0; }
  return -(dot(ro, g.bd0.xyz) + g.bd0.w) / den;
}

// Frame-like coordinates (0..1, y down) of a point on the backdrop, centred on the first device.
fn backdrop_uv(p: vec3<f32>) -> vec2<f32> {
  let aspect = g.res.x / g.res.y;
  let o = p - g.bd2.xyz;
  let q = vec2<f32>(dot(o, g.bd1.xyz), -o.y) / g.bd1.w;
  return vec2<f32>(q.x / aspect + 0.5, q.y + 0.5);
}

// The backdrop as a reflection sees it (blurred toward its mean when rough). It is a wall about
// twice the frame, not an infinite plane: rays that leave it upward or sideways see the studio.
fn backdrop_refl(p: vec3<f32>, d: vec3<f32>, rough: f32) -> vec3<f32> {
  let t = backdrop_t(p, d);
  if (t <= 0.0) { return vec3<f32>(0.0); }
  let uv = backdrop_uv(p + d * t);
  let edge = max(abs(uv.x - 0.5) * g.res.x / g.res.y, abs(uv.y - 0.5));
  let fade = 1.0 - smoothstep(0.7, 1.2, edge);
  if (fade <= 0.0) { return vec3<f32>(0.0); }
  let mean = g.bg_a.rgb + 0.35 * (g.bg_b.rgb + g.bg_c.rgb + g.bg_d.rgb);
  let k = clamp(rough * 2.5, 0.0, 1.0);
  if (k > 0.99) { return mean * 0.9 * fade; }
  return mix(background(uv), mean, k) * 0.9 * fade;
}

// What a reflection sees: the studio, plus the backdrop when the ray reaches it.
fn env_at(p: vec3<f32>, d: vec3<f32>, rough: f32) -> vec3<f32> {
  return env(d, rough) + backdrop_refl(p, d, rough);
}

fn background(uv: vec2<f32>) -> vec3<f32> {
  let aspect = g.res.x / g.res.y;
  let kind = i32(g.bg_b.w + 0.5);
  let t = g.cam_pos.w;
  let p = (uv - g.glow_p.xy) * vec2<f32>(aspect, 1.0);
  var c: vec3<f32>;
  if (kind == 2) {
    c = bg_aurora(p, t);
  } else if (kind == 3) {
    c = bg_rings(p, t);
  } else if (kind == 4) {
    c = bg_beams(uv, aspect, t);
  } else if (kind == 1) {
    let r = clamp(length((uv - vec2<f32>(0.5, 0.45)) * vec2<f32>(aspect, 1.0)) * 1.3, 0.0, 1.0);
    c = mix(g.bg_a.rgb, g.bg_b.rgb, r * r * (3.0 - 2.0 * r));
  } else {
    let dir = vec2<f32>(sin(g.bg_a.w), -cos(g.bg_a.w));
    let s = clamp(dot(uv - 0.5, dir) / (0.5 * (abs(dir.x) + abs(dir.y))) * 0.5 + 0.5, 0.0, 1.0);
    c = mix(g.bg_a.rgb, g.bg_b.rgb, s * s * (3.0 - 2.0 * s));
  }
  if (kind < 2) {
    let gd = (uv - g.glow_p.xy) * vec2<f32>(aspect, 1.0);
    c += g.glow.rgb * g.glow.w * exp(-dot(gd, gd) / max(g.glow_p.z * g.glow_p.z, 1e-4));
  }
  // image layer: a photo that covers the frame, or a graphic (a logo, a word) placed behind the devices
  let fit = i32(g.bg_e.w + 0.5);
  if (fit > 0) {
    let td = vec2<f32>(textureDimensions(texbg, 0));
    let ta = td.x / td.y;
    var q: vec2<f32>;
    if (fit == 1) {
      q = uv - 0.5;
      if (ta > aspect) { q.x *= aspect / ta; } else { q.y *= ta / aspect; }
      q += 0.5;
    } else {
      let w = g.bg_e.z;
      q = (uv - g.bg_e.xy) * vec2<f32>(1.0 / w, ta / (w * aspect)) + 0.5;
    }
    if (all(q >= vec2<f32>(0.0)) && all(q <= vec2<f32>(1.0))) {
      let im = textureSampleLevel(texbg, samp, q, 0.0);
      c = mix(c, im.rgb, im.a * g.bg_d.w);
    }
  }
  return c;
}

@fragment
fn fs_scene(in: VOut) -> @location(0) vec4<f32> {
  let ndc = vec2<f32>(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0) + g.fx.xy * vec2<f32>(2.0 / g.res.x, -2.0 / g.res.y);
  let rd = normalize(g.cam_fwd.xyz + ndc.x * g.cam_right.w * g.cam_right.xyz + ndc.y * g.cam_up.w * g.cam_up.xyz);
  let ro = g.cam_pos.xyz;
  let j = hash12(in.pos.xy + vec2<f32>(g.post2.z * 7.0 + g.fx.x * 13.0, g.fx.y * 17.0));
  var col: vec3<f32>;
  var depth = 1000.0;
  var mask = 0.0;
  if (set_kind() > 0) {
    let h = march(ro, rd, 90.0);
    col = g.fill.rgb * 0.25;
    if (h.x > 0.0) {
      let p = ro + rd * h.x;
      if (h.y < 9.5) {
        let sc = shade(p, rd, i32(h.y), h.x, true, 0.0);
        col = sc.rgb;
        mask = sc.a;
      } else {
        col = shade_set(p, rd, i32(h.y), h.x, j);
      }
      depth = h.x;
    }
  } else {
    var tp = -1.0;
    if (g.ground.z > 0.5) {
      let den = dot(rd, g.plane.xyz);
      if (den < -1e-4) { tp = -(dot(ro, g.plane.xyz) + g.plane.w) / den; }
    }
    var tmax = 80.0;
    if (tp > 0.0) { tmax = tp; }
    let h = march(ro, rd, tmax);
    col = background(in.uv);
    var tb = -1.0;
    if (g.bd2.w > 0.5) {
      tb = backdrop_t(ro, rd);
      if (tb > 0.0) { col = background(backdrop_uv(ro + rd * tb)); } else { col = g.bg_a.rgb; }
    }
    if (h.x > 0.0) {
      let sc = shade(ro + rd * h.x, rd, i32(h.y), h.x, true, 0.0);
      col = sc.rgb;
      mask = sc.a;
      depth = h.x;
    } else if (tp > 0.0) {
      let pp = ro + rd * tp;
      let n = g.plane.xyz;
      let sh = soft_shadow(pp + n * 0.002, normalize(g.light.xyz), 5.0, j, 15.0);
      let oc = calc_ao(pp, n, 0.12, 1.3);
      let shadow = clamp((1.0 - sh) * 0.8 + (1.0 - oc) * 0.9, 0.0, 1.0) * g.ground.x;
      col *= 1.0 - shadow;
      if (g.ground.y > 0.0) {
        let rr = reflect(rd, n);
        let rh = march(pp + n * 0.003, rr, 15.0);
        if (rh.x > 0.0) {
          let rc = shade(pp + rr * rh.x, rr, i32(rh.y), tp + rh.x, false, j).rgb;
          col = mix(col, rc, g.ground.y * exp(-rh.x * 1.5));
        }
      }
      depth = tp;
    } else if (tb > 0.0) {
      depth = tb;
    }
  }
  // haze: the key's beam made visible, plus a little depth fog
  if (g.fill.w > 0.0) {
    let tend = min(depth, 40.0);
    var acc = vec3<f32>(0.0);
    for (var i = 0; i < 24; i++) {
      let ps = ro + rd * ((f32(i) + j) / 24.0 * tend);
      let lv = g.key_pos.xyz - ps;
      let d2 = dot(lv, lv);
      let l = lv * inverseSqrt(d2);
      let cone = smoothstep(g.key_dir.w, g.key_col.w, dot(-l, g.key_dir.xyz));
      acc += g.key_col.rgb * g.key_pos.w * g.wash.w / (d2 + 1.0) * cone;
    }
    col += acc * tend / 24.0 * g.fill.w * 0.02;
    col = mix(col, g.fill.rgb * 0.5, 1.0 - exp(-tend * g.fill.w * 0.012));
  }
  return vec4<f32>(col, select(depth, -depth, mask > 0.5));
}

// ---------------------------------------------------------------- post

fn coc(depth_signed: f32) -> f32 {
  let depth = abs(depth_signed);
  let c = clamp(g.dof.y * abs(1.0 - g.dof.x / max(depth, 0.01)) * g.res.y / 1000.0, 0.0, g.dof.z);
  return max(c, min(g.trans.x, g.dof.z));
}

@fragment
fn fs_dof(in: VOut) -> @location(0) vec4<f32> {
  let c0 = textureSampleLevel(tex0, samp, in.uv, 0.0);
  if (g.dof.w < 0.5 && g.trans.x <= 0.0) { return c0; }
  let px = 1.0 / vec2<f32>(textureDimensions(tex0, 0));
  let coc0 = coc(c0.a);
  var wsum = 1.0 / max(coc0 * coc0, 1.0);
  var acc = c0.rgb * wsum;
  let taps = max(g.fx.w, 8.0);
  // rotate the pattern per subframe and pixel so accumulated subframes average into smooth bokeh
  let spin = (g.fx.x + g.fx.y * 1.7) * 6.2831 + hash12(in.pos.xy) * 6.2831 * step(0.5, 1.0 - g.fx.z);
  for (var i = 0; i < 80; i++) {
    if (f32(i) >= taps) { break; }
    let fi = f32(i) + 0.5;
    let r = sqrt(fi / taps) * g.dof.z;
    let a = fi * 2.39996323 + spin;
    let s = textureSampleLevel(tex0, samp, in.uv + vec2<f32>(cos(a), sin(a)) * r * px, 0.0);
    let cs = coc(s.a);
    var cov = cs;
    if (abs(s.a) > abs(c0.a)) { cov = min(cs, coc0); }
    let w = clamp(cov - r + 1.0, 0.0, 1.0) / max(cov * cov, 1.0);
    acc += s.rgb * w;
    wsum += w;
  }
  return vec4<f32>(acc / wsum, c0.a);
}

// Adds one subframe into the accumulation target (additive blend).
@fragment
fn fs_accum(in: VOut) -> @location(0) vec4<f32> {
  return textureSampleLevel(tex0, samp, in.uv, 0.0);
}

@fragment
fn fs_bright(in: VOut) -> @location(0) vec4<f32> {
  let px = 1.0 / vec2<f32>(textureDimensions(tex0, 0));
  var c = textureSampleLevel(tex0, samp, in.uv + vec2<f32>(-1.0, -1.0) * px, 0.0).rgb;
  c += textureSampleLevel(tex0, samp, in.uv + vec2<f32>(1.0, -1.0) * px, 0.0).rgb;
  c += textureSampleLevel(tex0, samp, in.uv + vec2<f32>(-1.0, 1.0) * px, 0.0).rgb;
  c += textureSampleLevel(tex0, samp, in.uv + vec2<f32>(1.0, 1.0) * px, 0.0).rgb;
  c *= 0.25 * g.fx.z;
  let l = max(c.r, max(c.g, c.b));
  return vec4<f32>(c * max(l - g.post.y, 0.0) / max(l, 1e-4), 1.0);
}

fn blur(uv: vec2<f32>, dir: vec2<f32>) -> vec4<f32> {
  let px = dir / vec2<f32>(textureDimensions(tex0, 0));
  var acc = vec3<f32>(0.0);
  var ws = 0.0;
  for (var i = -14; i <= 14; i++) {
    let x = f32(i);
    let w = exp(-x * x / 60.0);
    acc += textureSampleLevel(tex0, samp, uv + px * x, 0.0).rgb * w;
    ws += w;
  }
  return vec4<f32>(acc / ws, 1.0);
}

@fragment fn fs_blur_h(in: VOut) -> @location(0) vec4<f32> { return blur(in.uv, vec2<f32>(1.0, 0.0)); }
@fragment fn fs_blur_v(in: VOut) -> @location(0) vec4<f32> { return blur(in.uv, vec2<f32>(0.0, 1.0)); }

fn hash12(p: vec2<f32>) -> f32 {
  var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
  let lo = c * 12.92;
  let hi = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
  return select(hi, lo, c <= vec3<f32>(0.0031308));
}

fn grade(c: vec3<f32>) -> vec3<f32> {
  var x = c * g.grade1.rgb + g.grade0.rgb;
  let lum = dot(x, vec3<f32>(0.2126, 0.7152, 0.0722));
  x = max(mix(vec3<f32>(lum), x, g.grade0.w), vec3<f32>(0.0));
  return 0.18 * pow(x / 0.18, vec3<f32>(g.grade1.w));
}

// AgX (Sobotka), minimal fit: highlights desaturate and roll to white like film.
fn agx(c: vec3<f32>) -> vec3<f32> {
  let inset = mat3x3<f32>(0.842479062253094, 0.0423282422610123, 0.0423756549057051,
                          0.0784335999999992, 0.878468636469772, 0.0784336,
                          0.0792237451477643, 0.0791661274605434, 0.879142973793104);
  let outset = mat3x3<f32>(1.19687900512017, -0.0528968517574562, -0.0529716355144438,
                           -0.0980208811401368, 1.15190312990417, -0.0980434501171241,
                           -0.0990297440797205, -0.0989611768448433, 1.15107367264116);
  let lo = -12.47393;
  let hi = 4.026069;
  var v = inset * max(c, vec3<f32>(1e-10));
  v = (clamp(log2(v), vec3<f32>(lo), vec3<f32>(hi)) - lo) / (hi - lo);
  let v2 = v * v;
  let v4 = v2 * v2;
  v = 15.5 * v4 * v2 - 40.14 * v4 * v + 31.96 * v4 - 6.868 * v2 * v + 0.4298 * v2 + 0.1191 * v - 0.00232;
  v = outset * v;
  return pow(max(v, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn shoulder(c: vec3<f32>) -> vec3<f32> {
  let s = 0.92;
  let x = max(c - vec3<f32>(s), vec3<f32>(0.0));
  return min(c, vec3<f32>(s)) + (1.0 - s) * (vec3<f32>(1.0) - exp(-x / (1.0 - s)));
}

@fragment
fn fs_comp(in: VOut) -> @location(0) vec4<f32> {
  let a = textureSampleLevel(tex0, samp, in.uv, 0.0);
  var c = a.rgb * g.fx.z;
  c += textureSampleLevel(tex1, samp, in.uv, 0.0).rgb * g.post.x;
  c *= g.post2.x;
  // the app's own screen keeps its colors: the grade skips it
  c = mix(grade(c), c, select(0.0, g.trans.w, a.a < 0.0));
  let v = length(in.uv - 0.5) * 1.414;
  c *= 1.0 - g.post.z * smoothstep(0.25, 1.15, v);
  var tm = shoulder(max(c, vec3<f32>(0.0)));
  // AgX on the scene; the app's screen keeps the plain curve so its colors stay true
  if (g.look.z > 0.5) { tm = mix(agx(c * 1.6), tm, select(0.0, g.trans.w, a.a < 0.0)); }
  var s = to_srgb(clamp(tm, vec3<f32>(0.0), vec3<f32>(1.0)));
  // the brand's LUT, on the display-referred image
  if (g.look.x > 1.5) {
    let n = g.look.x;
    let l = textureSampleLevel(texlut, samp, s * ((n - 1.0) / n) + vec3<f32>(0.5 / n), 0.0).rgb;
    s = mix(s, l, g.look.y);
  }
  let n = hash12(in.pos.xy + vec2<f32>(g.post2.z * 17.0, g.post2.z * 31.0)) - 0.5;
  s += vec3<f32>(n) * (g.post.w * 0.12 + 1.5 / 255.0);
  s = mix(s, vec3<f32>(1.0), g.trans.y);
  s *= g.post2.y * (1.0 - g.trans.z);
  return vec4<f32>(clamp(s, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
