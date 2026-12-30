struct Frame {
  vp: mat4x4f, shadow: mat4x4f, kb_inv: mat4x4f,
  eye: vec4f, light: vec4f, table: vec4f,
  // ніч, сила підсвітки, півширина карти тіней у мм, номер еталонної точки
  a: vec4f,
};
struct Inst { model: mat4x4f, color: vec4f, emit: vec4f, hi: vec4f, tint: vec4f, tex: vec4f, misc: vec4f, flags: u32, ao: u32, p0: u32, p1: u32 };
@group(0) @binding(0) var<uniform> F: Frame;
@group(0) @binding(1) var<storage, read> inst: array<Inst>;
@group(0) @binding(2) var<storage, read> baked: array<vec4u>;
@group(0) @binding(3) var atlas: texture_2d<f32>;
@group(0) @binding(4) var smp: sampler;
@group(0) @binding(5) var shadow_map: texture_depth_2d;
@group(0) @binding(6) var cmp: sampler_comparison;
@group(0) @binding(7) var glow: texture_2d<f32>;
@group(0) @binding(8) var glow_smp: sampler;

const GROUND = 1u; const TEX = 2u; const MASK = 4u; const GLOW = 8u;
const RANGE = 2000.;
const NEAR = 12; const TAPS = 18;

struct V { @builtin(position) clip: vec4f, @location(0) pos: vec3f, @location(1) nor: vec3f, @location(2) uv: vec2f, @location(3) local: vec3f, @location(4) sky: vec4f, @location(5) @interpolate(flat) id: u32 };

fn unpack(i: u32) -> vec4f {
  let b = baked[i];
  let day = vec4f(unpack2x16float(b.x), unpack2x16float(b.y)); let dark = vec4f(unpack2x16float(b.z), unpack2x16float(b.w));
  return mix(day, dark, F.a.x);
}
@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) id: u32, @location(0) pos: vec3f, @location(1) nor: vec3f, @location(2) uv: vec2f) -> V {
  let I = inst[id];
  let w = I.model * vec4f(pos, 1.);
  var o: V;
  o.clip = F.vp * w; o.pos = w.xyz; o.nor = (I.model * vec4f(nor, 0.)).xyz; o.uv = uv; o.local = pos; o.id = id;
  o.sky = unpack(I.ao + vi);
  return o;
}

fn ign(p: vec2f) -> f32 { return fract(52.9829189 * fract(dot(p, vec2f(.06711056, .00583715)))); }
fn disk(i: i32, n: f32, a: f32) -> vec2f { let r = sqrt((f32(i) + .5) / n); let t = f32(i) * 2.39996323 + a; return vec2f(cos(t), sin(t)) * r; }
/// Тінь від лампи скінченного розміру: що далі затуляє, то м'якша межа.
fn key_shadow(pos: vec3f, n: vec3f, frag: vec2f) -> f32 {
  let q = F.shadow * vec4f(pos + n * .45, 1.);
  let uv = q.xy * vec2f(.5, -.5) + .5;
  if (any(uv < vec2f(0.)) || any(uv > vec2f(1.))) { return 1.; }
  let mm = .5 / F.a.z; let a = ign(frag) * 6.2831853; let size = vec2f(textureDimensions(shadow_map));
  var z = 0.; var c = 0.;
  for (var i = 0; i < NEAR; i++) {
    let t = uv + disk(i, f32(NEAR), a) * 9. * mm;
    let s = textureLoad(shadow_map, vec2i(clamp(t, vec2f(0.), vec2f(.9999)) * size), 0);
    if (s < q.z - .0005) { z += s; c += 1.; }
  }
  if (c < .5) { return 1.; }
  let gap = (q.z - z / c) * RANGE;
  let rad = clamp(gap * .13, .3, 16.);
  let bias = .00012 + rad * .00016;
  var s = 0.;
  for (var i = 0; i < TAPS; i++) { s += textureSampleCompareLevel(shadow_map, cmp, uv + disk(i, f32(TAPS), a + 1.) * rad * mm, q.z - bias); }
  return s / f32(TAPS);
}

fn hash(p: vec3f) -> f32 { var q = fract(p * .1031); q += dot(q, q.zyx + 31.32); return fract((q.x + q.y) * q.z); }
fn noise(p: vec3f) -> f32 {
  let i = floor(p); let f = fract(p); let u = f * f * (3. - 2. * f);
  return mix(mix(mix(hash(i), hash(i + vec3f(1., 0., 0.)), u.x), mix(hash(i + vec3f(0., 1., 0.)), hash(i + vec3f(1., 1., 0.)), u.x), u.y),
             mix(mix(hash(i + vec3f(0., 0., 1.)), hash(i + vec3f(1., 0., 1.)), u.x), mix(hash(i + vec3f(0., 1., 1.)), hash(i + vec3f(1., 1., 1.)), u.x), u.y), u.z);
}
/// Частки світла діодів: xyz — колір під цією точкою клавіатури.
fn led(pos: vec3f, lod: f32) -> vec3f { let k = F.kb_inv * vec4f(pos, 1.); return textureSampleLevel(glow, glow_smp, vec2f(k.x / 304.8, k.z / 120.6) + .5, lod).rgb; }

struct O { @location(0) c: vec4f };
/// Стискає яскравість перед згладжуванням країв; назад її розгортає open() у post.wgsl.
fn squeeze(c: vec3f) -> vec3f { return c / (1. + max(c.r, max(c.g, c.b))); }
@fragment fn fs(v: V, @builtin(front_facing) front: bool) -> O {
  let I = inst[v.id];
  // Похідні мають рахуватися до будь-яких розгалужень.
  let dpx = dpdx(v.pos); let dpy = dpdy(v.pos); let duvx = dpdx(v.uv); let duvy = dpdy(v.uv);
  let px = max(length(dpx), length(dpy)); let night = F.a.x;
  let t = textureSampleGrad(atlas, smp, I.tex.xy + clamp(v.uv, vec2f(.002), vec2f(.998)) * I.tex.zw, duvx * I.tex.zw * .7, duvy * I.tex.zw * .7);
  let mw = max(fwidth(t.r), .001);
  let geo = normalize(v.nor); let dn = max(length(dpdx(geo)), length(dpdy(geo)));
  let key_col = mix(vec3f(2.15, 2.02, 1.8), vec3f(1.02, 1.08, 1.24), night);
  let l = F.light.xyz;

  if ((I.flags & GROUND) != 0u) {
    let ref_sky = unpack(u32(F.a.w));
    let sh = key_shadow(v.pos, vec3f(0., 1., 0.), v.clip.xy);
    let lit = (v.sky.rgb + key_col * l.y * sh) / (ref_sky.rgb + key_col * l.y);
    var c = F.table.rgb * lit;
    let k = (F.kb_inv * vec4f(v.pos, 1.)).xz; let q = abs(k) - vec2f(154., 65.);
    let away = length(max(q, vec2f(0.)));
    c += led(v.pos, 3.2) * (exp(-away / 16.) * .5 + exp(-away / 55.) * .16) * F.a.y * mix(.05, .16, night) * mix(1., .25, v.sky.a * 0.);
    c = mix(c, F.table.rgb, smoothstep(900., 4200., length(v.pos.xz - F.eye.xz * .2)));
    return O(vec4f(squeeze(c), 1.));
  }
  var alpha = I.color.a;
  if ((I.flags & MASK) != 0u) { alpha = clamp((t.r - .5) / mw + .5, 0., 1.); if (alpha < .02) { discard; } }
  var base = lin(I.color.rgb);
  if ((I.flags & TEX) != 0u) { base *= lin(t.rgb); }
  base = mix(base, lin(I.tint.rgb), I.tint.a);
  var n = geo; let e = normalize(F.eye.xyz - v.pos);
  if (!front && dot(n, e) < 0.) { n = -n; }
  var rough = I.emit.a; let spec = I.misc.x; let metal = I.hi.a;

  let grain = I.misc.y;
  if (grain > 0.) {
    let fade = clamp(1.2 - px * 3.2, 0., 1.);
    if (fade > 0.) {
      let p = v.local * 3.4; let h = .55; let c0 = noise(p);
      n = normalize(n - vec3f(noise(p + vec3f(h, 0., 0.)) - c0, noise(p + vec3f(0., h, 0.)) - c0, noise(p + vec3f(0., 0., h)) - c0) * .11 * grain * fade);
    }
    rough = min(1., rough + .05 * grain * (1. - fade));
  }
  var cloth = 0.;
  if (I.misc.z > 0.) {
    // В'язане полотно: стовпчики петель у вигляді «V».
    let q0 = v.uv * I.misc.z; let col = floor(q0.x); let x = fract(q0.x) - .5;
    let y = fract(q0.y * .8 + abs(x) * 1.1) - .5;
    let fade = clamp(1.25 - max(length(duvx), length(duvy)) * I.misc.z * 1.7, 0., 1.);
    let T = normalize(dpx * duvy.y - dpy * duvx.y + vec3f(1e-6)); let B = normalize(cross(n, T));
    let round = cos(x * 6.2832) * .5 + .5; let loopy = cos(y * 6.2832) * .5 + .5;
    base *= mix(1., mix(.62, 1.18, loopy * (.55 + .45 * abs(sin(x * 6.2832)))), fade);
    n = normalize(n + (T * sin(abs(x) * 12.566) * sign(x) * .38 + B * sin(y * 6.2832) * .42) * fade * round);
    cloth = 1.;
  }
  // Дрібна кривизна в межах пікселя збільшує шорсткість, щоб відблиски не мерехтіли.
  rough = clamp(sqrt(rough * rough + min(dn * dn * .35, .25)), .06, 1.);

  // Не більше за 1: інакше pow(1 - nv) від'ємного числа дає білу іскру там, де поверхня дивиться просто в камеру.
  let nv = clamp(dot(n, e), .02, 1.); let nl = max(dot(n, l), 0.);
  let sh = key_shadow(v.pos, geo, v.clip.xy); let ao = clamp(v.sky.a, 0., 1.);
  let f0 = mix(vec3f(.045 * spec), base, metal);
  // Світло, відбите від сусідніх поверхонь, підфарбовує щілини кольором матеріалу.
  // Неба трохи менше, ніж від лампи: так форма читається чіткіше.
  var irr = v.sky.rgb * mix(.74, .9, night) * (1. + base * (1. - ao) * .9);
  var c = base * (1. - metal) * (irr + key_col * nl * sh);
  let r = reflect(-e, n);
  let occ = clamp(pow(nv + ao, exp2(-16. * rough - 1.)) - 1. + ao, 0., 1.) * smoothstep(-.35, .1, dot(r, geo));
  // Наближення інтеграла BRDF за Karis.
  let k = rough * vec4f(-1., -.0275, -.572, .022) + vec4f(1., .0425, 1.04, -.04);
  let a4 = min(k.x * k.x, exp2(-9.28 * nv)) * k.x + k.y; let ab = vec2f(-1.04, 1.04) * a4 + k.zw;
  c += studio(r, rough, night, F.table.rgb * mix(.4, .9, ao), sh) * (f0 * ab.x + ab.y * spec * (1. - cloth * .7)) * occ;
  // Ворс на краях тканини.
  c += cloth * base * pow(1. - nv, 3.) * irr * 1.1;

  if ((I.flags & GLOW) != 0u && F.a.y > 0.) {
    let kp = (F.kb_inv * vec4f(v.pos, 1.)).xyz; let kn = (F.kb_inv * vec4f(n, 0.)).xyz;
    let near = led(v.pos, 0.); let wide = led(v.pos, 2.2);
    let y = max(kp.y, 0.);
    // Унизу світло майже повне; угору між стінками ковпачків воно слабшає й розмивається.
    let fall = near * exp(-y / 2.6) * 1.5 + wide * exp(-y / 5.5) * .95;
    let face = select(1., mix(1., .0, smoothstep(.35, .8, kn.y)), y > 5.);
    c += fall * F.a.y * (base * .85 + .12) * face * mix(.8, 1.35, night) * select(1., 0., y > 13.5);
  }
  c += I.emit.rgb + lin(I.hi.rgb) * (.22 + 1.1 * pow(1. - nv, 2.)) * mix(1.4, .7, night);
  return O(vec4f(squeeze(clamp(c, vec3f(0.), vec3f(12.))), alpha));
}
