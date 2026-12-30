//! Моделі трьох пристроїв.
use crate::{caps::{self, Atlas, Decals}, data::*, geom::*};
use glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec3};
use std::{collections::HashMap, f32::consts::{PI, TAU}};

pub const U: f32 = 19.05;
/// Верхня рамка; нижня чаша ширша на LEDGE. Разом — паспортні 322.7 × 143.2 мм.
pub const FRAME: Vec3 = vec3(319.3, 6.6, 138.6);
const LEDGE: f32 = 3.4;
const TILT: f32 = 0.085;
/// Висота середини корпусу над столом.
const LIFT: f32 = 20.1;
/// Де клавіатура стоїть на столі.
pub fn keyboard_base() -> Mat4 { Mat4::from_translation(Vec3::Y * LIFT) * Mat4::from_rotation_x(TILT) }
/// Висота точки z, що у світі лежить на y над столом.
fn above_table(y: f32, z: f32) -> f32 { (y - LIFT + z * TILT.sin()) / TILT.cos() }

pub const TEX: u32 = 2;
pub const MASK: u32 = 4;
pub const GLOW: u32 = 8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role { None, Body, Seam, Side, Shell, Shade, Cloth, Accent }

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
    // Низ клином: корпус нахилений, а дно лежить рівно над столом на гумових ніжках.
    let wedge = |p: Vec3| { let t = clamp01((1.0 - p.y) / 16.0); vec3(p.x, p.y + t * (above_table(1.0, p.z) + 15.0), p.z) };
    let bowl = [(-13.0, 7.0, -15.0), (-6.0, 9.0, -15.0), (-3.4, 10.3, -14.6), (-0.8, 11.0, -13.4), (1.4, 11.5, -11.0), (2.6, 11.7, -8.0), (LEDGE, 11.8, -3.0), (LEDGE, 11.8, 2.2), (LEDGE - 0.2, 11.7, 3.0), (LEDGE - 0.7, 11.5, 3.5), (LEDGE - 1.4, 11.2, 3.75), (LEDGE - 2.0, 11.0, 3.8), (-1.0, 10.0, 3.8)];
    b.add(loft(&shape(&bowl, 0.0).into_iter().map(|r| dense(&r, 14, 24).into_iter().map(wedge).collect()).collect::<Vec<_>>(), true), Part { color: blue, ..plastic });
    for (x, z, l) in [(-128.0, 58.0, 38.0), (128.0, 58.0, 38.0), (-128.0, -56.0, 30.0), (128.0, -56.0, 30.0)] {
        b.add(loft(&[(6.5, 1.3), (6.5, 0.2), (5.7, 0.0), (0.02, 0.0)].map(|(k, y)| rounded(l - 6.5 + k, k, k / 2.0, 0.0, x, z, 8).into_iter().map(|p| vec3(p.x, above_table(y, p.z), p.z)).collect()), true).closed(), Part { color: rgb("#4b4d55"), rough: 0.9, spec: 0.4, ..Default::default() });
    }
    // Задня стінка: ніша з приймачем, перемикачем зв'язку й гніздом USB-C.
    let rear = -(d + LEDGE) / 2.0;
    const PORTS: f32 = -4.6;
    // Плитка на стінці: шари (розширення контуру, виступ), зверху рівна кришка, що сходиться до середньої лінії без складок.
    let mut plate = |x: f32, y: f32, (w, h, r): (f32, f32, f32), layers: &[(f32, f32)], p: Part| {
        let ring = |grow: f32, out: f32| rounded(w + grow, h + grow, (r + grow / 2.0).max(0.05), 0.0, x, y, 12).into_iter().map(|p| vec3(p.x, p.z, rear - out)).collect::<Vec<_>>();
        let mut rings: Vec<_> = layers.iter().map(|&(g, o)| ring(g, o)).collect();
        let edge = rings[rings.len() - 1].clone();
        let half = ((w - h) / 2.0).max(0.0);
        for s in [0.94, 0.6, 0.3, 0.0] { rings.push(edge.iter().map(|p| vec3(x + (p.x - x).clamp(-half, half), y, p.z).lerp(*p, s)).collect()); }
        b.add(loft(&rings, false).closed(), p);
    };
    let ink = Part { color: rgb("#121317"), rough: 0.8, spec: 0.4, shadow: false, ..Default::default() };
    let light = Part { color: cream, rough: 0.45, ..plastic };
    // Ніша з обідком.
    plate(-76.0, PORTS, (72.0, 11.6, 3.2), &[(1.8, -0.5), (1.8, 0.3), (1.6, 0.52), (1.2, 0.6), (0.8, 0.52), (0.5, 0.3), (0.4, 0.12)], Part { color: blue * 0.8, shadow: false, ..plastic });
    // Приймач у своєму гнізді.
    plate(-99.0, PORTS, (16.0, 7.6, 1.9), &[(0.0, 0.0), (0.0, 0.26)], ink.clone());
    plate(-99.0, PORTS, (14.8, 6.4, 1.4), &[(0.0, 0.0), (0.0, 0.8), (-0.12, 0.98), (-0.4, 1.1), (-0.8, 1.14)], light.clone());
    // Перемикач зв'язку: довга щілина й повзунок із двома рисками.
    plate(-76.0, PORTS, (11.6, 4.6, 2.3), &[(0.0, 0.0), (0.0, 0.26)], ink.clone());
    plate(-74.0, PORTS, (4.6, 3.6, 1.2), &[(0.0, 0.0), (0.0, 0.8), (-0.12, 0.98), (-0.4, 1.1), (-0.8, 1.14)], light);
    for x in [-74.7, -73.3] { plate(x, PORTS, (0.4, 2.0, 0.2), &[(0.0, 1.0), (0.0, 1.2)], Part { color: cream * 0.55, rough: 0.6, shadow: false, ..Default::default() }); }
    // Гніздо USB-C: металевий обідок, темна порожнина, язичок.
    plate(-52.0, PORTS, (10.4, 4.6, 2.3), &[(0.0, 0.0), (0.0, 0.36), (-0.2, 0.5), (-0.6, 0.5)], Part { color: rgb("#c3c6cd"), rough: 0.3, metal: 1.0, shadow: false, ..Default::default() });
    plate(-52.0, PORTS, (9.2, 3.4, 1.7), &[(0.0, 0.5), (0.0, 0.62)], ink);
    plate(-52.0, PORTS, (6.6, 0.8, 0.3), &[(0.0, 0.6), (0.0, 0.76)], Part { color: rgb("#4a4d55"), rough: 0.6, shadow: false, ..Default::default() });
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
    b.add(sheet(24, 8, Opt::default(), |u, v| vec3(-99.0 - (u - 0.5) * 12.0, PORTS - (v - 0.5) * 3.75, rear - 1.24)).closed().outward(vec3(-99.0, PORTS, 0.0)), Part { color: rgb("#8c93a6"), rough: 0.5, tex: atlas.decals.aula, flags: MASK, shadow: false, ..Default::default() });
    // Ручка: сріблясте кільце з ромбічною насічкою між двома гладкими поясами, темна фаска, крем'яна вставка.
    let (ax, az) = (kx(KNOB_AT.0), kz(KNOB_AT.1));
    let at = Mat4::from_translation(vec3(ax, top, az));
    let mut side = vec![(10.9, 0.0), (11.2, 0.25), (11.2, 1.3), (10.95, 1.5), (10.95, 1.7)];
    side.extend((0..=16).map(|i| (11.15, 1.9 + i as f32 * 0.4)));
    side.extend([(10.95, 8.5), (10.95, 8.7), (11.2, 8.9), (11.2, 9.5), (11.08, 10.0), (10.75, 10.35), (10.2, 10.55), (9.0, 10.6)]);
    let teeth = |j: usize, a: f32| if (6..=20).contains(&j) { let (p, q) = (a * TAU * 60.0, (j - 5) as f32 * PI / 4.0); ((p + q).sin().abs().min((p - q).sin().abs())).powf(0.7) * -0.3 + 0.3 } else { 0.0 };
    let knob = vec![
        b.add(lathe(720, &side, teeth), Part { color: rgb("#cfd2d9"), rough: 0.24, metal: 1.0, local: at, ..Default::default() }),
        b.add(lathe(128, &[(9.35, 10.4), (9.3, 10.75), (9.0, 10.9), (8.2, 10.75), (7.8, 10.55)], |_, _| 0.0), Part { color: rgb("#5d6069"), rough: 0.22, metal: 1.0, local: at, ..Default::default() }),
        b.add(lathe(128, &[(7.95, 10.4), (7.95, 11.0), (7.8, 11.3), (7.4, 11.45), (5.4, 11.35), (2.7, 11.2), (0.01, 11.15)], |_, _| 0.0), Part { color: cream, rough: 0.42, local: at, ..plastic }),
    ];
    b.add(lathe(96, &[(12.5, 0.0), (12.4, 0.25), (12.0, 0.35), (11.2, 0.1), (11.0, -0.4)], |_, _| 0.0), Part { color: cream, rough: 0.5, local: Mat4::from_translation(vec3(ax, top, az)), ..plastic });
    let (mut shapes, mut keys) = (HashMap::<(u32, usize), usize>::new(), HashMap::new());
    for k in KEYS.iter() {
        let mesh = *shapes.entry(((k.w * 100.0) as u32, if k.row == 0 { 1 } else if k.row == 5 { 4 } else { k.row })).or_insert_with(|| { b.meshes.push(cap(k)); b.meshes.len() - 1 });
        let (x, z) = (kx(k.x + k.w / 2.0), kz(k.y + 0.5));
        b.dev.parts.push(Part { mesh, local: Mat4::from_translation(vec3(x, CAP_BASE, z)), tex: atlas.keys[&k.id], rough: 0.5, spec: 0.9, grain: 0.8, flags: TEX | GLOW, ..Default::default() });
        keys.insert(k.id, (b.dev.parts.len() - 1, vec3(x, ROWS[k.row].0 + CAP_BASE, z), vec2(k.w * U / 2.0 - 0.4, U / 2.0 - 0.4)));
    }
    // Кабель USB-C від лівої частини задньої стінки.
    let plug: Vec<Vec<Vec3>> = [(0.0, 1.0f32), (1.0, 1.0), (19.0, 1.0), (20.5, 0.97), (21.6, 0.85), (22.3, 0.62), (22.5, 0.3)].iter().map(|&(z, s)| (0..40).map(|i| { let t = i as f32 / 40.0 * TAU; vec3(-52.0 + spow(t.cos(), 0.75) * 5.4 * s, PORTS + spow(t.sin(), 0.75) * 3.2 * s, rear - 0.6 - z) }).collect()).collect();
    let cable = vec![
        b.add(loft(&plug, false).closed(), Part { color: rgb("#e8e8ea"), rough: 0.4, ..plastic }),
        b.add(sheet(20, 90, WRAP, |u, v| { let t = u * TAU; { let z = rear - 20.6 - v * 330.0; vec3(-52.0 + (v * 3.0).sin() * 12.0 + t.cos() * 1.9, lerp(PORTS, above_table(2.0, z), smooth(0.0, 0.16, v)) + t.sin() * 1.9, z) } }).uv(|_, t| vec2(t.x * 2.0, t.y * 60.0)).closed(), Part { color: rgb("#e4e4e7"), rough: 0.7, weave: 5.0, ..Default::default() }),
    ];
    let dev = b.dev;
    Keyboard { dev, keys, knob, strip, cable, atlas }
}

// ── G305 ──
// Розміри зняті з фото згори й збоку, масштаб — за паспортними 116.6 × 62.15 × 38.2 мм.

/// Ніс і хвіст: корпус тягнеться від −TIP до TIP.
const TIP: f32 = 58.3;
/// Півширина глянцевої смуги посередині.
const STRIPE: f32 = 4.6;
/// Отвір коліщатка: від, до, півширина.
const WELL: (f32, f32, f32) = (-46.0, -25.8, 4.15);
/// Вісь коліщатка.
const AXLE: f32 = -35.4;

/// Наскільки ніс відступає назад: клин від смуги до боків і підріз донизу.
fn nose(x: f32, y: f32) -> f32 { let d = x.abs() - 4.6; (d + (d * d + 0.6).sqrt()) / 2.0 * 0.47 + (1.0 - clamp01(y / 11.0)).powf(1.4) * 11.0 }
/// Висота нижнього краю оболонки: під ним корпус підігнутий.
fn hem(z: f32) -> f32 { 2.5 + 9.5 * clamp01((z - 14.0) / (TIP - 14.0)).powf(1.7) - 1.5 * smooth(-30.0, -TIP, z) }

/// Точка корпусу: a — кут перерізу 0…π (права сторона → ліва), z — уздовж, від носа до хвоста; out — відступ назовні.
fn shell(a: f32, z: f32, out: f32) -> Vec3 {
    let raw = |a: f32, z: f32| {
        let w = if z > 8.0 { 31.1 * (1.0 - ((z - 8.0) / (TIP - 8.0)).powf(2.6)).max(0.0).powf(0.57) } else { 31.1 - 2.5 * ((8.0 - z) / 55.0).powf(1.6) };
        let h = if z > 10.0 { 12.0 + 25.6 * (1.0 - ((z - 10.0) / (TIP - 10.0)).powf(2.25)).max(0.0).powf(0.74) } else { 37.6 - 25.0 * ((10.0 - z) / (TIP + 10.0)).powf(1.45) };
        let low = hem(z);
        // Спереду верх плаский, з чіткими плечима; до горба він округлішає.
        let flat = clamp01((-z - 2.0) / 50.0);
        let y = low + a.sin().abs().powf(lerp(0.72, 0.46, flat)) * (h - low);
        // Боки підібгані донизу, найширше місце — на середині висоти.
        let x = spow(a.cos(), lerp(0.62, 0.52, flat)) * w * (1.0 - 0.08 * (1.0 - (y - low) / ((h - low) * 0.5 + 0.01)).max(0.0).powf(1.6));
        vec3(x, y, z + nose(x, y) * clamp01((-10.0 - z) / (TIP - 10.0)).powf(1.5))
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
/// Висота шва між верхом і боковинами.
fn belt(z: f32) -> f32 { if z < -2.6 { lerp(21.8, 9.6, ((-2.6 - z) / (TIP - 2.6)).powf(1.15)) } else { lerp(21.8, 11.0, ((z + 2.6) / (TIP + 2.6)).powf(2.6)) } }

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
    let mut b = Build { meshes, dev: Device::default(), core: Some(vec3(0.0, 10.0, 0.0)) };
    let body = Part { role: Role::Body, rough: 0.72, spec: 0.5, grain: 0.35, ..Default::default() };
    let zs = |v: f32| -TIP + 2.0 * TIP * if v < 0.5 { v } else { 1.0 - ((1.0 - v) * 2.0).powf(1.8) / 2.0 };
    // У верхній оболонці справжній отвір під коліщатко; його край ховають глянцеві бортики.
    let mut top = sheet(150, 200, FLIP, |u, v| shell(u * PI, zs(v), 0.0));
    top.idx = top.idx.chunks_exact(3).filter(|t| !t.iter().all(|i| { let p = top.pos[*i as usize]; p.y > 8.0 && p.x.abs() < WELL.2 + 0.45 && p.z > WELL.0 - 0.45 && p.z < WELL.1 + 0.45 })).flatten().copied().collect();
    b.add(top, body.clone());
    // Ніс: торець клином, підрізаний донизу.
    let face = |x: f32, top: f32, v: f32, out: f32| { let y = lerp(top, hem(-TIP), v); vec3(x, y, -TIP - out + nose(x, y)) };
    b.add(sheet(150, 16, Opt::default(), |u, v| { let p = shell(u * PI, -TIP, 0.0); let rim = shell(left_at(lerp(p.y, hem(-TIP), v), -TIP), -TIP, 0.0).x.abs(); face(p.x.clamp(-rim, rim), p.y, v, 0.0) }), body.clone());
    // Підігнутий низ: від краю оболонки до вужчої основи.
    for a in [0.0, PI] {
        b.add(sheet(120, 10, Opt::default(), |u, v| { let (p, t) = (shell(a, zs(u), 0.0), v * PI / 2.0); let k = 1.0 - t.cos(); vec3(p.x * (1.0 - (0.09 + 0.1 * clamp01(p.z / TIP)) * k), p.y * (1.0 - t.sin()), if p.z > 0.0 { p.z * (1.0 - 0.17 * k) } else { p.z + 2.0 * k * clamp01(-p.z / 40.0) }) }), body.clone());
    }
    b.add(sheet(24, 8, Opt::default(), |u, v| { let x = lerp(-23.4, 23.4, u); let t = v * PI / 2.0; let k = 1.0 - t.cos(); vec3(x * (1.0 - 0.09 * k), hem(-TIP) * (1.0 - t.sin()), -TIP + nose(x, hem(-TIP)) + 2.0 * k) }), body.clone());

    // Глянцева смуга: перед коліщатком, бортики обабіч нього й заокруглений кінець за ним.
    let gloss = Part { color: rgb("#060708"), rough: 0.1, spec: 1.5, shadow: false, ..Default::default() };
    let on = |x: f32, z: f32, out: f32| shell(angle_at(x, z), z, out);
    let end = -3.0;
    b.add(sheet(16, 24, Opt::default(), |u, v| on(lerp(-STRIPE, STRIPE, u), lerp(-TIP, WELL.0, v), 0.2)), gloss.clone());
    b.add(sheet(16, 60, Opt::default(), |u, v| { let z = lerp(WELL.1, end, 1.0 - (1.0 - v).powf(1.6)); let c = end - STRIPE; let r = if z > c { (STRIPE * STRIPE - (z - c).powi(2)).max(0.0).sqrt() } else { STRIPE }; on(lerp(-r, r, u), z, 0.2) }), gloss.clone());
    b.add(sheet(16, 12, FLIP, |u, v| { let x = lerp(-STRIPE, STRIPE, u); face(x, on(x, -TIP, 0.2).y, v * 0.8, 0.2) }), gloss.clone());
    let dark = Part { color: rgb("#08090a"), rough: 0.9, spec: 0.15, shadow: false, ..Default::default() };
    for s in [-1.0f32, 1.0] {
        b.add(sheet(4, 40, Opt::default(), |u, v| on(s * lerp(WELL.2, STRIPE, u), lerp(WELL.0, WELL.1, v), 0.2)), gloss.clone());
        // Стінка колодязя дивиться до коліщатка.
        b.add(sheet(6, 30, Opt::default(), |u, v| { let p = on(s * WELL.2, lerp(WELL.0, WELL.1, v), 0.2); vec3(p.x, p.y - u * 11.0, p.z) }).outward(vec3(s * 30.0, 10.0, -36.0)), Part { fixed: true, ..dark.clone() });
        // Тонкий зазор між смугою й кнопками.
        b.add(seam(80, 0.42, 0.1, |t| { let r = STRIPE + 0.2; if t < 0.8 { vec2(s * r, lerp(-TIP, end - STRIPE, t / 0.8)) } else { let a = (t - 0.8) / 0.2 * PI / 2.0; vec2(s * r * a.cos(), end - STRIPE + r * a.sin()) } }), Part { role: Role::Seam, ..dark.clone() });
    }
    for (z, o) in [(WELL.0, -90.0), (WELL.1, 0.0)] { b.add(sheet(10, 6, Opt::default(), |u, v| { let p = on(lerp(-WELL.2, WELL.2, u), z, 0.2); vec3(p.x, p.y - v * 11.0, z) }).outward(vec3(0.0, 10.0, o)), Part { fixed: true, ..dark.clone() }); }
    let wheel_y = shell(PI / 2.0, AXLE, 0.0).y - 7.4;
    b.add(sheet(8, 20, FLIP, |u, v| vec3(lerp(-WELL.2, WELL.2, u), wheel_y - 2.5, lerp(WELL.0, WELL.1, v))), Part { fixed: true, ..dark.clone() });
    // Коліщатко: гумовий обід із поперечними ребрами, рівчаком посередині й гладкими фасками.
    let wheel = b.add(sheet(576, 28, BOTH, |u, v| {
        let (t, s) = (u * TAU, (v - 0.5) * 2.0);
        let rib = smooth(0.05, 0.1, s.abs()) * smooth(0.9, 0.8, s.abs());
        let r = 11.2 - s.abs().powi(5) * 1.7 - 0.45 * (1.0 - smooth(0.03, 0.08, s.abs())) - rib * smooth(0.35, 0.65, 0.5 + 0.5 * (t * 52.0).sin()) * 0.5;
        vec3(s * 3.7, t.cos() * r, t.sin() * r)
    }), Part { color: rgb("#17181b"), rough: 0.7, spec: 0.7, local: Mat4::from_translation(vec3(0.0, wheel_y, AXLE)), ..Default::default() });

    b.add(loft(&[(-2.7, 0.01), (-2.7, 6.0), (-2.3, 6.3), (-2.3, 8.6), (-2.7, 8.9), (-2.7, 10.0), (2.7, 10.0), (2.7, 8.9), (2.3, 8.6), (2.3, 6.3), (2.7, 6.0), (2.7, 0.01)].map(|(x, r): (f32, f32)| (0..96).map(|i| { let a = i as f32 / 96.0 * TAU; vec3(x, a.cos() * r, a.sin() * r) }).collect()), false).closed(), Part { fixed: true, color: rgb("#141518"), rough: 0.45, local: Mat4::from_translation(vec3(0.0, wheel_y, AXLE)), ..Default::default() });
    // Ковзкі ніжки.
    for (x, z) in [(-15.0, -36.0), (15.0, -36.0), (-17.0, 26.0), (17.0, 26.0)] { b.add(loft(&[(0.0, 0.2), (0.0, -0.6), (-5.9, -0.6)].map(|(k, y)| rounded(12.0 + k, 6.0 + k, 3.0, y, x, z, 8)), true).closed(), Part { fixed: true, color: rgb("#26282c"), rough: 0.4, ..Default::default() }); }

    // Овальна накладка: півосі, висота, форма кінців (hz > hx — рівні боки).
    let pill = |zc: f32, hx: f32, hz: f32, out: f32| sheet(56, 12, WRAP, |u, v| {
        let (t, r) = (u * TAU, v.max(0.001));
        let (x, z) = (t.cos() * hx * r, zc + (t.sin() * hx + t.sin().signum() * (hz - hx).max(0.0) * smooth(0.0, 0.25, t.sin().abs())) * r);
        shell(angle_at(x, z), z, lerp(out, 0.1, v.powi(6)))
    });
    b.add(pill(-17.2, 3.35, 5.2, 0.24), Part { color: rgb("#020203"), rough: 0.5, shadow: false, ..Default::default() });
    let dpi = b.add(pill(-17.2, 2.75, 4.5, 1.15), Part { color: rgb("#121316"), rough: 0.55, spec: 0.7, ..Default::default() });
    let led = b.add(pill(-9.2, 0.7, 0.7, 0.3), Part { color: rgb("#3aa7ff"), emit: vec3(0.1, 0.7, 1.4), shadow: false, ..Default::default() });
    // Дві заглибинки за смугою.
    for z in [2.2, 5.5] { b.add(pill(z, 0.75, 0.75, 0.05), Part { role: Role::Seam, rough: 0.8, spec: 0.3, shadow: false, ..Default::default() }); }

    // Шви: прямі навскоси від смуги до боків, потім уздовж боковин до носа й хвоста.
    let line = Part { role: Role::Seam, rough: 0.9, spec: 0.15, shadow: false, ..Default::default() };
    // Де шов кнопок сходиться з боковим.
    let brim = shell(left_at(belt(-2.6), -2.6), -2.6, 0.0).x.abs();
    let back = |x: f32| lerp(-14.8, -2.6, (x - STRIPE) / (brim - STRIPE));
    for s in [-1.0f32, 1.0] {
        b.add(seam(70, 0.62, 0.07, |t| { let x = lerp(STRIPE, brim, t); vec2(s * x, back(x)) }), line.clone());
        let mut side = |z0: f32, z1: f32, w: f32| b.add(sheet(3, 90, Opt::default(), |u, v| { let z = lerp(z0, z1, v); let a = left_at(belt(z) + (u - 0.5) * w, z); shell(if s < 0.0 { a } else { PI - a }, z, 0.07) }), line.clone());
        side(-TIP + 0.1, -2.6, 0.55);
        side(-2.6, 55.0, 0.4);
    }
    // Бічні кнопки з фаскою, одразу під швом.
    // Дальні одне від одного кінці скошені: s0 і s1 — на скільки коротший низ.
    let mut side = |z0: f32, z1: f32, s0: f32, s1: f32| {
        let p = move |u: f32, v: f32, grow: f32| { let z = lerp(z0 - grow + s0 * v, z1 + grow - s1 * v, u); (left_at(belt(z) - 1.0 + lerp(grow, -4.4 - grow, v), z), z) };
        b.add(sheet(24, 8, Opt::default(), move |u, v| { let (a, z) = p(u, v, 0.45); shell(a, z, 0.08) }), Part { shadow: false, ..line.clone() });
        b.add(sheet(56, 28, Opt::default(), move |u, v| {
            let k = (u.min(1.0 - u) * (z1 - z0) / 1.0).min(v.min(1.0 - v) * 4.4 / 1.25).clamp(0.0, 1.0);
            let (a, z) = p(u, v, 0.0);
            shell(a, z, lerp(-0.4, 1.7, k.powf(0.8)))
        }), Part { role: Role::Side, rough: 0.26, ..Default::default() })
    };
    let (front, rear) = (side(-20.6, -4.2, 1.9, 0.0), side(-1.4, 14.8, 0.0, 1.9));
    b.add(sheet(28, 28, Opt::default(), |u, v| { let z = 29.8 + (v - 0.5) * 15.2; on((u - 0.5) * 15.2, z, 0.1) }), Part { color: rgb("#a9acb3"), rough: 0.5, metal: 0.35, tex: logo, flags: MASK, shadow: false, ..Default::default() });
    // Накладки, що підсвічують головні кнопки; вони ж — ділянки для кліку.
    let mut big = |s: f32| b.add(sheet(28, 36, Opt { wrap: false, flip: s < 0.0 }, |u, v| {
        let edge = |z: f32| { let a = left_at(belt(z) + 0.5, z); shell(a, z, 0.0).x.abs() };
        let x0 = lerp(STRIPE + 0.4, brim, u);
        let z = lerp(-TIP + 0.2, back(x0) - 0.5, v);
        on(s * lerp(STRIPE + 0.4, edge(z), u), z, 0.14)
    }), Part { alpha: 0.0, hidden: true, shadow: false, ..Default::default() });
    let (left, right) = (big(-1.0), big(1.0));
    let at = |x: f32, z: f32| on(x, z, 0.0);
    Mouse { points: [at(-15.0, -36.0), at(15.0, -36.0), vec3(0.0, wheel_y + 11.2, AXLE), shell(left_at(belt(6.4) - 3.7, 6.4), 6.4, 1.7), shell(left_at(belt(-12.4) - 3.7, -12.4), -12.4, 1.7), shell(PI / 2.0, -17.2, 1.2)], zones: [left, right, wheel, rear, front, dpi], led, dev: b.dev }
}

// ── G325 ──
// Розміри зняті з офіційного фото спереду, масштаб — за паспортними 194 × 187 × 81 мм.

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
/// Шлях сталої швидкості через точки; повертає й довжину.
fn track(p: &[(f32, f32)]) -> (impl Fn(f32) -> Vec3 + Copy + use<'_>, f32) {
    let len: f32 = p.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
    (move |t: f32| {
        let mut left = clamp01(t) * len;
        for w in p.windows(2) {
            let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
            if left <= l && l > 0.0 { let k = left / l; return vec3(lerp(w[0].0, w[1].0, k), lerp(w[0].1, w[1].1, k), 0.0); }
            left -= l;
        }
        let e = p[p.len() - 1];
        vec3(e.0, e.1, 0.0)
    }, len)
}
/// Четвертинка кола: 0 на краю, 1 за r від нього.
fn bulge(s: f32, r: f32) -> f32 { let t = 1.0 - clamp01(s / r); (1.0 - t * t).max(0.0).sqrt() }

/// Чашка: половина висоти й глибини, центр стику з подушкою, нахил осі (низ до середини).
const CUP: (f32, f32) = (49.8, 39.6);
const CUP_AT: (f32, f32) = (55.5, 49.0);
const LEAN: (f32, f32) = (0.39, 0.921);
/// x — назовні вздовж осі чашки, y — уздовж неї вгору.
fn cup(s: f32, x: f32, y: f32, z: f32) -> Vec3 { vec3(s * (CUP_AT.0 + LEAN.1 * x + LEAN.0 * y), CUP_AT.1 - LEAN.0 * x + LEAN.1 * y, z) }
/// Контур чашки: яйце, вужче донизу.
fn egg(a: f32, hy: f32, hz: f32) -> Vec2 { vec2(a.sin() * hy, a.cos() * hz * (1.0 + 0.06 * a.sin())) }

pub fn headset(meshes: &mut Vec<Geo>, decals: &Decals) -> Headset {
    let mut b = Build { meshes, dev: Device::default(), core: None };
    let hard = Part { role: Role::Shell, rough: 0.42, grain: 0.5, ..Default::default() };
    let shade = Part { role: Role::Shade, rough: 0.6, ..Default::default() };
    let cloth = Part { role: Role::Cloth, rough: 0.95, spec: 0.35, weave: 1.05, ..Default::default() };
    let accent = Part { role: Role::Accent, rough: 0.38, ..Default::default() };
    let black = Part { color: rgb("#17181b"), rough: 0.5, ..Default::default() };

    // Дуга — півколо; переріз трохи ввігнутий зверху, кінці заокруглені.
    const BAND: (f32, f32) = (106.1, 86.6);
    const HALF: f32 = 16.5;
    let length = PI * BAND.1;
    let arc = |t: f32, r: f32| { let a = lerp(-0.012, PI + 0.012, t); vec3(a.cos() * r, BAND.0 + a.sin() * r, 0.0) };
    /// Труба вздовж шляху: півширина, півтовщина, прогин перерізу.
    fn sweep(n: usize, exp: (f32, f32), uv: Vec2, c: impl Fn(f32) -> Vec3, hw: impl Fn(f32) -> f32, ht: impl Fn(f32) -> f32, sag: f32) -> Geo {
        // Густіше на кінцях, де заокруглення.
        let ease = |v: f32| lerp(v, smooth(0.0, 1.0, v), 0.75);
        sheet(64, n, WRAP, |u, v| {
            let v = ease(v);
            let t = (c((v + 0.004).min(1.0)) - c((v - 0.004).max(0.0))).normalize();
            let (a, w) = (u * TAU, hw(v));
            let z = spow(a.cos(), exp.0);
            c(v) + vec3(t.y, -t.x, 0.0) * (spow(a.sin(), exp.1) * ht(v) - sag * (1.0 - z * z) * clamp01(w / HALF)) + Vec3::Z * z * w
        }).uv(|_, t| vec2(t.x, ease(t.y)) * uv)
    }
    let ends = |v: f32, len: f32| v.min(1.0 - v) * len;
    b.add(sweep(220, (0.45, 0.6), Vec2::ONE, |v| arc(v, BAND.1), |v| { let s = ends(v, length); (HALF - 10.0 + 10.0 * bulge(s, 10.0)) * bulge(s, 0.6) }, |v| 2.4 * bulge(ends(v, length), 1.6), 2.6), hard.clone());
    b.add(sweep(220, (0.62, 0.62), vec2(90.0, 240.0), |v| arc(lerp(0.004, 0.996, v), 74.9), |v| 15.2 * (0.35 + 0.65 * bulge(ends(v, 235.0), 11.0)) * bulge(ends(v, 235.0), 3.0), |v| 9.3 * bulge(ends(v, 235.0), 9.0), 0.0), cloth.clone());

    // Профіль кришки: обід із кнопками, сходинка, пологий купол.
    let dome = curve(&[(-0.8, 0.9), (0.1, 0.95), (0.5, 0.985), (1.6, 1.0), (4.8, 1.003), (8.0, 0.998), (9.1, 0.988), (9.6, 0.968), (9.7, 0.955), (10.3, 0.945), (12.2, 0.905), (15.4, 0.79), (18.6, 0.57), (20.8, 0.32), (21.6, 0.12), (21.7, 0.004)], 7);
    let height = |k: f32| dome.windows(2).rev().find(|w| w[0].1 >= k && w[1].1 <= k).map_or(9.7, |w| lerp(w[0].0, w[1].0, (w[0].1 - k) / (w[0].1 - w[1].1).max(1e-5)));
    let ring = |s: f32, x: f32, hy: f32, hz: f32| (0..200).map(|i| { let p = egg(i as f32 / 200.0 * TAU, hy, hz); cup(s, x, p.x, p.y) }).collect::<Vec<_>>();

    // Плече: виходить із-під дуги, огинає чашку зовні й тримає її за середину.
    let outer = curve(&[(66.0, 165.5), (70.6, 160.0), (79.6, 144.0), (87.6, 122.0), (92.0, 101.0), (93.4, 85.4), (91.7, 66.0), (86.4, 48.5), (78.8, 33.0), (71.0, 22.6)], 12);
    let mid: Vec<_> = (0..outer.len()).map(|i| {
        let (p, q) = (outer[i.saturating_sub(1)], outer[(i + 1).min(outer.len() - 1)]);
        let d = vec2(q.0 - p.0, q.1 - p.1).normalize();
        (outer[i].0 + d.y * 3.1, outer[i].1 - d.x * 3.1)
    }).collect();
    const ARM: f32 = 9.7;
    for s in [-1.0f32, 1.0] {
        let pts: Vec<_> = mid.iter().map(|p| (s * p.0, p.1)).collect();
        let (path, len) = track(&pts);
        b.add(sweep(160, (0.55, 0.8), Vec2::ONE, path, |v| ARM * bulge(ends(v, len), ARM).max(0.02), |v| 3.1 * bulge(ends(v, len), 1.8), 0.0), hard.clone());
        // Знак G на кінці плеча.
        b.add(sheet(16, 16, Opt::default(), |u, v| {
            let z = -s * (u - 0.5) * 11.0;
            let t = 1.0 - (13.0 + (0.5 - v) * 11.0) / len;
            let d = (path(t + 0.004) - path(t - 0.004)).normalize();
            path(t) + vec3(-d.y * s, d.x * s, 0.0) * (3.1 * (1.0 - (z.abs() / ARM).powf(2.0 / 0.55)).powf(0.4) + 0.12) + Vec3::Z * z
        }).outward(vec3(0.0, 60.0, 0.0)), Part { fixed: true, tex: decals.logo, flags: MASK, shadow: false, ..shade.clone() });

        // Кришка, подушка, динамік.
        b.add(loft(&dome.iter().map(|&(x, k)| ring(s, x, CUP.0 * k, CUP.1 * k)).collect::<Vec<_>>(), false), hard.clone());
        let pad = curve(&[(-0.1, 7.0), (-0.5, 2.6), (-1.6, 0.6), (-4.5, -0.5), (-11.0, -0.9), (-19.0, -0.3), (-25.5, 2.3), (-29.8, 7.0), (-31.2, 12.0), (-29.6, 16.6), (-24.5, 19.2), (-15.0, 20.0), (-7.0, 20.0)], 8);
        b.add(loft(&pad.iter().map(|&(x, e)| ring(s, x, CUP.0 - e, CUP.1 - e)).collect::<Vec<_>>(), false).uv(|_, t| vec2(t.x * 282.0, t.y * 66.0)), cloth.clone());
        b.add(loft(&[1.0, 0.7, 0.4, 0.01].map(|k| ring(s, -9.0 - (1.0 - k) * 2.0, 30.5 * k, 20.3 * k)), false).uv(|_, t| vec2(t.x * 160.0, t.y * 26.0)).outward(cup(s, 30.0, 0.0, 0.0)), Part { fixed: true, color: rgb("#1c1d21"), rough: 0.9, spec: 0.3, weave: 1.0, ..Default::default() });
        // Концентричні ребра довкола кріплення плеча.
        for r in [11.0, 12.3, 13.6] {
            let (lo, hi) = (-10.5, 12.0);
            let at = |t: f32| {
                let (side, bend) = (hi - lo, PI * r);
                let d = t * (2.0 * side + bend);
                let (y, z) = if d < side { (hi - d, r) } else if d < side + bend { let a = (d - side) / r; (lo - a.sin() * r, a.cos() * r) } else { (lo + d - side - bend, -r) };
                cup(s, height((y / CUP.0).hypot(z / CUP.1)) + 0.05, y, z)
            };
            b.add(sheet(10, 120, WRAP, |u, v| {
                let d = (at((v + 0.004).min(1.0)) - at((v - 0.004).max(0.0))).normalize();
                let (n, a) = (vec3(s * LEAN.1, -LEAN.0, 0.0), u * TAU);
                at(v) + (n * a.sin() * 0.45 + d.cross(n) * a.cos() * 0.42) * bulge(v.min(1.0 - v), 0.03)
            }), hard.clone());
        }
        // Короткий спіральний дріт між дугою й чашкою.
        let (p0, p1) = (vec3(s * 79.4, 106.0, 0.0), vec3(s * 74.6, 92.0, 0.0));
        let axis = (p1 - p0).normalize();
        let coil = |v: f32| { let t = v * 3.4 * TAU; p0.lerp(p1, lerp(v, smooth(0.0, 1.0, v), 0.3)) + (axis.cross(Vec3::Z) * t.cos() + Vec3::Z * t.sin()) * 4.7 * bulge(v.min(1.0 - v), 0.1) };
        b.add(sheet(14, 260, WRAP, |u, v| {
            let d = (coil((v + 0.002).min(1.0)) - coil((v - 0.002).max(0.0))).normalize();
            let x = d.cross(axis).normalize_or(Vec3::Z);
            let a = u * TAU;
            coil(v) + (x * a.cos() + d.cross(x) * a.sin()) * 1.2
        }), accent.clone());
    }

    // Деталі на обідку: кут (0 — до користувача, 180 — вперед), місце по ширині обідка.
    let on_rim = |s: f32, a: f32, x: f32, lift: f32| {
        let p = |a: f32| egg(a, CUP.0 * 1.003, CUP.1 * 1.003);
        let (q, d) = (p(a), (p(a + 0.01) - p(a - 0.01)).normalize());
        let n = d.perp();
        let q = q + n * lift * n.dot(q).signum();
        cup(s, x, q.x, q.y)
    };
    let pace = |a: f32| (egg(a + 0.01, CUP.0, CUP.1) - egg(a - 0.01, CUP.0, CUP.1)).length() / 0.02;
    let mut rim = |s: f32, deg: f32, hx: f32, len: f32, lift: f32, p: Part| b.add(sheet(56, 12, WRAP, |u, v| {
        let (t, r) = (u * TAU, 1.0 - v);
        let a0 = deg.to_radians();
        // Стадіон: півкола на кінцях, рівні боки.
        let along = (t.sin() * hx.min(len) + t.sin().signum() * (len - hx).max(0.0) * smooth(0.0, 0.2, t.sin().abs())) * r;
        on_rim(s, a0 + along / pace(a0), 4.9 + t.cos() * hx * r, lift * (1.0 - r.powi(8)) - 0.08)
    }), Part { shadow: false, ..p });
    let l = -1.0;
    // Під кожною кнопкою трохи ширша темна щілина.
    for (deg, hx, len) in [(6.0, 3.2, 6.4), (-13.0, 3.1, 3.1), (-38.0, 3.2, 11.2), (-68.0, 2.7, 2.7)] { rim(l, deg, hx + 0.35, len + 0.35, 0.14, shade.clone()); }
    rim(l, 6.0, 3.2, 6.4, 1.0, hard.clone());
    rim(l, -13.0, 3.1, 3.1, 0.7, hard.clone());
    rim(l, -38.0, 3.2, 11.2, 1.4, accent.clone());
    rim(l, -38.0, 3.0, 0.22, 1.47, black.clone());
    rim(l, -68.0, 2.7, 2.7, 0.7, hard.clone());
    rim(l, -92.0, 1.6, 4.5, 0.2, black.clone());
    // Спереду: решітка мікрофона, а на обох чашках — вузька щілина вгорі.
    rim(l, 211.0, 2.4, 7.6, 0.25, Part { weave: 1.0, ..black.clone() });
    for s in [-1.0, 1.0] { rim(s, 118.0, 0.75, 4.2, 0.2, black.clone()); }
    let led = rim(l, 22.0, 0.8, 0.8, 0.5, Part { color: rgb("#7dffb0"), emit: vec3(0.2, 1.1, 0.45), ..Default::default() });
    let mut icon = |deg: f32, size: f32, lift: f32, tex: Vec4| { let a = deg.to_radians(); b.add(sheet(8, 8, Opt::default(), |u, v| on_rim(l, a + (0.5 - v) * size / pace(a), 4.9 - (u - 0.5) * size, lift)).outward(cup(l, 4.9, 0.0, 0.0)), Part { fixed: true, tex, flags: MASK, shadow: false, ..shade.clone() }); };
    icon(6.0, 4.6, 1.0, decals.power);
    icon(-13.0, 4.4, 0.7, decals.bluetooth);
    icon(-68.0, 3.8, 0.7, decals.mic);
    // Напис «G325» уздовж обідка правої чашки, спереду.
    let a = 211.0f32.to_radians();
    b.add(sheet(24, 6, Opt::default(), |u, v| on_rim(1.0, a - (u - 0.5) * 15.0 / pace(a), 4.9 - (v - 0.5) * 4.7, 0.08)).outward(cup(1.0, 4.9, 0.0, 0.0)), Part { fixed: true, tex: decals.name, flags: MASK, shadow: false, ..shade });
    Headset { dev: b.dev, led }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Розміри деталей у світі, мм.
    fn size(meshes: &[Geo], parts: &[Part], base: Mat4, skip: &[usize]) -> (Vec3, Vec3) {
        parts.iter().enumerate().filter(|(i, _)| !skip.contains(i)).flat_map(|(_, p)| meshes[p.mesh].pos.iter().map(move |v| (base * p.local).transform_point3(*v))).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| (a.min(p), b.max(p)))
    }
    /// Габарити моделей збігаються з паспортними.
    #[test]
    fn real_sizes() {
        let mut m = vec![];
        let k = keyboard(&mut m);
        let f75 = size(&m, &k.dev.parts, keyboard_base(), &k.cable);
        let g = mouse(&mut m, Vec4::ZERO);
        let g305 = size(&m, &g.dev.parts, Mat4::from_translation(vec3(0.0, 0.6, 0.0)), &[]);
        let h = headset(&mut m, &k.atlas.decals);
        let g325 = size(&m, &h.dev.parts, Mat4::IDENTITY, &[]);
        let all = [("F75", f75, vec3(322.7, 43.1, 143.2)), ("G305", g305, vec3(62.15, 38.2, 116.6)), ("G325", g325, vec3(187.0, 194.0, 81.0))];
        for (name, (lo, hi), want) in all { println!("{name}: {:.1} / {want:.1}, y0 {:.2}", hi - lo, lo.y); }
        for (name, (lo, hi), want) in all {
            assert!((hi - lo - want).abs().max_element() < 0.5, "{name}: {} замість {want}", hi - lo);
            assert!(lo.y.abs() < 0.5, "{name} не стоїть на столі: {}", lo.y);
        }
    }
}
