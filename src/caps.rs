//! Обличчя ковпачків: написи й малюнки набору. Один SVG на всі клавіші стає атласом текстур.
//! Система координат ковпачка: 100 одиниць на крок клавіші, y донизу, до користувача.
use crate::data::{KEYS, Key, Tone};
use glam::{Vec2, Vec4, vec4};
use resvg::{tiny_skia, usvg};
use std::{collections::HashMap, fmt::Write};

const INK: &str = "#2b2f38";
const SKY: &str = "#a9d6de";
const SEA: &str = "#5b97cf";
const SAND: &str = "#ebe4d6";
const CLOUD: &str = "#f7f5ee";
const LEAF: &str = "#7db592";
const POT: &str = "#b8655a";
const VAN: &str = "#eda45c";
const NONE: &str = "none";

struct G(String);
impl G {
    fn path(&mut self, d: &str, fill: &str, stroke: &str, w: f32) { let _ = write!(self.0, r#"<path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{w}"/>"#); }
    fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, fill: &str, stroke: &str, w: f32, rot: f32) {
        let _ = write!(self.0, r#"<ellipse rx="{rx}" ry="{ry}" transform="translate({x} {y}) rotate({})" fill="{fill}" stroke="{stroke}" stroke-width="{w}"/>"#, rot.to_degrees());
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, fill: &str) { let _ = write!(self.0, r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{fill}"/>"#); }
    fn group(&mut self, t: String, f: impl FnOnce(&mut G)) { let _ = write!(self.0, r#"<g transform="{t}">"#); f(self); self.0 += "</g>"; }
    fn dot(&mut self, x: f32, y: f32, r: f32) { self.oval(x, y, r, r * 1.2, INK, NONE, 0.0, 0.0); }
    fn bird(&mut self, x: f32, y: f32, s: f32, flip: f32) { self.group(format!("translate({x} {y}) scale({} {s})", s * flip), |g| g.path("M-9 2 Q-4 0 -1 1 Q3 -4 9 -7 Q6 0 3 3 Q-2 6 -9 2Z", CLOUD, INK, 1.2 / s)); }
    fn text(&mut self, s: &str, x: f32, y: f32, size: f32, ink: &str, end: bool) {
        let s = s.replace('&', "&amp;").replace('<', "&lt;");
        let _ = write!(self.0, r#"<text x="{x}" y="{y}" font-family="Arial" font-weight="700" font-size="{size}" fill="{ink}" text-anchor="{}">{s}</text>"#, if end { "end" } else { "start" });
    }
    fn arrow(&mut self, x: f32, y: f32, dx: f32, dy: f32, s: f32, ink: &str) {
        let (hx, hy) = (x + dx * s, y + dy * s);
        self.path(&format!("M{} {} L{hx} {hy} M{} {} L{hx} {hy} L{} {}", x - dx * s, y - dy * s, hx - dx * 7.0 - dy * 6.0, hy - dy * 7.0 - dx * 6.0, hx - dx * 7.0 + dy * 6.0, hy - dy * 7.0 + dx * 6.0), NONE, ink, 3.4);
    }
}

fn space(g: &mut G) {
    g.rect(0.0, 0.0, 625.0, 100.0, SKY);
    g.path("M0 31 Q90 27 200 31 T420 32 T625 31 V56 H0Z", SEA, NONE, 0.0);
    g.path("M0 38 Q100 35 230 39 T470 39 T625 38 V44 Q500 41 330 45 T0 43Z", "#6ba6da", NONE, 0.0);
    g.rect(0.0, 52.0, 625.0, 50.0, SAND);
    g.rect(0.0, 77.0, 625.0, 25.0, "#8b7a73");
    g.path("M0 52 H625", NONE, INK, 1.4);
    for y in [34, 39, 44] { g.path(&format!("M14 {y} H500"), NONE, INK, 0.9); }
    for x in [17, 98, 206] { g.path(&format!("M{} 30 H{} V53 H{}Z", x - 3, x + 3, x - 3), CLOUD, INK, 1.2); }
    for (x, y, s) in [(73.0, 17.0, 1.05), (140.0, 23.0, 1.0), (184.0, 20.0, 1.05), (268.0, 23.0, 1.05)] { g.bird(x, y, s, 1.0); }
    for x in [62, 85, 107] { g.path(&format!("M{x} 60 h9 l-4 20 h-9Z"), CLOUD, INK, 1.0); }
    g.path("M545 79 Q538 66 545 57 Q537 46 548 40 Q549 29 561 31 Q567 20 580 25 Q592 20 598 32 Q611 34 608 47 Q617 57 610 68 Q612 80 602 82 Z", LEAF, INK, 1.6);
    for d in ["M556 50 l8 5 l-3 -9", "M578 42 l7 7 l0 -10", "M590 62 l8 4 l-1 -9", "M566 68 l8 4 l-2 -9"] { g.path(d, NONE, "#5c9474", 1.8); }
    for (c, w) in [(INK, 5.0), (CLOUD, 2.8)] { g.path("M503 51 L545 54 V79 H503Z M524 53 V79 M503 65 H545 M506 79 V88 M541 79 V88", NONE, c, w); }
    g.path("M483 52 h6 V93 h-6Z", "#7d5a4c", INK, 1.2);
    g.path("M467 36 Q464 14 484 13 Q505 13 503 36 Q498 28 486 29 Q474 29 467 36Z", "#7d5147", INK, 1.6);
    g.oval(485.0, 38.0, 14.0, 16.0, "#e3c3a4", INK, 1.6, 0.0);
    g.path("M477 42 L487 29 M483 46 L493 33", NONE, "#f6e2cb", 2.0);
    g.path("M222 78 Q219 66 226 58 Q250 53 274 52 L304 22 Q312 16 340 16 L428 17 Q444 18 449 30 L463 60 Q470 70 465 82 L455 86 H232 Q222 86 222 78Z", VAN, INK, 2.0);
    g.path("M222 74 H467", NONE, "#c97e3d", 1.6);
    g.path("M280 52 L307 24 Q311 21 318 21 L376 22 V53Z", SKY, INK, 1.8);
    g.path("M280 52 L292 40 H376 V53Z", SEA, NONE, 0.0);
    g.path("M388 23 L420 23 Q431 24 433 34 L434 53 H388Z", SKY, INK, 1.8);
    g.path("M388 40 H433 V53 H388Z", SEA, NONE, 0.0);
    g.path("M441 26 Q450 34 456 53 L446 53Z", SEA, INK, 1.3);
    let bunny = |g: &mut G, x: f32, y: f32, s: f32, face: bool| g.group(format!("translate({x} {y}) scale({s})"), |g| {
        g.path(if face { "M-9 -8 Q-13 -21 -7 -22 Q-2 -21 -3 -10 L3 -10 Q3 -21 8 -22 Q13 -20 9 -7 Q15 2 10 10 H-10 Q-15 1 -9 -8Z" } else { "M-15 2 Q-16 -9 -4 -9 Q-1 -22 6 -24 Q11 -22 5 -10 Q14 -23 19 -20 Q21 -13 11 -6 Q17 3 11 11 H-7 Q-15 11 -15 2Z" }, CLOUD, INK, 1.5 / s);
        if face { g.dot(-5.0, -1.0, 1.3); g.dot(5.0, -1.0, 1.3); g.oval(0.0, 4.0, 2.2, 1.8, "#d98d88", INK, 1.0, 0.0); } else { g.dot(-6.0, -1.0, 1.6); g.oval(-4.0, 5.0, 2.6, 1.6, "#f0c2bd", NONE, 0.0, 0.0); }
    });
    bunny(g, 347.0, 43.0, 1.05, false);
    bunny(g, 411.0, 43.0, 0.95, true);
    g.path("M311 53 V31", NONE, "#a86a34", 3.0);
    g.oval(288.0, 56.0, 11.0, 7.0, VAN, INK, 1.6, 0.0);
    g.path("M376 60 h9 v4 h-9Z", "#f6cf9f", INK, 1.1);
    g.path("M448 60 q8 2 9 12 l-8 1Z", "#d8623d", INK, 1.3);
    g.path("M224 66 q9 -2 11 5 l-12 1Z", CLOUD, INK, 1.1);
    for x in [266.0, 424.0] { g.oval(x, 86.0, 15.0, 11.0, "#3e3b40", INK, 1.6, 0.0); g.oval(x, 86.0, 7.0, 5.0, "#9b979a", INK, 1.0, 0.0); }
}

fn lshift(g: &mut G) {
    g.rect(0.0, 0.0, 225.0, 100.0, SKY);
    g.path("M124 100 V72 Q131 62 141 67 Q145 78 158 80 Q168 80 172 72 Q184 60 197 70 Q212 80 225 88 V104 H124Z", CLOUD, INK, 2.0);
    g.path("M0 58 Q6 47 17 52 Q29 46 36 57 Q42 62 40 68 Q50 47 63 44 Q66 32 81 35 Q90 20 104 28 Q119 27 121 41 Q134 48 128 62 Q133 72 126 80 V104 H0Z", CLOUD, INK, 2.0);
    g.path("M36 57 Q42 62 40 68 Q50 66 53 78 M92 47 l5 -5 M80 97 q8 -6 14 -1 M160 95 q5 -6 1 -11", NONE, INK, 1.8);
    g.bird(39.0, 31.0, 0.95, 1.0);
    g.bird(142.0, 45.0, 0.55, -1.0);
    g.bird(151.0, 58.0, 0.55, -1.0);
}

fn backspace(g: &mut G) {
    g.rect(0.0, 0.0, 200.0, 100.0, SAND);
    g.rect(84.0, 0.0, 116.0, 100.0, SKY);
    g.path("M53 0 H80 Q84 30 86 60 Q84 80 72 100 H50 Q58 60 53 0Z", SEA, NONE, 0.0);
    g.path("M78 0 Q88 4 84 16 Q92 24 87 38 Q95 52 88 64 Q88 80 72 100 H88 L110 60 L100 0Z", LEAF, INK, 1.6);
    g.path("M86 0 Q83 8 87 16 Q91 26 89 38 Q98 54 90 68 Q90 86 80 104 H122 Q132 92 142 76 Q156 84 172 77 Q186 78 188 62 Q198 48 182 41 Q178 30 166 31 Q170 16 157 15 Q150 0 138 0Z", CLOUD, INK, 2.0);
    g.path("M112 14 l-7 8 l8 6 q4 5 2 12 M144 9 q-9 -1 -9 9 q-1 5 -8 4 M100 62 q14 6 17 14 q0 8 -6 16", NONE, INK, 1.7);
    g.path("M55 0 Q60 50 50 100 M66 0 Q71 50 60 100", NONE, INK, 1.3);
    for y in [19, 52, 86] { g.path(&format!("M54 {} H74 V{} H54Z", y - 3, y + 2), CLOUD, INK, 1.1); }
    g.path("M42 8 q8 -5 13 2 l8 -1 q1 4 -6 4 l6 3 q-1 4 -8 2 q-6 7 -13 1 q-4 -6 0 -11Z", CLOUD, INK, 1.4);
}

fn esc(g: &mut G) {
    g.path("M50 13 Q68 20 60 35 Q52 44 39 39 Q53 37 54 27 Q55 19 50 13Z", CLOUD, INK, 1.8);
    for (x, y, s) in [(24.0f32, 34.0f32, 4.5f32), (70.0, 42.0, 3.8), (27.0, 17.0, 3.0)] {
        g.path(&format!("M{x} {} Q{x} {y} {} {y} Q{x} {y} {x} {} Q{x} {y} {} {y} Q{x} {y} {x} {}Z", y - s, x + s, y + s, x - s, y - s), CLOUD, INK, 1.0);
    }
    g.path("M-6 62 Q8 48 19 52 Q30 45 37 56 Q44 57 45 67 Q48 58 57 59 Q64 49 74 56 Q86 52 90 62 L106 66 V108 H-6Z", CLOUD, INK, 2.0);
}
fn sign(g: &mut G) {
    g.path("M33 19 L44 17 L40 66 L25 65Z", "#c99258", INK, 1.8);
    g.path("M37 17 Q38 14 42 14 L70 14 Q74 14 74 18 L77 66 H69 L67 56 H50 L48 68 H39Z", "#e8bd84", INK, 1.8);
    g.path("M53 26 H66 M55 36 H68 M54 46 H66", NONE, INK, 1.7);
    g.path("M44 33 l2 2 l3 -2 v7 h-5Z", CLOUD, INK, 1.1);
}
fn plant(g: &mut G) {
    g.path("M50 52 Q50 36 53 22 M50 44 L41 38 M51 38 L62 33", NONE, "#4d7d5e", 2.4);
    for (x, y, a, b, r) in [(53.0, 20.0, 6.5, 9.0, 0.2), (39.0, 34.0, 6.0, 8.5, -0.8), (64.0, 29.0, 6.0, 8.5, 0.9), (58.0, 39.0, 5.0, 7.0, 1.0)] { g.oval(x, y, a, b, LEAF, INK, 1.7, r); }
    g.path("M36 49 H65 L64 56 H62 L59 73 H42 L39 56 H37Z", POT, INK, 1.8);
    g.path("M39 56 H62 M46 64 H54", NONE, INK, 1.4);
}
fn rabbit(g: &mut G) {
    g.path("M67 58 L77 31", NONE, "#4d7d5e", 2.2);
    g.path("M71 48 q8 -4 9 -1 q-3 6 -9 4Z", LEAF, INK, 1.2);
    for i in 0..5 { let a = i as f32 * 1.257; g.oval(78.0 + a.cos() * 5.0, 26.0 + a.sin() * 5.0, 4.0, 4.0, "#d9727d", INK, 1.1, 0.0); }
    g.oval(78.0, 26.0, 2.6, 2.6, "#f3d27a", INK, 1.0, 0.0);
    g.path("M37 27 Q29 13 35 10 Q42 11 44 24 L53 24 Q54 10 61 10 Q67 14 60 28 Q68 37 61 46 Q67 58 58 67 Q62 72 56 73 Q51 73 51 69 H45 Q45 73 40 73 Q35 72 39 67 Q30 58 37 46 Q30 36 37 27Z", CLOUD, INK, 1.8);
    g.path("M42 34 q2 -3 4 0 M52 34 q2 -3 4 0", NONE, INK, 1.6);
    g.oval(49.0, 39.0, 2.2, 2.0, "#c96a63", INK, 1.0, 0.0);
    for x in [40.0, 58.0] { g.oval(x, 39.5, 3.0, 2.0, "#f0b7b1", NONE, 0.0, 0.0); }
    g.path("M58 52 Q64 55 68 51 M39 52 Q34 57 29 55", NONE, INK, 1.8);
    g.path("M18 52 L31 50 L30 61 Q24 65 19 61Z M20 52 Q23 43 29 51", "#e0b06f", INK, 1.4);
}
fn aloe(g: &mut G) {
    for d in ["M45 48 Q29 42 20 48 Q26 34 46 42Z", "M56 48 Q72 42 81 48 Q75 34 54 42Z", "M44 46 Q31 34 25 22 Q42 25 50 44Z", "M56 46 Q69 34 76 22 Q58 25 50 44Z", "M45 47 Q42 26 51 13 Q60 26 56 47Z"] { g.path(d, LEAF, INK, 1.7); }
    g.path("M32 46 H69 L68 55 H66 L62 74 H39 L35 55 H33Z", POT, INK, 1.8);
    g.path("M46 61 H55", NONE, INK, 1.6);
}

fn cap(g: &mut G, k: &Key) {
    let (paper, ink) = match k.tone { Tone::Cream => ("#ebe4d6", "#5b6a9e"), Tone::Blue => ("#8f9cc2", "#f3efe6"), Tone::Green => ("#5d8a6d", "#f3efe6"), Tone::Art => (SKY, INK) };
    g.rect(0.0, 0.0, k.w * 100.0, 100.0, paper);
    match k.id { 0 => return esc(g), 4 => return lshift(g), 9 => return plant(g), 14 => return sign(g), 15 => return rabbit(g), 21 => return aloe(g), 35 => return space(g), 79 => return backspace(g), _ => {} }
    // Написи трохи нижче від ребра ковпачка, щоб не загиналися на задній бік.
    let l = k.legend.as_str();
    g.group("translate(1 5)".into(), |g| match l {
        "↑" => g.arrow(50.0, 42.0, 0.0, -1.0, 13.0, ink),
        "↓" => g.arrow(50.0, 42.0, 0.0, 1.0, 13.0, ink),
        "←" => g.arrow(50.0, 42.0, -1.0, 0.0, 13.0, ink),
        "→" => g.arrow(50.0, 42.0, 1.0, 0.0, 13.0, ink),
        "Enter" => { g.arrow(62.0, 45.0, -1.0, 0.0, 16.0, ink); g.path("M78 45 L78 36", NONE, ink, 3.4); g.text(l, 90.0, 52.0, 21.0, ink, false); }
        "Tab" => { g.arrow(40.0, 22.0, -1.0, 0.0, 14.0, ink); g.arrow(40.0, 64.0, 1.0, 0.0, 14.0, ink); g.path("M24 15 V29 M56 57 V71", NONE, ink, 3.4); g.text(l, 23.0, 50.0, 20.0, ink, false); }
        "Shift" => { g.path("M37 24 L52 41 H44 V58 H30 V41 H22Z", NONE, ink, 3.0); g.text(l, 62.0, 50.0, 20.0, ink, false); }
        "Delete" => g.text(l, 80.0, 46.0, 19.0, ink, true),
        "PgUp" | "PgDn" | "End" => g.text(l, 80.0, 46.0, 21.0, ink, true),
        _ if l.contains('\n') => { let (up, low) = l.split_once('\n').unwrap(); g.text(up, 24.0, 34.0, 24.0, ink, false); g.text(low, 24.0, 68.0, 24.0, ink, false); }
        _ if l.len() == 1 => g.text(l, 23.0, 40.0, 31.0, ink, false),
        _ if l.starts_with('F') && l != "Fn" => g.text(l, 24.0, 46.0, if l.len() > 2 { 21.0 } else { 22.0 }, ink, false),
        _ => g.text(l, 23.0, 48.0, 20.0, ink, false),
    });
    if k.id == 27 || k.id == 45 { let _ = write!(g.0, r##"<rect x="40" y="68" width="20" height="4" rx="2" fill="#cfc7b6"/>"##); }
}

pub const ATLAS: (u32, u32) = (4096, 2048);
const PX: f32 = 208.0;

/// Дрібні знаки, вирізані за яскравістю.
#[derive(Clone, Copy, Default)]
pub struct Decals { pub logo: Vec4, pub power: Vec4, pub bluetooth: Vec4, pub mic: Vec4, pub name: Vec4, pub aula: Vec4 }

pub struct Atlas {
    pub pixels: Vec<u8>,
    /// Прямокутник клавіші: зсув і розмір у частках атласу.
    pub keys: HashMap<u8, Vec4>,
    pub frame: Vec4,
    pub decals: Decals,
}

/// frame — розмір верху рамки в мм; cut — отвори в тих самих координатах; slot — щілина смуги (x, z, довжина).
pub fn atlas(frame: Vec2, cut: &[Vec<Vec2>], slot: (f32, f32, f32)) -> Atlas {
    let (aw, ah) = (ATLAS.0 as f32, ATLAS.1 as f32);
    let place = |x: f32, y: f32, w: f32, h: f32| vec4(x / aw, y / ah, w / aw, h / ah);
    let mut g = G(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{aw}" height="{ah}" stroke-linejoin="round" stroke-linecap="round">"#));
    let (mut x, mut y, mut keys) = (0.0, 0.0, HashMap::new());
    for k in KEYS.iter() {
        let w = k.w * PX;
        if x + w > aw { x = 0.0; y += PX; }
        let _ = write!(g.0, r#"<svg x="{x}" y="{y}" width="{w}" height="{PX}" viewBox="0 0 {} 100" preserveAspectRatio="none">"#, k.w * 100.0);
        cap(&mut g, k);
        g.0 += "</svg>";
        keys.insert(k.id, place(x, y, w, PX));
        x += w;
    }
    y += PX + 16.0;
    let (fw, fh) = ((frame.x * 6.0).round(), (frame.y * 6.0).round());
    let _ = write!(g.0, r##"<svg x="0" y="{y}" width="{fw}" height="{fh}" viewBox="{} {} {} {}" preserveAspectRatio="none"><rect x="-500" y="-500" width="1000" height="1000" fill="#000"/><rect x="{}" y="{}" width="{}" height="{}" rx="9.35" fill="#fff"/>"##, -frame.x / 2.0, -frame.y / 2.0, frame.x, frame.y, -frame.x / 2.0 - 0.15, -frame.y / 2.0 - 0.15, frame.x + 0.3, frame.y + 0.3);
    for h in cut {
        let d = h.iter().enumerate().fold(String::new(), |mut s, (i, p)| { let _ = write!(s, "{}{:.3} {:.3}", if i == 0 { "M" } else { "L" }, p.x, p.y); s });
        g.path(&(d + "Z"), "#000", NONE, 0.0);
    }
    let _ = write!(g.0, r##"<rect x="{}" y="{}" width="3" height="{}" rx="1.5" fill="#000"/></svg>"##, slot.0 - 1.5, slot.1 - slot.2 / 2.0, slot.2);
    // Знак на спинці мишки.
    let lx = fw + 32.0;
    let _ = write!(g.0, r##"<svg x="{lx}" y="{y}" width="384" height="384" viewBox="0 0 256 256"><rect width="256" height="256" fill="#000"/><path d="M128 212 A84 84 0 0 1 128 44" fill="none" stroke="#fff" stroke-width="44" stroke-linecap="butt"/><path d="M128 106 H232 V204 H182 V152 H128Z" fill="#fff"/></svg>"##);
    // Знаки на кнопках навушників, напис на обідку й на приймачі: по 192 пікселі заввишки.
    let (mut at, mut line) = (lx + 384.0 + 32.0, y);
    let mut decal = |w: f32, art: &str| {
        // Не вміщається в рядок — переносимо, інакше край атласу обріже знак.
        if at + w * 1.92 > aw { (at, line) = (lx + 384.0 + 32.0, line + 192.0 + 32.0); }
        let _ = write!(g.0, r##"<svg x="{at}" y="{line}" width="{}" height="192" viewBox="0 0 {w} 100"><rect width="{w}" height="100" fill="#000"/><g fill="none" stroke="#fff" stroke-width="9">{art}</g></svg>"##, w * 1.92);
        at += w * 1.92 + 32.0;
        place(at - w * 1.92 - 32.0, line, w * 1.92, 192.0)
    };
    let word = |s: &str, x: f32| format!(r##"<text x="{x}" y="80" text-anchor="middle" font-family="Arial" font-weight="700" font-size="84" fill="#fff" stroke="none">{s}</text>"##);
    let decals = Decals {
        logo: place(lx, y, 384.0, 384.0),
        power: decal(100.0, r#"<path d="M50 14 V46 M31 25 A32 32 0 1 0 69 25"/>"#),
        bluetooth: decal(100.0, r#"<path d="M28 32 L70 68 L50 86 V14 L70 32 L28 68"/>"#),
        mic: decal(100.0, r#"<rect x="37" y="12" width="26" height="46" rx="13"/><path d="M22 44 Q22 72 50 72 Q78 72 78 44 M50 72 V90"/>"#),
        name: decal(320.0, &word("G325", 160.0)),
        aula: decal(320.0, r#"<path d="M20 82 L58 22 L84 82 M104 22 V68 Q104 80 116 80 H146 Q158 80 158 68 V22 M184 22 V80 H226 M232 82 L268 22 L298 82" stroke-width="13"/>"#),
    };
    g.0 += "</svg>";
    // Лише потрібний шрифт: перебір усіх системних коштує пам'яті й часу.
    let fonts = usvg::FontdbResolver::new(|| {
        let mut db = usvg::fontdb::Database::new();
        let _ = db.load_font_file("C:/Windows/Fonts/arialbd.ttf");
        db
    });
    let tree = usvg::Tree::from_str(&g.0, &usvg::Options::default(), &usvg::Resolvers { font: &fonts, ..Default::default() }).expect("малюнки ковпачків");
    let mut map = tiny_skia::Pixmap::new(ATLAS.0, ATLAS.1).unwrap();
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut map.as_mut());
    Atlas { pixels: map.take(), keys, frame: place(0.0, y, fw, fh), decals }
}
