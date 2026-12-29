//! Моделі трьох пристроїв.
use crate::{caps::{self, Atlas}, data::*, geom::*};
use glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec3};
use std::{collections::HashMap, f32::consts::{PI, TAU}};

pub const U: f32 = 19.05;
pub const FRAME: Vec3 = vec3(304.8 + 17.0, 6.6, 120.6 + 20.0);

pub const TEX: u32 = 2;
pub const MASK: u32 = 4;
pub const GLOW: u32 = 8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role { None, Body, Seam, Side, Shell, Cloth, Accent }

#[derive(Clone)]
pub struct Part {
    pub mesh: usize,
    pub local: Mat4,
    pub color: Vec3,
    pub rough: f32,
    pub metal: f32,
    pub spec: f32,
    /// Дрібна фактура пластику.
    pub grain: f32,
    pub weave: f32,
    pub alpha: f32,
    pub emit: Vec3,
    pub hi: Vec3,
    pub tint: Vec4,
    pub tex: Vec4,
    pub flags: u32,
    pub shadow: bool,
    pub hidden: bool,
    /// Бік поверхні вже заданий.
    pub fixed: bool,
    pub role: Role,
}
impl Default for Part {
    fn default() -> Self {
        Self { mesh: 0, local: Mat4::IDENTITY, color: Vec3::ONE, rough: 0.5, metal: 0.0, spec: 1.0, grain: 0.0, weave: 0.0, alpha: 1.0, emit: Vec3::ZERO, hi: Vec3::ZERO, tint: Vec4::ZERO, tex: Vec4::ZERO, flags: 0, shadow: true, hidden: false, fixed: false, role: Role::None }
    }
}

#[derive(Default)]
pub struct Device { pub parts: Vec<Part> }

/// core — точка всередині предмета, від якої дивляться назовні всі його поверхні; без неї кожна деталь замкнена сама.
struct Build<'a> { meshes: &'a mut Vec<Geo>, dev: Device, core: Option<Vec3> }
impl Build<'_> {
    fn add(&mut self, g: Geo, p: Part) -> usize {
        self.meshes.push(match self.core { _ if p.fixed => g, Some(c) if p.local == Mat4::IDENTITY => g.outward(c), _ => g.closed() });
        self.dev.parts.push(Part { mesh: self.meshes.len() - 1, ..p });
        self.dev.parts.len() - 1
    }
}

/// Клавіатура будується вже правильним боком: у ній є й отвори, що дивляться всередину.
struct Keep<'a> { meshes: &'a mut Vec<Geo>, dev: Device }
impl Keep<'_> {
    fn add(&mut self, g: Geo, p: Part) -> usize {
        self.meshes.push(g);
        self.dev.parts.push(Part { mesh: self.meshes.len() - 1, ..p });
        self.dev.parts.len() - 1
    }
}

// ── Клавіатура ──

/// Висота й нахил верхньої грані за рядами (профіль Cherry).
const ROWS: [(f32, f32); 6] = [(10.6, 4.5), (10.6, 4.5), (9.4, 3.0), (8.6, 0.0), (9.3, -4.0), (9.3, -4.0)];
pub const CAP_BASE: f32 = 2.0;

fn cap(k: &Key) -> Geo {
    let (w, d) = (k.w * U - 0.85, U - 0.85);
    let (h, tilt) = ROWS[k.row];
    let (tw, td, back) = (w - 5.6, d - 5.2, -1.15);
    let slope = (-tilt).to_radians().tan();
    let ring = |rw: f32, rd: f32, r: f32, y: f32, z: f32, top: f32| -> Vec<Vec3> {
        dense(&rounded(rw, rd, r, y, 0.0, z, 7), 7, 10).into_iter().map(|p| {
            // Неглибокий жолоб уздовж клавіші; пробіл, навпаки, трохи опуклий.
            let dish = if k.w > 3.0 { -((p.z - z) / (td / 2.0)).powi(2) * 0.7 } else { (p.x / (tw / 2.0)).powi(2) * 0.75 * (1.6 / k.w).min(1.0) };
            vec3(p.x, y + ((p.z - z) * slope + dish) * top, p.z)
        }).collect()
    };
    const R: f32 = 1.25;
    let edge = (h - R) / h;
    let mut rings = vec![];
    for t in [0.0, 0.004, 0.012, 0.15, 0.3, 0.45, 0.6, 0.72, 0.8, edge.min(0.999)] {
        // Боки ледь увігнуті, як у справжнього ковпачка.
        let hollow = (t * PI).sin() * 0.35;
        let lip = if t < 0.004 { 0.35 } else if t < 0.012 { 0.1 } else { 0.0 };
        rings.push(ring(lerp(w, tw, t) - hollow - lip, lerp(d, td, t) - hollow - lip, lerp(1.1, 2.7, t), t * h, back * t, smooth(0.55, edge, t)));
    }
    let (ew, ed, ez) = (lerp(w, tw, edge), lerp(d, td, edge), back * edge);
    for i in 1..=6 {
        let a = i as f32 / 6.0 * PI / 2.0;
        let inset = 2.0 * R * (1.0 - a.cos());
        rings.push(ring(ew - inset, ed - inset, 2.7 - inset * 0.3, h - R + R * a.sin(), ez, 1.0));
    }
    let (iw, id) = (ew - 2.0 * R, ed - 2.0 * R);
    for s in [0.86, 0.68, 0.5, 0.32, 0.15, 0.0005] { rings.push(ring(iw * s, id * s, 1.9 * s, h, ez, 1.0)); }
    loft(&rings, true).uv(|p, _| vec2(p.x / w + 0.5, p.z / d + 0.5))
}

fn kx(x: f32) -> f32 { (x - W / 2.0) * U }
fn kz(y: f32) -> f32 { (y - H / 2.0) * U }

/// Отвори рамки: Esc, три четвірки F-клавіш і основне поле з виступом перед стрілками.
fn holes() -> Vec<Vec<Vec2>> {
    let g = 0.9;
    let rect = |x0: f32, x1: f32| vec![vec2(kx(x0) - g, kz(0.0) - g), vec2(kx(x1) + g, kz(0.0) - g), vec2(kx(x1) + g, kz(1.0) + g), vec2(kx(x0) - g, kz(1.0) + g)];
    let mut list = vec![rect(0.0, 1.0)];
    for i in 0..3 { let x = 2.0 + i as f32 * 4.31; list.push(rect(x, x + 4.0)); }
    let (t, b, l, r, m) = (kz(1.33) - g, kz(H) + g, kx(0.0) - g, kx(16.0) + g, kz(5.33) + g);
    list.push(vec![vec2(l, t), vec2(r, t), vec2(r, b), vec2(kx(13.0) - g, b), vec2(kx(13.0) - g, m), vec2(kx(12.5) + g, m), vec2(kx(12.5) + g, b), vec2(l, b)]);
    list.iter().map(|p| round_poly(p, 1.8, 6)).collect()
}

pub struct Keyboard {
    pub dev: Device,
    /// Клавіша → деталь; місце й півширини для влучання.
    pub keys: HashMap<u8, (usize, Vec3, Vec2)>,
    pub knob: Vec<usize>,
    pub strip: usize,
    pub cable: Vec<usize>,
    pub atlas: Atlas,
}

pub fn keyboard(meshes: &mut Vec<Geo>) -> Keyboard {
    let mut b = Keep { meshes, dev: Device::default() };
    let (cream, blue) = (rgb("#e9e1d1"), rgb("#98a4c8"));
    let (w, top, d) = (FRAME.x, FRAME.y, FRAME.z);
    let shape = |list: &[(f32, f32, f32)], b: f32| -> Vec<Vec<Vec3>> { list.iter().map(|&(e, r, y)| rounded(w + e, d + e, r, y + b, 0.0, 0.0, 14)).collect() };
    let plastic = Part { rough: 0.42, grain: 0.5, ..Default::default() };
    // Нижня чаша з м'яким ободом.
    b.add(loft(&shape(&[(-14.0, 7.0, -15.0), (-6.0, 9.0, -15.0), (-2.5, 10.3, -14.6), (0.6, 11.0, -13.6), (3.6, 11.7, -11.0), (5.0, 12.0, -8.0), (5.4, 12.0, -3.0), (5.4, 12.0, 2.2), (5.2, 11.9, 3.0), (4.6, 11.7, 3.5), (3.8, 11.4, 3.75), (3.0, 11.2, 3.8), (-1.0, 10.0, 3.8)], 0.0), true), Part { color: blue, ..plastic });
    // Верхня рамка зі скругленим ребром.
    b.add(loft(&shape(&[(0.0, 10.0, 2.0), (0.0, 10.0, top - 2.0), (0.0, 10.0, top - 1.4), (-0.1, 9.95, top - 0.95), (-0.42, 9.8, top - 0.5), (-0.95, 9.6, top - 0.17), (-1.6, 9.3, top - 0.02), (-2.0, 9.2, top)], 0.0), true), Part { color: cream, rough: 0.48, ..plastic });
    let cut = holes();
    const LIP: f32 = 0.9;
    let (sx, sz, sh) = (kx(SLOT.0), kz(SLOT.1), SLOT.2 * U);
    let inner = vec2(w - 2.0, d - 2.0);
    let atlas = caps::atlas(inner, &cut.iter().map(|h| offset(h, LIP - 0.04)).collect::<Vec<_>>(), (sx, sz, sh));
    b.add(sheet(230, 100, FLIP, |u, v| vec3((u - 0.5) * inner.x, top, (v - 0.5) * inner.y)), Part { color: cream, rough: 0.48, tex: atlas.frame, flags: MASK, ..plastic });
    // Губа отвору: ребро рамки, що плавно заходить униз.
    for h in &cut {
        let at = |o: f32, y: f32| offset(h, o).iter().map(|p| vec3(p.x, y, p.y)).collect::<Vec<_>>();
        let mut rings: Vec<_> = (0..=5).map(|i| { let a = i as f32 / 5.0 * PI / 2.0; at(LIP * (1.0 - a.sin()), top - LIP * (1.0 - a.cos())) }).collect();
        for y in [4.6, 3.4, 2.0, 0.6, -1.0] { rings.push(at(0.0, y)); }
        b.add(loft(&rings, false), Part { color: cream, rough: 0.5, flags: GLOW, ..plastic });
    }
    b.add(sheet(150, 60, FLIP, |u, v| vec3((u - 0.5) * (w - 8.0), 0.0, (v - 0.5) * (d - 8.0))), Part { color: rgb("#77767a"), rough: 0.7, flags: GLOW, ..plastic });
    let strip = b.add(loft(&[rounded(3.4, sh + 0.4, 1.7, top - 1.6, sx, sz, 8), rounded(3.0, sh, 1.5, top - 0.5, sx, sz, 8), rounded(2.4, sh - 0.6, 1.2, top - 0.2, sx, sz, 8), rounded(1.2, sh - 1.8, 0.6, top - 0.1, sx, sz, 8), rounded(0.02, sh - 3.0, 0.01, top - 0.08, sx, sz, 8)], true), Part { color: rgb("#f3f3f3"), rough: 0.3, shadow: false, ..Default::default() });
    // Ручка: сріблясте кільце з насічкою, темна фаска, крем'яна вставка.
    let (ax, az) = (kx(KNOB_AT.0), kz(KNOB_AT.1));
    let at = Mat4::from_translation(vec3(ax, top, az));
    let teeth = |j: usize, a: f32| if (3..=6).contains(&j) { (0.5 - 0.5 * (a * TAU * 60.0).cos()).powf(1.5) * 0.34 } else { 0.0 };
    let knob = vec![
        b.add(lathe(480, &[(10.3, 0.0), (10.6, 0.25), (10.6, 1.4), (10.5, 1.9), (10.5, 4.6), (10.45, 7.2), (10.45, 9.3), (10.5, 9.8), (10.4, 10.6), (10.05, 11.15), (9.5, 11.4), (8.4, 11.45)], teeth), Part { color: rgb("#cfd2d9"), rough: 0.24, metal: 1.0, local: at, ..Default::default() }),
        b.add(lathe(96, &[(8.75, 11.2), (8.7, 11.6), (8.4, 11.75), (7.6, 11.6), (7.2, 11.4)], |_, _| 0.0), Part { color: rgb("#5d6069"), rough: 0.25, metal: 1.0, local: at, ..Default::default() }),
        b.add(lathe(96, &[(7.35, 11.2), (7.35, 11.9), (7.2, 12.2), (6.8, 12.35), (5.0, 12.3), (2.5, 12.2), (0.01, 12.18)], |_, _| 0.0), Part { color: cream, rough: 0.42, local: at, ..plastic }),
    ];
    b.add(lathe(96, &[(12.0, 0.0), (11.9, 0.25), (11.5, 0.35), (10.6, 0.1), (10.4, -0.4)], |_, _| 0.0), Part { color: cream, rough: 0.5, local: Mat4::from_translation(vec3(ax, top, az)), ..plastic });

    let (mut shapes, mut keys) = (HashMap::<(u32, usize), usize>::new(), HashMap::new());
    for k in KEYS.iter() {
        let mesh = *shapes.entry(((k.w * 100.0) as u32, if k.row == 0 { 1 } else if k.row == 5 { 4 } else { k.row })).or_insert_with(|| { b.meshes.push(cap(k)); b.meshes.len() - 1 });
        let (x, z) = (kx(k.x + k.w / 2.0), kz(k.y + 0.5));
        b.dev.parts.push(Part { mesh, local: Mat4::from_translation(vec3(x, CAP_BASE, z)), tex: atlas.keys[&k.id], rough: 0.5, spec: 0.9, grain: 0.8, flags: TEX | GLOW, ..Default::default() });
        keys.insert(k.id, (b.dev.parts.len() - 1, vec3(x, ROWS[k.row].0 + CAP_BASE, z), vec2(k.w * U / 2.0 - 0.4, U / 2.0 - 0.4)));
    }
    // Кабель USB-C від лівої частини задньої стінки.
    let plug: Vec<Vec<Vec3>> = [(0.0, 1.0f32), (1.0, 1.0), (19.0, 1.0), (20.5, 0.97), (21.6, 0.85), (22.3, 0.62), (22.5, 0.3)].iter().map(|&(z, s)| (0..40).map(|i| { let t = i as f32 / 40.0 * TAU; vec3(-52.0 + spow(t.cos(), 0.75) * 5.4 * s, -3.0 + spow(t.sin(), 0.75) * 3.2 * s, -d / 2.0 - 2.0 - z) }).collect()).collect();
    let cable = vec![
        b.add(loft(&plug, false).closed(), Part { color: rgb("#e8e8ea"), rough: 0.4, ..plastic }),
        b.add(sheet(20, 90, WRAP, |u, v| { let t = u * TAU; vec3(-52.0 + (v * 3.0).sin() * 12.0 + t.cos() * 1.9, -3.0 - smooth(0.0, 0.12, v) * 7.5 + t.sin() * 1.9, -d / 2.0 - 22.0 - v * 330.0) }).uv(|_, t| vec2(t.x * 2.0, t.y * 60.0)).closed(), Part { color: rgb("#e4e4e7"), rough: 0.7, weave: 5.0, ..Default::default() }),
    ];
    let dev = b.dev;
    Keyboard { dev, keys, knob, strip, cable, atlas }
}

// ── G305 ──

/// Точка корпусу: a — кут перерізу 0…π (права сторона → ліва), z — уздовж, −58 ніс, 58 хвіст; out — відступ назовні.
fn shell(a: f32, z: f32, out: f32) -> Vec3 {
    let raw = |a: f32, z: f32| {
        let (back, front) = (clamp01((z - 8.0) / 50.0), clamp01((-20.0 - z) / 38.0));
        let w = 31.0 * (1.0 - back.powf(2.25)).max(0.0).sqrt() * (1.0 - 0.17 * front * front) - 0.9 * (-((z + 14.0) / 16.0).powi(2)).exp();
        let h = if z > 4.0 { 38.2 * (1.0 - ((z - 4.0) / 54.0).powf(2.5)).max(0.0).powf(0.52) } else { let t = (4.0 - z) / 62.0; 38.2 - 20.5 * smooth(0.0, 1.12, t) - 3.0 * t * t };
        let mut x = spow(a.cos(), 0.62) * w;
        let y = a.sin().abs().powf(0.72) * h;
        // Боки підібгані донизу, найширше місце — на середині висоти.
        x *= 1.0 - 0.13 * (1.0 - y / (h * 0.55 + 0.01)).max(0.0).powf(1.6);
        vec3(x, y, z + (x.abs() / 26.0).powi(2) * 7.5 * front)
    };
    let p = raw(a, z);
    if out == 0.0 { return p; }
    let n = (raw(a, z + 0.4) - raw(a, z - 0.4)).cross(raw(a + 0.02, z) - raw(a - 0.02, z)).normalize_or(Vec3::Y);
    p + n * out * if n.dot(vec3(p.x, p.y * 0.6, 0.0)) < 0.0 { -1.0 } else { 1.0 }
}
fn solve(mut lo: f32, mut hi: f32, above: impl Fn(f32) -> bool) -> f32 { for _ in 0..24 { let m = (lo + hi) / 2.0; if above(m) { lo = m } else { hi = m } } (lo + hi) / 2.0 }
/// Кут a, за якого точка корпусу має задане x.
fn angle_at(x: f32, z: f32) -> f32 { solve(0.0, PI, |m| shell(m, z, 0.0).x > x) }
/// Те саме для висоти на лівому боці.
fn left_at(y: f32, z: f32) -> f32 { solve(PI / 2.0, PI, |m| shell(m, z, 0.0).y > y) }

/// Стрічка сталої ширини вздовж кривої на корпусі.
fn seam(n: usize, width: f32, out: f32, p: impl Fn(f32) -> Vec2) -> Geo {
    sheet(3, n, Opt::default(), |u, v| {
        let (c, d) = (p(v), (p((v + 0.01).min(1.0)) - p((v - 0.01).max(0.0))).normalize_or_zero());
        let o = (u - 0.5) * width;
        let (x, z) = (c.x - d.y * o, c.y + d.x * o);
        shell(angle_at(x, z), z, out)
    })
}

pub struct Mouse {
    pub dev: Device,
    pub led: usize,
    /// Ділянки кнопок у порядку пам'яті мишки: ліва, права, коліщатко, бічна задня, бічна передня, DPI.
    pub zones: [usize; 6],
    pub points: [Vec3; 6],
}

pub fn mouse(meshes: &mut Vec<Geo>, logo: Vec4) -> Mouse {
    let mut b = Build { meshes, dev: Device::default(), core: Some(vec3(0.0, 8.0, 0.0)) };
    let body = Part { role: Role::Body, rough: 0.5, spec: 0.8, grain: 1.0, ..Default::default() };
    let zs = |v: f32| -58.0 + 116.0 * if v < 0.5 { v } else { 1.0 - ((1.0 - v) * 2.0).powf(1.8) / 2.0 };
    b.add(sheet(130, 170, FLIP, |u, v| shell(u * PI, zs(v), 0.0)), body.clone());
    // Ніс: торець від контуру до середини, трохи скошений.
    b.add(sheet(130, 10, Opt::default(), |u, v| { let p = shell(u * PI, -58.0, 0.0); vec3(p.x * lerp(1.0, 0.92, v), lerp(p.y, 0.0, v), p.z + (v * PI / 2.0).sin() * 5.0) }), body.clone());
    // Центральний жолоб і коліщатко в ньому.
    let half = 4.7f32;
    let gloss = Part { color: rgb("#0c0d10"), rough: 0.1, shadow: false, ..Default::default() };
    b.add(sheet(12, 90, Opt::default(), |u, v| { let z = lerp(-58.0, -3.5, v); let r = if z > -3.5 - half { (half * half - (z + 3.5 + half).powi(2)).max(0.0).sqrt() } else { half }; shell(angle_at(lerp(-r, r, u), z), z, 0.22) }), gloss.clone());
    b.add(sheet(12, 8, FLIP, |u, v| { let p = shell(angle_at(lerp(-half, half, u), -58.0), -58.0, 0.22); vec3(p.x, lerp(p.y, 2.0, v), p.z - 0.22 * (v * 6.0).min(1.0) + (v * PI / 2.0).sin() * 4.6) }), gloss);
    let wheel_y = shell(PI / 2.0, -35.0, 0.0).y - 6.2;
    let wheel = b.add(sheet(384, 18, BOTH, |u, v| {
        let (t, s) = (u * TAU, (v - 0.5) * 2.0);
        let r = 10.4 - s.abs().powi(3) * 1.5 + if s.abs() < 0.8 { (t * 48.0).sin() * 0.36 } else { 0.0 };
        vec3(s * 3.4, t.cos() * r, t.sin() * r)
    }), Part { color: rgb("#24262b"), rough: 0.6, grain: 0.6, local: Mat4::from_translation(vec3(0.0, wheel_y, -35.0)), ..Default::default() });
    let capsule = |zc: f32, hx: f32, hz: f32, out: f32| sheet(48, 10, WRAP, |u, v| { let (t, r) = (u * TAU, v.max(0.001)); let z = zc + t.sin() * hz * r; shell(angle_at(t.cos() * hx * r, z), z, lerp(out, -0.05, v.powi(5))) });
    let dpi = b.add(capsule(-17.0, 2.7, 5.2, 1.7), Part { color: rgb("#2c2e34"), rough: 0.35, grain: 0.6, ..Default::default() });
    let led = b.add(capsule(-8.0, 0.9, 0.9, 0.35), Part { color: rgb("#3aa7ff"), emit: vec3(0.1, 0.7, 1.4), shadow: false, ..Default::default() });
    // Шви: від жолоба навскоси до боків і вздовж головних кнопок.
    let line = Part { role: Role::Seam, rough: 0.9, spec: 0.2, shadow: false, ..Default::default() };
    for s in [-1.0, 1.0] {
        b.add(seam(60, 0.55, 0.06, |t| vec2(s * lerp(4.4, 30.2, t), lerp(-13.0, -2.5, t.powf(0.9)))), line.clone());
        b.add(sheet(2, 60, Opt::default(), |u, v| shell(if s > 0.0 { 0.42 } else { PI - 0.42 } + (u - 0.5) * 0.022, lerp(-55.0, -2.5, v), 0.06)), line.clone());
    }
    let mut side = |z0: f32, z1: f32| {
        let p = move |u: f32, v: f32| { let z = lerp(z0, z1, u); let y = lerp(24.5, 19.0, v) + (z + 3.0) * 0.02; (left_at(y + smooth(-20.0, 14.0, z) * 1.6, z), z) };
        b.add(sheet(40, 20, Opt::default(), move |u, v| { let k = (u.min(1.0 - u) / 0.1).min(v.min(1.0 - v) / 0.16).clamp(0.0, 1.0); let (a, z) = p(u, v); shell(a, z, lerp(-0.6, 1.7, (1.0 - (1.0 - k).powi(2)).sqrt())) }), Part { role: Role::Side, rough: 0.28, ..Default::default() })
    };
    let (front, rear) = (side(-20.5, -4.5), side(-3.0, 14.0));
    b.add(sheet(24, 24, Opt::default(), |u, v| { let z = 30.0 + (v - 0.5) * 15.0; shell(angle_at((u - 0.5) * 15.0, z), z, 0.1) }), Part { color: rgb("#7c818b"), rough: 0.34, metal: 1.0, tex: logo, flags: MASK, shadow: false, ..Default::default() });
    // Накладки, що підсвічують головні кнопки; вони ж — ділянки для кліку.
    let mut big = |s: f32| b.add(sheet(24, 30, Opt { wrap: false, flip: s < 0.0 }, |u, v| { let z = lerp(-57.0, lerp(-13.0, -2.5, u.powf(0.9)) - 0.5, v); let x = lerp(5.0, shell(0.42, z, 0.0).x.abs() - 0.5, u); shell(angle_at(s * x, z), z, 0.14) }), Part { alpha: 0.0, hidden: true, shadow: false, ..Default::default() });
    let (left, right) = (big(-1.0), big(1.0));
    let at = |x: f32, z: f32| shell(angle_at(x, z), z, 0.0);
    Mouse { points: [at(-15.0, -38.0), at(15.0, -38.0), vec3(0.0, wheel_y + 10.4, -35.0), shell(left_at(22.0, 6.0), 6.0, 1.7), shell(left_at(21.0, -12.0), -12.0, 1.7), shell(PI / 2.0, -17.0, 1.7)], zones: [left, right, wheel, rear, front, dpi], led, dev: b.dev }
}

// ── G325 ──

pub struct Headset { pub dev: Device, pub led: usize }

/// Плавна крива через задані точки.
fn curve(p: &[(f32, f32)], n: usize) -> Vec<(f32, f32)> {
    let mut out = vec![p[0]];
    for i in 0..p.len() - 1 {
        let (a, b) = (p[i], p[i + 1]);
        let (z, c) = (if i > 0 { p[i - 1] } else { a }, *p.get(i + 2).unwrap_or(&b));
        let f = |a: f32, b: f32, z: f32, c: f32, t: f32| 0.5 * (2.0 * a + (b - z) * t + (2.0 * z - 5.0 * a + 4.0 * b - c) * t * t + (3.0 * a - z - 3.0 * b + c) * t * t * t);
        for j in 1..=n { let t = j as f32 / n as f32; out.push((f(a.0, b.0, z.0, c.0, t), f(a.1, b.1, z.1, c.1, t))); }
    }
    out
}

pub fn headset(meshes: &mut Vec<Geo>) -> Headset {
    let mut b = Build { meshes, dev: Device::default(), core: None };
    const CY: f32 = 55.0;
    const HY: f32 = 47.0;
    const HZ: f32 = 40.0;
    let hard = Part { role: Role::Shell, rough: 0.4, grain: 0.7, ..Default::default() };
    let cloth = Part { role: Role::Cloth, rough: 0.95, spec: 0.35, ..Default::default() };
    // Дуга: півеліпс угорі, прямі плечі до осей чашок.
    let arc = |t: f32, inset: f32| { let a = t * PI; vec3(a.cos() * (87.0 - inset), 84.0 + a.sin() * (106.0 - inset), 0.0) };
    let line = |t: f32| { let e = 0.13; let arm = |t: f32| vec3(lerp(81.0, 87.0, smooth(0.0, 1.0, t / e)), lerp(CY - 4.0, 84.0, t / e), 0.0); if t < e { arm(t) } else if t > 1.0 - e { arm(1.0 - t) * vec3(-1.0, 1.0, 1.0) } else { arc((t - e) / (1.0 - 2.0 * e), 0.0) } };
    fn sweep(n: usize, exp: f32, uv: Vec2, c: impl Fn(f32) -> Vec3, hw: impl Fn(f32) -> f32, ht: impl Fn(f32) -> f32) -> Geo {
        sheet(48, n, WRAP, |u, v| {
            let t = (c((v + 0.004).min(1.0)) - c((v - 0.004).max(0.0))).normalize();
            let a = u * TAU;
            c(v) + vec3(-t.y, t.x, 0.0) * spow(a.sin(), exp) * ht(v) + Vec3::Z * spow(a.cos(), exp) * hw(v)
        }).uv(|_, t| t * uv)
    }
    b.add(sweep(180, 0.5, Vec2::ONE, line, |v| lerp(9.0, 17.0, smooth(0.05, 0.35, v) * smooth(0.95, 0.65, v)), |_| 2.6), hard.clone());
    let puff = |v: f32| (v.min(1.0 - v) * 14.0).min(1.0).sqrt();
    b.add(sweep(140, 0.7, vec2(74.0, 270.0), |v| arc(lerp(0.13, 0.87, v), 9.5), |v| lerp(4.0, 17.5, puff(v)), |v| lerp(2.0, 7.0, puff(v))), Part { weave: 0.62, ..cloth.clone() });
    let oval = |x: f32, s: f32, dy: f32| -> Vec<Vec3> { (0..180).map(|i| { let a = i as f32 / 180.0 * TAU; vec3(x, CY + a.sin() * HY * s + dy, a.cos() * HZ * s) }).collect() };
    for s in [-1.0f32, 1.0] {
        let rings = |p: &[(f32, f32)], n: usize| curve(p, n).iter().map(|&(x, k)| oval(s * x, k, 0.0)).collect::<Vec<_>>();
        // Зовнішня чаша з уступом, далі тканинна подушка й темний динамік.
        b.add(loft(&rings(&[(60.0, 0.95), (61.0, 0.985), (66.0, 1.0), (70.0, 0.99), (70.6, 0.955), (71.2, 0.95), (76.0, 0.86), (79.0, 0.7), (80.5, 0.5), (81.0, 0.3), (81.0, 0.01)], 9), s < 0.0), hard.clone());
        b.add(loft(&rings(&[(61.0, 0.93), (58.0, 1.0), (52.0, 1.035), (45.0, 1.03), (40.0, 0.985), (37.5, 0.9), (37.0, 0.81), (38.5, 0.72), (43.0, 0.65), (50.0, 0.62), (55.0, 0.62)], 9), s > 0.0).uv(|_, t| vec2(t.x * 274.0, t.y * 58.0)), Part { weave: 0.62, ..cloth.clone() });
        b.add(loft(&[0.64, 0.45, 0.25, 0.01].map(|k| oval(s * (53.0 + (0.64 - k) * 3.0), k, 0.0)), s > 0.0).uv(|_, t| vec2(t.x * 180.0, t.y * 28.0)).outward(vec3(s * 90.0, CY, 0.0)), Part { fixed: true, color: rgb("#1c1d21"), rough: 0.9, spec: 0.3, weave: 1.0, ..Default::default() });
        // Вісь на зовнішньому боці та спіральний дріт біля плеча.
        b.add(loft(&[(79.0, 0.28), (83.4, 0.275), (84.4, 0.265), (84.9, 0.245), (85.1, 0.21), (85.15, 0.12), (85.15, 0.01)].map(|(x, k)| oval(s * x, k, -2.0)), s < 0.0), hard.clone());
        b.add(sheet(12, 220, WRAP, |u, v| { let (t, a) = (v * 6.0 * TAU, u * TAU); let r = 3.0 + a.cos() * 0.9; vec3(s * (76.0 + t.cos() * r), 97.0 + v * 20.0 + a.sin() * 0.9, 2.0 + t.sin() * r) }), Part { role: Role::Accent, rough: 0.35, ..Default::default() });
    }
    // Керування на ободі лівої чашки: живлення, Bluetooth, гучність, мікрофон, USB-C.
    let mut rim = |deg: f32, hx: f32, len: f32, lift: f32, p: Part| b.add(sheet(48, 10, WRAP, |u, v| {
        let (t, r) = (u * TAU, 1.0 - v);
        let a = deg.to_radians() + spow(t.sin(), 0.7) * len * r / 43.0;
        let h = lift * (1.0 - r.powi(6)) - 0.06;
        let n = vec3(0.0, a.sin() / HY, a.cos() / HZ).normalize();
        vec3(-(66.0 + spow(t.cos(), 0.7) * hx * r), CY + a.sin() * HY + n.y * h, a.cos() * HZ + n.z * h)
    }), Part { shadow: false, ..p });
    rim(44.0, 2.2, 5.0, 1.0, hard.clone());
    rim(27.0, 2.2, 2.6, 1.0, hard.clone());
    rim(4.0, 2.4, 9.5, 1.5, Part { role: Role::Accent, rough: 0.35, ..Default::default() });
    rim(-21.0, 2.4, 3.6, 1.1, hard.clone());
    rim(-40.0, 1.6, 4.4, 0.35, Part { color: rgb("#101114"), rough: 0.4, ..Default::default() });
    let led = rim(55.0, 0.7, 0.7, 0.7, Part { color: rgb("#7dffb0"), emit: vec3(0.2, 1.1, 0.45), ..Default::default() });
    Headset { dev: b.dev, led }
}
