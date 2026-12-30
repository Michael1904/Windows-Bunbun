//! Прев'ю ефектів F75. Приблизне: характер руху й порядок швидкостей, не копія прошивки.
use crate::data::KEYS;
use glam::Vec3;
use std::collections::HashMap;

const ROWS: i32 = 6;
const COLS: i32 = 15;

#[derive(Clone, PartialEq, Debug)]
pub struct Strip { pub mode: u8, pub color: usize, pub brightness: u8, pub speed: u8 }
#[derive(Clone, PartialEq, Debug)]
pub struct Light { pub effect: u8, pub brightness: u8, pub speed: u8, pub slot: u8, pub reverse: bool, pub color: Vec3, pub strip: Strip }

pub fn hsv(h: f32) -> Vec3 {
    let h = h.rem_euclid(1.0) * 6.0;
    let f = h.fract();
    let c = match h as i32 { 0 => [1.0, f, 0.0], 1 => [1.0 - f, 1.0, 0.0], 2 => [0.0, 1.0, f], 3 => [0.0, 1.0 - f, 1.0], 4 => [f, 0.0, 1.0], _ => [1.0, 0.0, 1.0 - f] };
    Vec3::from(c)
}
/// Інтервал кроку ефекту, мс.
fn step_ms(effect: u8, speed: u8) -> f32 {
    let t: [f32; 5] = match effect {
        2 => [64., 54., 44., 34., 24.], 3 => [59., 50., 40., 30., 21.], 4 => [100., 68., 67., 35., 34.], 5 => [131., 131., 99., 67., 35.], 7 => [107., 104., 69., 36., 35.], 8 => [130., 130., 98., 66., 34.],
        10 => [129., 97., 97., 65., 33.], 11 => [47., 41., 35., 29., 23.], 12 => [63., 56., 50., 47., 37.], 13 => [140., 107., 107., 74., 42.], 15 => [58., 50., 42., 34., 27.], 16 => [46., 36., 26., 16., 15.6], 17 => [50., 40., 30., 20., 19.], _ => [50.; 5],
    };
    t[speed.min(4) as usize]
}

struct Wave { at: (i32, i32), r: i32 }

pub struct Effects {
    pub out: Vec<Vec3>,
    cells: Vec<(i32, i32)>,
    grid: HashMap<(i32, i32), usize>,
    ink: Vec<Vec3>,
    level: Vec<f32>,
    rise: Vec<bool>,
    waves: Vec<Wave>,
    drops: Vec<(i32, i32)>,
    t: f32,
    n: i64,
    effect: u8,
    snake: i32,
    seed: u32,
    multi: bool,
    color: Vec3,
}

impl Default for Effects {
    fn default() -> Self {
        let n = KEYS.len();
        let cells: Vec<_> = KEYS.iter().map(|k| ((k.id % 6) as i32, (k.id / 6) as i32)).collect();
        let grid = cells.iter().enumerate().map(|(i, c)| (*c, i)).collect();
        Self { out: vec![Vec3::ZERO; n], cells, grid, ink: vec![Vec3::ZERO; n], level: vec![0.0; n], rise: vec![false; n], waves: vec![], drops: vec![], t: 0.0, n: 0, effect: 255, snake: 0, seed: 0x9e37_79b9, multi: true, color: Vec3::ONE }
    }
}

/// Мініатюри всіх ефектів: кожна живе своїм життям, реактивні натискають клавіші самі.
#[derive(Default)]
pub struct Demos { list: HashMap<u8, (Effects, f32)> }
impl Demos {
    pub fn step(&mut self, dt: f32, l: &Light, colors: &HashMap<u8, Vec3>) -> &[Vec3] {
        let (fx, wait) = self.list.entry(l.effect).or_default();
        // Перший показ одразу з картинкою, а не з чорної клавіатури.
        let first = fx.effect != l.effect;
        for _ in 0..if first { 40 } else { 1 } {
            let dt = if first { 0.05 } else { dt };
            fx.step(dt, l, colors);
            *wait -= dt;
            if matches!(l.effect, 4 | 7 | 12) && *wait <= 0.0 {
                let i = (fx.random() * KEYS.len() as f32) as usize % KEYS.len();
                fx.press(KEYS[i].id);
                *wait = if l.effect == 12 { 0.16 } else { 0.9 };
            }
        }
        &fx.out
    }
}

impl Effects {
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn press(&mut self, id: u8) {
        let Some(i) = KEYS.iter().position(|k| k.id == id) else { return };
        match self.effect { 12 => self.light(i), 4 | 7 => self.waves.push(Wave { at: self.cells[i], r: 0 }), _ => {} }
    }
    fn light(&mut self, i: usize) {
        self.ink[i] = if self.multi { hsv(self.random()) } else { self.color };
        self.level[i] = 1.0;
    }
    fn hit(&mut self, r: i32, c: i32) { if let Some(&i) = self.grid.get(&(r, c)) { self.light(i); } }

    /// Повертає true, поки картинка рухається.
    pub fn step(&mut self, dt: f32, l: &Light, colors: &HashMap<u8, Vec3>) -> bool {
        let (e, k) = (l.effect, l.brightness as f32 / 9.0);
        (self.multi, self.color) = (l.slot == 7, l.color);
        if e != self.effect {
            (self.effect, self.t, self.n, self.snake) = (e, 0.0, 0, 0);
            self.waves.clear();
            self.drops.clear();
            self.level.fill(0.0);
            self.rise.fill(false);
        }
        let (multi, color) = (self.multi, self.color);
        let centre = |r: i32, c: i32, s: f32| ((c - 7) as f32).hypot((r as f32 - 2.5) * s);
        let mut put = |f: &dyn Fn(i32, i32, usize) -> Vec3| for i in 0..self.cells.len() { let (r, c) = self.cells[i]; self.out[i] = f(r, c, i) * k; };
        match e {
            0 => { put(&|_, _, _| Vec3::ZERO); return false; }
            21 => { put(&|_, _, i| colors.get(&KEYS[i].id).copied().unwrap_or_default()); return false; }
            1 => { put(&|r, c, _| if multi { hsv(centre(r, c, 1.6) / 15.0) } else { color }); return false; }
            _ => {}
        }
        let ms = step_ms(e, l.speed);
        self.t += dt.min(0.2) * 1000.0;
        let steps = (self.t / ms) as i64;
        self.t -= steps as f32 * ms;
        self.n += steps;
        let dir = if l.reverse { 1.0 } else { -1.0 };
        // Періоди ефектів ділять 38400, тож лічильник можна згорнути без стрибка.
        let p = (self.n % 38400) as f32 + self.t / ms;
        let tau = std::f32::consts::TAU;
        match e {
            2 => { let b = 0.5 - 0.5 * (p / 100.0 * tau).cos(); put(&|_, c, _| (if multi { hsv(c as f32 * 11.0 / 192.0) } else { color }) * b * b) }
            3 => put(&|_, _, _| hsv(p / 192.0)),
            11 => put(&|_, c, _| if multi { hsv((dir * p * 2.0 + c as f32 * 7.0) / 192.0) } else { color * (0.5 + 0.5 * ((dir * p * 2.0 + c as f32 * 10.0) / 60.0 * tau).cos()).powi(2) }),
            15 => put(&|r, c, _| hsv(((r as f32 - 2.5) * 1.3).atan2((c - 7) as f32) / tau * 2.0 + dir * p / 128.0)),
            16 => put(&|r, _, _| hsv((dir * p + r as f32 * 25.0) / 192.0)),
            17 => put(&|r, c, _| hsv((-p * 2.0 + centre(r, c, 1.3) * 13.0) / 192.0)),
            _ => {}
        }
        if ![4, 5, 7, 8, 10, 12, 13].contains(&e) { return ![0, 1, 21].contains(&e); }
        for _ in 0..steps { self.advance(e); }
        let fade = dt / match e { 12 => ms * 32.0 / 1000.0, 13 => 0.55, _ => 1.06 };
        for i in 0..self.level.len() {
            if self.rise[i] { self.level[i] += fade; if self.level[i] >= 1.0 { self.rise[i] = false; } } else { self.level[i] = (self.level[i] - fade).max(0.0); }
            self.out[i] = self.ink[i] * self.level[i].min(1.0) * k;
        }
        // Реактивні ефекти без натискань стоять, решта рухається сама.
        !matches!(e, 4 | 7 | 12) || !self.waves.is_empty() || self.level.iter().any(|l| *l > 0.0)
    }

    fn advance(&mut self, e: u8) {
        if e == 13 && self.n % 6 == 0 { self.waves.push(Wave { at: (if self.n % 12 != 0 { 0 } else { ROWS - 1 }, 6), r: 0 }); }
        if e == 5 { let c = (self.random() * COLS as f32) as i32; self.drops.push((0, c)); }
        for (r, c) in std::mem::take(&mut self.drops) { self.hit(r, c); if r + 1 < ROWS { self.drops.push((r + 1, c)); } }
        for mut w in std::mem::take(&mut self.waves) {
            let (r0, c0) = w.at;
            if e == 4 { self.hit(r0, c0 - w.r); self.hit(r0, c0 + w.r); } else { for r in 0..ROWS { let d = w.r - (r - r0).abs(); if d >= 0 { self.hit(r, c0 - d); self.hit(r, c0 + d); } } }
            w.r += 1;
            if w.r < 22 { self.waves.push(w); }
        }
        if e == 8 { for _ in 0..2 { let i = (self.random() * self.level.len() as f32) as usize; if self.level[i] == 0.0 { self.ink[i] = if self.multi { hsv(self.random()) } else { self.color }; self.rise[i] = true; } } }
        if e == 10 {
            let all = ROWS * COLS;
            let s = self.snake % (all * 2);
            self.snake += 1;
            let n = if s < all { s } else { all * 2 - 1 - s };
            let (r, c) = (n / COLS, n % COLS);
            self.hit(r, if r % 2 == 1 { COLS - 1 - c } else { c });
        }
    }
}
