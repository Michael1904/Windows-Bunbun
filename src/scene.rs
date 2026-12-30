//! Одна сцена на всі сторінки: перехід між ними — переліт камери.
use crate::{data::*, effects::*, geom::{self, Geo, Opt}, models::{self, *}, render::{self, Frame, Renderer, SetSpec, look}};
use glam::{Mat4, Vec3, Vec4, vec3};
use std::{collections::HashMap, f32::consts::TAU, sync::LazyLock};

pub static BG: LazyLock<[Vec3; 2]> = LazyLock::new(|| [rgb("#b4d6df"), rgb("#182035")]);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shot { Overview, Keyboard, Mouse, Headset, Rules }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit { Key(u8), Button(usize), Keyboard, Mouse, Headset }

/// Напрям погляду (рискання, підйом), кути рамки предмета, кут огляду.
struct View { yaw: f32, pitch: f32, fov: f32, bounds: &'static [[f32; 3]] }
fn view_of(s: Shot) -> View {
    const ALL: &[[f32; 3]] = &[[-165., 0., 78.], [165., 0., 78.], [262., 0., 82.], [262., 40., -40.], [-165., 20., -80.], [-180., 196., -190.], [10., 196., -190.]];
    match s {
        Shot::Overview => View { yaw: 0.1, pitch: 0.66, fov: 0.42, bounds: ALL },
        Shot::Rules => View { yaw: -0.25, pitch: 0.55, fov: 0.42, bounds: ALL },
        Shot::Keyboard => View { yaw: 0.0, pitch: 0.98, fov: 0.34, bounds: &[[-163., 0., 74.], [163., 0., 74.], [-163., 26., -74.], [163., 26., -74.]] },
        Shot::Mouse => View { yaw: -0.52, pitch: 0.82, fov: 0.3, bounds: &[[190., 0., 78.], [266., 0., 78.], [190., 38., -44.], [266., 38., -44.]] },
        Shot::Headset => View { yaw: 0.2, pitch: 0.2, fov: 0.34, bounds: &[[-187., 0., -190.], [3., 0., -190.], [-187., 196., -190.], [3., 196., -190.]] },
    }
}

/// Повні габарити предметів у кадрі: за ними камера відступає, коли її обертають.
fn boxes(s: Shot) -> &'static [[Vec3; 2]] {
    const ALL: &[[Vec3; 2]] = &[[vec3(-163., 0., -74.), vec3(163., 40., 74.)], [vec3(190., 0., -44.), vec3(266., 38., 78.)], [vec3(-194., 0., -265.), vec3(10., 194., -115.)]];
    match s { Shot::Overview | Shot::Rules => ALL, Shot::Keyboard => &ALL[..1], Shot::Mouse => &ALL[1..2], Shot::Headset => &ALL[2..] }
}
/// Підйом камери: від самого столу, але не під ним, і майже до погляду згори.
const RISE: (f32, f32) = (0.05, 1.5);

#[derive(Clone, Copy)]
struct Cam { at: Vec3, yaw: f32, pitch: f32, dist: f32, fov: f32, sx: f32, sy: f32 }

pub struct Scene {
    parts: Vec<Part>,
    models: Vec<Mat4>,
    base: [Mat4; 4],
    group: Vec<usize>,
    offsets: [usize; 4],
    kb: Keyboard,
    mouse: models::Mouse,
    head: Headset,
    /// Сітки ділянок мишки для влучання курсором.
    zones: Vec<Geo>,
    splats: Vec<Vec<(usize, f32)>>,
    fx: Effects,
    pub look: (String, String),
    down: HashMap<u8, (bool, f32)>,
    drag: [f32; 2],
    orbit: [f32; 2],
    cam: Option<Cam>,
    pub shot: Shot,
    pub night: bool,
    dusk: f32,
    pub light: Light,
    pub colors: HashMap<u8, Vec3>,
    pub tints: HashMap<u8, Vec3>,
    pub asleep: [bool; 3],
    pub wired: bool,
    pub hover: Option<Hit>,
    pub selected: Option<Hit>,
    pub pickable: bool,
    /// Місце предмета в кадрі: ліво, верх, право, низ у частках вікна.
    pub stage: [f32; 4],
    size: (f32, f32),
    t: f32,
    pub dirty: bool,
    glow: Vec<Vec3>,
    eye: Vec3,
    proj: Mat4,
    view: Mat4,
}

/// Напрям від предмета до камери.
fn facing(yaw: f32, pitch: f32) -> Vec3 { vec3(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()) }
fn place(x: f32, y: f32, z: f32, ry: f32, rx: f32) -> Mat4 { Mat4::from_translation(vec3(x, y, z)) * Mat4::from_rotation_y(ry) * Mat4::from_rotation_x(rx) }

/// Стіл: дрібна сітка під предметами, щоб запечена тінь була гладкою, далі рідка.
fn floor() -> (Geo, (u32, u32)) {
    let axis = |a: f32, b: f32| -> Vec<f32> {
        let mut v: Vec<f32> = (0..=((b - a) / 2.0) as usize).map(|i| a + i as f32 * 2.0).collect();
        let (mut s, mut x) = (2.0, *v.last().unwrap());
        while x < 6000.0 { s *= 1.35; x += s; v.push(x); }
        let (mut s, mut x) = (2.0, a);
        while x > -6000.0 { s *= 1.35; x -= s; v.insert(0, x); }
        v
    };
    let (x, z) = (axis(-250.0, 320.0), axis(-310.0, 170.0));
    let (nx, nz) = (x.len() - 1, z.len() - 1);
    (geom::sheet(nx, nz, Opt { wrap: false, flip: true }, |u, v| vec3(x[(u * nx as f32).round() as usize], 0.0, z[(v * nz as f32).round() as usize])), (nx as u32 + 1, nz as u32 + 1))
}

impl Scene {
    pub fn new(dev: &wgpu::Device, queue: &wgpu::Queue, out: wgpu::TextureFormat, low: bool) -> (Self, Renderer) {
        // Мишка стоїть на ніжках, тож трохи над столом.
        let base = [Mat4::IDENTITY, models::keyboard_base(), place(228.0, 0.6, 18.0, -0.16, 0.0), place(-92.0, 0.0, -190.0, 0.42, 0.0)];
        let (table, grid) = floor();
        let mut meshes = vec![table];
        let mut kb = models::keyboard(&mut meshes);
        let mouse = models::mouse(&mut meshes, kb.atlas.decals.logo);
        let head = models::headset(&mut meshes, &kb.atlas.decals);
        let mut parts = vec![Part { flags: 1, shadow: false, ..Default::default() }];
        let (mut group, mut offsets) = (vec![0], [0; 4]);
        for (g, d) in [(1, &kb.dev), (2, &mouse.dev), (3, &head.dev)] {
            offsets[g] = parts.len();
            parts.extend(d.parts.iter().cloned());
            group.extend(vec![g; d.parts.len()]);
        }
        let models: Vec<Mat4> = parts.iter().zip(&group).map(|(p, g)| base[*g] * p.local).collect();
        let set = |on: &[usize], center: Vec3, reach: f32| SetSpec { on: group.iter().map(|g| *g == 0 || on.contains(g)).collect(), center, reach };
        let sets = vec![set(&[1, 2, 3], vec3(30.0, 60.0, -60.0), 330.0), set(&[1], vec3(0.0, 10.0, 0.0), 185.0), set(&[2], vec3(228.0, 15.0, 18.0), 75.0), set(&[3], vec3(-92.0, 95.0, -190.0), 150.0)];
        let atlas = std::mem::replace(&mut kb.atlas, crate::caps::Atlas { pixels: vec![], keys: HashMap::new(), frame: Vec4::ZERO, decals: Default::default() });
        // Кабель видно лише на сторінці клавіатури, тож у спільне світло він не входить.
        let r = Renderer::new(dev, queue, out, &meshes, &parts, &models, atlas, sets, grid, BG.map(render::untone), low);
        let zones = mouse.zones.iter().map(|z| std::mem::take(&mut meshes[mouse.dev.parts[*z].mesh])).collect();
        let (w, h) = render::GLOW;
        let splats = KEYS.iter().map(|k| {
            let s = w as f32 / W * 0.5;
            let (y, x0, x1) = ((k.y + 0.6) / H * h as f32, (k.x + 0.5) / W * w as f32, (k.x + k.w - 0.5) / W * w as f32);
            let mut list = vec![];
            for j in 0..h { for i in 0..w {
                let (px, py) = (i as f32 + 0.5, j as f32 + 0.5);
                let (dx, dy) = ((x0 - px).max(0.0).max(px - x1), (py - y) * (H / h as f32) / (W / w as f32));
                let v = (-(dx * dx + dy * dy) / (2.0 * s * s)).exp();
                if v > 0.02 { list.push((j * w + i, v)); }
            } }
            list
        }).collect();
        let light = Light { effect: 16, brightness: 9, speed: 2, slot: 7, reverse: false, color: Vec3::ONE, strip: Strip { mode: 1, color: 0, brightness: 4, speed: 1 } };
        let mut me = Self { parts, models, base, group, offsets, kb, mouse, head, zones, splats, fx: Effects::default(), look: Default::default(), down: HashMap::new(), drag: [0.0; 2], orbit: [0.0; 2], cam: None, shot: Shot::Overview, night: false, dusk: 0.0, light, colors: HashMap::new(), tints: HashMap::new(), asleep: [false; 3], wired: true, hover: None, selected: None, pickable: false, stage: [0.0, 0.0, 1.0, 1.0], size: (1.0, 1.0), t: 0.0, dirty: true, glow: vec![Vec3::ZERO; w * h], eye: Vec3::ZERO, proj: Mat4::IDENTITY, view: Mat4::IDENTITY };
        me.looks("black", "white");
        (me, r)
    }

    pub fn looks(&mut self, m: &str, h: &str) {
        self.look = (m.into(), h.into());
        let look = MOUSE_LOOKS.iter().find(|l| l.0 == m).unwrap_or(&MOUSE_LOOKS[0]);
        let (body, dark) = (rgb(look.2), look.0 == "black");
        let [shell, cloth, accent] = HEAD_LOOKS.iter().find(|l| l.0 == h).unwrap_or(&HEAD_LOOKS[0]).2.map(rgb);
        for p in &mut self.parts {
            match p.role {
                Role::None => {}
                Role::Body => p.color = body,
                Role::Seam => p.color = body * if dark { 0.25 } else { 0.45 },
                Role::Side => (p.color, p.metal) = if dark { (rgb("#3a3c42"), 0.5) } else { (body * 0.86, 0.0) },
                Role::Shell => p.color = shell,
                // Знаки: темніші за світлий корпус і світліші за темний.
                Role::Shade => p.color = if shell.x < 0.3 { shell * 2.6 } else { shell * 0.62 },
                Role::Cloth => p.color = cloth,
                Role::Accent => p.color = accent,
            }
        }
        self.dirty = true;
    }

    pub fn press(&mut self, id: u8) { self.down.entry(id).or_default().0 = true; self.fx.press(id); self.dirty = true; }
    pub fn release(&mut self, id: u8) { self.down.entry(id).or_default().0 = false; self.dirty = true; }
    pub fn release_all(&mut self) { for d in self.down.values_mut() { d.0 = false; } self.dirty = true; }
    /// Навколо — скільки завгодно, угору й униз — у межах RISE.
    pub fn rotate(&mut self, dx: f32, dy: f32) { let p = view_of(self.shot).pitch; self.drag = [self.drag[0] - dx * 0.008, (self.drag[1] + dy * 0.006).clamp(RISE.0 - p, RISE.1 - p)]; self.dirty = true; }
    /// Точний ракурс для знімків, без обмежень для руки.
    pub fn aim(&mut self, yaw: f32, pitch: f32) { self.drag = [yaw, pitch]; self.dirty = true; }
    pub fn straighten(&mut self) {
        // Повні оберти відкидаємо, щоб повернутися найкоротшим шляхом.
        let k = (self.orbit[0] / TAU).round() * TAU;
        self.orbit[0] -= k;
        if let Some(c) = &mut self.cam { c.yaw -= k; }
        self.drag = [0.0; 2];
        self.dirty = true;
    }
    pub fn go(&mut self, s: Shot) { if s != self.shot { self.shot = s; self.straighten(); } }

    /// Камера, з якої предмет щойно вміщається у своє місце.
    fn target(&self) -> Cam {
        let s = view_of(self.shot);
        let ([l, t, r, b], aspect) = (self.stage, self.size.0 / self.size.1);
        let k = 1.0 / (s.fov / 2.0).tan();
        let fit = |pts: &[Vec3], dir: Vec3| {
            let (lo, hi) = pts.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| (a.min(*p), b.max(*p)));
            let (mut at, mut dist) = ((lo + hi) / 2.0, 1200.0);
            for _ in 0..10 {
                let v = look(at + dir * dist, at);
                let (mut a, mut c) = (glam::Vec2::INFINITY, glam::Vec2::NEG_INFINITY);
                for p in pts { let q = v.transform_point3(*p); let q = glam::vec2(q.x * k / aspect, q.y * k) / -q.z; a = a.min(q); c = c.max(q); }
                let m = (a + c) / 2.0 * dist / k;
                at += v.inverse().transform_vector3(vec3(m.x * aspect, m.y, 0.0));
                dist *= ((c.x - a.x) / 2.0 / (r - l)).max((c.y - a.y) / 2.0 / (b - t));
            }
            (at, dist)
        };
        let (yaw, pitch) = (s.yaw + self.orbit[0], (s.pitch + self.orbit[1]).clamp(RISE.0, RISE.1));
        let home: Vec<Vec3> = s.bounds.iter().map(|p| Vec3::from(*p)).collect();
        let (mut at, mut dist) = fit(&home, facing(s.yaw, s.pitch));
        // Що далі від звичного ракурсу, то більше зважаємо на справжні габарити з цього боку.
        let turn = geom::smooth(0.0, 0.6, facing(yaw, pitch).angle_between(facing(s.yaw, s.pitch)));
        if turn > 0.0 {
            let pts: Vec<Vec3> = boxes(self.shot).iter().flat_map(|[a, b]| (0..8).map(move |i| vec3(if i & 1 == 0 { a.x } else { b.x }, if i & 2 == 0 { a.y } else { b.y }, if i & 4 == 0 { a.z } else { b.z }))).collect();
            let (a, d) = fit(&pts, facing(yaw, pitch));
            (at, dist) = (at.lerp(a, turn), dist + (d.max(dist) - dist) * turn);
        }
        Cam { at, yaw, pitch, dist, fov: s.fov, sx: l + r - 1.0, sy: 1.0 - t - b }
    }
    pub fn jump(&mut self) { self.cam = None; self.dusk = self.night as u8 as f32; self.orbit = self.drag; }

    /// Повертає true, якщо потрібен ще кадр.
    pub fn frame(&mut self, dt: f32, size: (u32, u32), r: &mut Renderer, e: &mut wgpu::CommandEncoder) -> bool {
        self.size = (size.0 as f32, size.1 as f32);
        self.t = (self.t + dt) % 192.0;
        let mut live = false;
        self.dirty = false;
        let ease = 1.0 - (-dt * 7.0).exp();
        let mut near = |a: f32, b: f32| if (a - b).abs() < 0.0006 * b.abs().max(1.0) { b } else { live = true; a + (b - a) * ease };
        self.orbit = [near(self.orbit[0], self.drag[0]), near(self.orbit[1], self.drag[1])];
        self.dusk = near(self.dusk, self.night as u8 as f32);
        let to = self.target();
        let mut near3 = |a: Vec3, b: Vec3| vec3(near(a.x, b.x), near(a.y, b.y), near(a.z, b.z));
        let c = self.cam.unwrap_or(to);
        let at = near3(c.at, to.at);
        let c = Cam { at, yaw: near(c.yaw, to.yaw), pitch: near(c.pitch, to.pitch), dist: near(c.dist, to.dist), fov: near(c.fov, to.fov), sx: near(c.sx, to.sx), sy: near(c.sy, to.sy) };
        self.cam = Some(c);

        let set = match self.shot { Shot::Overview | Shot::Rules => 0, Shot::Keyboard => 1, Shot::Mouse => 2, Shot::Headset => 3 };
        let kb_on = set < 2;
        let off = self.asleep[0];
        let mut l = self.light.clone();
        if off { l.effect = 0; }
        self.glow.fill(Vec3::ZERO);
        if kb_on {
            live |= self.fx.step(dt, &l, &self.colors);
            for (c, s) in self.fx.out.iter().zip(&self.splats) {
                // Діод сприймаємо як насичений колір, а складаємо світло лінійно.
                let c = c.powf(2.0);
                if c.element_sum() > 0.002 { for (i, v) in s { self.glow[*i] += c * *v; } }
            }
        }
        let s = &l.strip;
        let sp = [32.0, 62.0, 200.0][s.speed.min(2) as usize] * self.t / 192.0;
        let ink = match s.mode { 0 => Vec3::ZERO, 1 | 2 => hsv(-sp), m => rgb(STRIP_COLORS[s.color.min(6)]) * if m == 4 { 0.5 - 0.5 * (sp * 6.0).cos() } else { 1.0 } };
        let (k, m, h) = (self.offsets[1], self.offsets[2], self.offsets[3]);
        self.parts[k + self.kb.strip].emit = if off { Vec3::ZERO } else { (ink.powf(1.6) * 3.2 + ink * 0.25) * s.brightness as f32 / 4.0 };
        live |= kb_on && !off && [1, 2, 4].contains(&s.mode);

        const ON: Vec3 = vec3(0.95, 0.55, 0.2);
        for (id, (i, at, _)) in &self.kb.keys {
            let d = self.down.entry(*id).or_default();
            let to = d.0 as u8 as f32;
            d.1 = if (to - d.1).abs() < 0.01 { to } else { live = true; d.1 + (to - d.1) * (1.0 - (-dt * 32.0).exp()) };
            let p = &mut self.parts[k + i];
            p.local = Mat4::from_translation(vec3(at.x, CAP_BASE - d.1 * 2.6, at.z));
            p.tint = self.tints.get(id).map_or(Vec4::ZERO, |c| c.extend(0.72));
            p.hi = if self.selected == Some(Hit::Key(*id)) { ON } else if self.pickable && self.hover == Some(Hit::Key(*id)) { vec3(0.5, 0.42, 0.3) } else { Vec3::ZERO };
        }
        for i in &self.kb.knob { self.parts[k + i].hi = if self.selected == Some(Hit::Key(KNOB)) { ON } else if self.pickable && self.hover == Some(Hit::Key(KNOB)) { vec3(0.4, 0.35, 0.25) } else { Vec3::ZERO }; }
        for i in &self.kb.cable { self.parts[k + i].hidden = !self.wired || self.shot != Shot::Keyboard; }
        for (n, i) in self.mouse.zones.iter().enumerate() {
            let on = if self.shot != Shot::Mouse { 0.0 } else if self.selected == Some(Hit::Button(n)) { 1.0 } else if self.hover == Some(Hit::Button(n)) { 0.55 } else { 0.0 };
            let p = &mut self.parts[m + i];
            if n < 2 { (p.alpha, p.color, p.hidden) = (on * 0.34, vec3(0.93, 0.55, 0.22), on == 0.0); } else { p.hi = vec3(0.95, 0.5, 0.15) * on; }
        }
        self.parts[m + self.mouse.led].emit = if self.asleep[1] { Vec3::ZERO } else { vec3(0.12, 0.9, 1.9) };
        self.parts[h + self.head.led].emit = if self.asleep[2] { Vec3::ZERO } else { vec3(0.4, 2.6, 1.0) };
        for (i, p) in self.parts.iter().enumerate() { self.models[i] = self.base[self.group[i]] * p.local; }

        let (near, far, t) = (20.0, 9000.0, 1.0 / (c.fov / 2.0).tan());
        self.eye = c.at + facing(c.yaw, c.pitch) * c.dist;
        // Перспектива зі зсувом центра кадру.
        self.proj = Mat4::from_cols(Vec4::new(t * self.size.1 / self.size.0, 0., 0., 0.), Vec4::new(0., t, 0., 0.), Vec4::new(-c.sx, -c.sy, far / (near - far), -1.0), Vec4::new(0., 0., near * far / (near - far), 0.));
        self.view = look(self.eye, c.at);
        r.render(e, size, &Frame { set, parts: &self.parts, models: &self.models, vp: self.proj * self.view, eye: self.eye, light: vec3(-0.5, 0.95, -0.28).normalize(), kb: self.base[1], night: self.dusk, glow: &self.glow, glow_amount: if kb_on { 1.0 } else { 0.0 } });
        live
    }

    /// Наскільки камеру відвернули від звичного ракурсу, радіани.
    pub fn turned(&self) -> f32 { let v = view_of(self.shot); self.cam.map_or(0.0, |c| facing(c.yaw, c.pitch).angle_between(facing(v.yaw, v.pitch))) }
    /// Точка світу → частка вікна.
    fn project(&self, p: Vec3) -> (f32, f32) { let q = (self.proj * self.view).project_point3(p); (q.x * 0.5 + 0.5, 0.5 - q.y * 0.5) }
    pub fn button_point(&self, i: usize) -> (f32, f32) { self.project(self.base[2].transform_point3(self.mouse.points[i])) }

    /// Що під курсором; x, y — частки вікна.
    pub fn pick(&self, x: f32, y: f32) -> Option<Hit> {
        let p = &self.proj;
        let d = self.view.inverse().transform_vector3(vec3((x * 2.0 - 1.0 + p.z_axis.x) / p.x_axis.x, (1.0 - y * 2.0 + p.z_axis.y) / p.y_axis.y, -1.0)).normalize();
        let local = |g: usize| { let i = self.base[g].inverse(); (i.transform_point3(self.eye), i.transform_vector3(d)) };
        let mut best: (f32, Option<Hit>) = (f32::INFINITY, None);
        let mut boxed = |(o, r): (Vec3, Vec3), lo: Vec3, hi: Vec3, hit: Hit| {
            let (a, b) = ((lo - o) / r, (hi - o) / r);
            let (n, f) = (a.min(b).max_element().max(0.0), a.max(b).min_element());
            if n < f && n < best.0 { best = (n, Some(hit)); }
        };
        match self.shot {
            Shot::Keyboard => {
                let ray = local(1);
                for (id, (_, at, half)) in &self.kb.keys { boxed(ray, vec3(at.x - half.x * 0.92, 2.0, at.z - half.y * 0.95), vec3(at.x + half.x * 0.92, at.y, at.z + half.y * 0.85), Hit::Key(*id)); }
                let (kx, kz) = ((KNOB_AT.0 - W / 2.0) * U, (KNOB_AT.1 - H / 2.0) * U);
                boxed(ray, vec3(kx - 9.0, 6.0, kz - 9.0), vec3(kx + 9.0, 19.0, kz + 9.0), Hit::Key(KNOB));
            }
            Shot::Mouse => {
                let (o, r) = local(2);
                for (i, g) in self.zones.iter().enumerate() {
                    let shift = self.mouse.dev.parts[self.mouse.zones[i]].local.w_axis.truncate();
                    // Дрібні кнопки мають перевагу над великими накладками.
                    if let Some(t) = g.hit(o - shift, r) { let t = t - if i > 1 { 4.0 } else { 0.0 }; if t < best.0 { best = (t, Some(Hit::Button(i))); } }
                }
            }
            Shot::Headset => {}
            _ => {
                boxed(local(1), vec3(-163.0, -15.0, -73.0), vec3(163.0, 12.0, 73.0), Hit::Keyboard);
                boxed(local(2), vec3(-30.0, 0.0, -57.0), vec3(30.0, 38.0, 57.0), Hit::Mouse);
                boxed(local(3), vec3(-88.0, 0.0, -40.0), vec3(88.0, 192.0, 40.0), Hit::Headset);
            }
        }
        best.1
    }
}
