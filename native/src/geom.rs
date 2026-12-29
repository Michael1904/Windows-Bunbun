//! Геометрія: поверхні з сітки точок і оболонки з кілець. Усе в міліметрах, y угору, z до користувача.
use glam::{Vec2, Vec3, vec2, vec3};

#[derive(Default, Clone)]
pub struct Geo {
    pub pos: Vec<Vec3>,
    pub nor: Vec<Vec3>,
    pub uv: Vec<Vec2>,
    pub idx: Vec<u32>,
}

#[derive(Default, Clone, Copy)]
pub struct Opt {
    /// Поверхня замкнена по u.
    pub wrap: bool,
    pub flip: bool,
}
pub const WRAP: Opt = Opt { wrap: true, flip: false };
pub const FLIP: Opt = Opt { wrap: false, flip: true };
pub const BOTH: Opt = Opt { wrap: true, flip: true };

impl Geo {
    pub fn uv(mut self, f: impl Fn(Vec3, Vec2) -> Vec2) -> Self {
        for (p, t) in self.pos.iter().zip(&mut self.uv) {
            *t = f(*p, *t);
        }
        self
    }
    /// Повертає поверхню лицем від точки c: від цього залежить запечене світло.
    pub fn outward(mut self, c: Vec3) -> Self {
        let sum: f32 = self.idx.chunks_exact(3).map(|t| { let [a, b, d] = [0, 1, 2].map(|i| self.pos[t[i] as usize]); (b - a).cross(d - a).dot((a + b + d) / 3.0 - c) }).sum();
        if sum < 0.0 {
            for t in self.idx.chunks_exact_mut(3) { t.swap(1, 2); }
            for n in &mut self.nor { *n = -*n; }
        }
        self
    }
    /// Те саме для замкненої оболонки.
    pub fn closed(self) -> Self { let c = self.pos.iter().sum::<Vec3>() / self.pos.len() as f32; self.outward(c) }
    /// Довжина променя до першого трикутника.
    pub fn hit(&self, o: Vec3, d: Vec3) -> Option<f32> {
        let mut best: Option<f32> = None;
        for t in self.idx.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| self.pos[t[i] as usize]);
            let (e, f) = (b - a, c - a);
            let h = d.cross(f);
            let k = e.dot(h);
            if k.abs() < 1e-9 {
                continue;
            }
            let s = o - a;
            let u = s.dot(h) / k;
            let q = s.cross(e);
            let v = d.dot(q) / k;
            let t = f.dot(q) / k;
            if (0.0..=1.0).contains(&u) && v >= 0.0 && u + v <= 1.0 && t > 0.0 && best.is_none_or(|b| t < b) {
                best = Some(t);
            }
        }
        best
    }
}

/// Поверхня з точок f(u, v) із гладкими нормалями.
pub fn sheet(nu: usize, nv: usize, o: Opt, f: impl Fn(f32, f32) -> Vec3) -> Geo {
    let mut g = Geo::default();
    for j in 0..=nv {
        for i in 0..=nu {
            let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
            g.pos.push(f(u, v));
            g.uv.push(vec2(u, v));
        }
    }
    g.nor = vec![Vec3::ZERO; g.pos.len()];
    let at = |i: usize, j: usize| (j * (nu + 1) + i) as u32;
    for j in 0..nv {
        for i in 0..nu {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            for t in [[a, b, c], [a, c, d]] {
                let t = if o.flip { [t[0], t[2], t[1]] } else { t };
                let p = t.map(|k| g.pos[k as usize]);
                let n = (p[1] - p[0]).cross(p[2] - p[0]);
                // Вироджені трикутники на полюсах лише заважали б тіням.
                if n.length_squared() < 1e-14 {
                    continue;
                }
                g.idx.extend(t);
                for k in t {
                    g.nor[k as usize] += n;
                }
            }
        }
    }
    if o.wrap {
        for j in 0..=nv {
            let (a, b) = (at(0, j) as usize, at(nu, j) as usize);
            let s = g.nor[a] + g.nor[b];
            (g.nor[a], g.nor[b]) = (s, s);
        }
    }
    for n in &mut g.nor {
        *n = n.normalize_or(Vec3::Y);
    }
    g
}

/// Кільця однакової довжини, з'єднані в оболонку.
pub fn loft(rings: &[Vec<Vec3>], flip: bool) -> Geo {
    let (n, m) = (rings[0].len(), rings.len() - 1);
    sheet(n, m, Opt { wrap: true, flip }, |u, v| rings[(v * m as f32).round() as usize][(u * n as f32).round() as usize % n])
}

/// Прямокутник зі скругленими кутами в площині xz.
pub fn rounded(w: f32, d: f32, r: f32, y: f32, cx: f32, cz: f32, seg: usize) -> Vec<Vec3> {
    let (hw, hd) = (w / 2.0, d / 2.0);
    let r = r.min(hw).min(hd);
    let corners = [(hw - r, hd - r), (-hw + r, hd - r), (-hw + r, -hd + r), (hw - r, -hd + r)];
    corners
        .iter()
        .enumerate()
        .flat_map(|(a, &(x, z))| {
            (0..=seg).map(move |i| {
                let t = (a as f32 + i as f32 / seg as f32) * std::f32::consts::FRAC_PI_2;
                vec3(cx + x + t.cos() * r, y, cz + z + t.sin() * r)
            })
        })
        .collect()
}

/// Те саме з проміжними точками на прямих сторонах: інакше вигин верху ламається на грані.
pub fn dense(ring: &[Vec3], corner: usize, side: usize) -> Vec<Vec3> {
    let mut o = Vec::with_capacity(ring.len() + 4 * side);
    for (i, p) in ring.iter().enumerate() {
        o.push(*p);
        if i % (corner + 1) == corner {
            let q = ring[(i + 1) % ring.len()];
            o.extend((1..side).map(|k| p.lerp(q, k as f32 / side as f32)));
        }
    }
    o
}

pub fn circle(n: usize, r: f32, y: f32) -> Vec<Vec3> {
    (0..n).map(|i| { let a = i as f32 / n as f32 * std::f32::consts::TAU; vec3(a.cos() * r, y, a.sin() * r) }).collect()
}

/// Точіння: профіль (радіус, висота) навколо y; knurl — глибина насічки на бічній поверхні.
pub fn lathe(n: usize, profile: &[(f32, f32)], knurl: impl Fn(usize, f32) -> f32) -> Geo {
    let rings: Vec<_> = profile
        .iter()
        .enumerate()
        .map(|(j, &(r, y))| circle(n, 1.0, 0.0).into_iter().enumerate().map(|(i, p)| { let q = r - knurl(j, i as f32 / n as f32); vec3(p.x * q, y, p.z * q) }).collect())
        .collect();
    loft(&rings, true)
}

pub fn clamp01(x: f32) -> f32 { x.clamp(0.0, 1.0) }
pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = clamp01((x - a) / (b - a)); t * t * (3.0 - 2.0 * t) }
/// Степінь зі збереженням знака.
pub fn spow(x: f32, e: f32) -> f32 { x.abs().powf(e) * x.signum() }

/// Многокутник зі скругленими кутами.
pub fn round_poly(p: &[Vec2], r: f32, seg: usize) -> Vec<Vec2> {
    let n = p.len();
    (0..n)
        .flat_map(|i| {
            let (c, a, b) = (p[i], p[(i + n - 1) % n], p[(i + 1) % n]);
            let (s, e) = (c + (a - c).normalize() * r, c + (b - c).normalize() * r);
            (0..=seg).map(move |j| { let t = j as f32 / seg as f32; s * (1.0 - t) * (1.0 - t) + c * 2.0 * t * (1.0 - t) + e * t * t })
        })
        .collect()
}
/// Той самий контур, розсунутий назовні на d.
pub fn offset(p: &[Vec2], d: f32) -> Vec<Vec2> {
    let n = p.len();
    let area: f32 = (0..n).map(|i| p[i].perp_dot(p[(i + 1) % n])).sum();
    (0..n)
        .map(|i| {
            let (a, b) = ((p[i] - p[(i + n - 1) % n]).normalize_or_zero(), (p[(i + 1) % n] - p[i]).normalize_or_zero());
            let t = (a + b).normalize_or_zero();
            p[i] + vec2(t.y, -t.x) * d * area.signum()
        })
        .collect()
}
