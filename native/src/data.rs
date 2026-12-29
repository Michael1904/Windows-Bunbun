//! AULA F75: розташування клавіш. Номер клавіші = рядок + 6 × стовпець матриці, він же номер світлодіода.
use glam::Vec3;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone { Cream, Blue, Green, Art }

#[derive(Clone, Debug)]
pub struct Key {
    pub id: u8,
    pub legend: String,
    /// Заводське призначення.
    pub usage: u32,
    pub w: f32,
    pub tone: Tone,
    pub row: usize,
    pub x: f32,
    pub y: f32,
}

pub const KNOB: u8 = 84;
const Y: f32 = 1.33;
pub const W: f32 = 16.0;
pub const H: f32 = Y + 5.0;
/// Середина ручки й щілини світлової смуги, в кроках клавіш.
pub const KNOB_AT: (f32, f32) = (15.52, 0.46);
pub const SLOT: (f32, f32, f32) = (1.49, 0.49, 0.89);

pub static KEYS: LazyLock<Vec<Key>> = LazyLock::new(|| {
    use Tone::*;
    let mut out = Vec::new();
    let mut row = 0;
    let (mut x, mut y) = (0.0, 0.0);
    let mut put = |x: &mut f32, y: f32, row: usize, id: u8, legend: &str, usage: u32, w: f32, tone: Tone| {
        out.push(Key { id, legend: legend.into(), usage, w, tone, row, x: *x, y });
        *x += w;
    };
    put(&mut x, y, row, 0, "Esc", 0x29, 1.0, Art);
    x += 1.0;
    for i in 0..12u8 {
        if i > 0 && i % 4 == 0 { x += 0.31; }
        put(&mut x, y, row, 12 + i * 6, &format!("F{}", i + 1), 0x3a + i as u32, 1.0, if i / 4 == 1 { Blue } else { Cream });
    }
    (x, y, row) = (0.0, Y, 1);
    put(&mut x, y, row, 1, "~\n`", 0x35, 1.0, Cream);
    for (i, c) in "!@#$%^&*()".chars().enumerate() { put(&mut x, y, row, 7 + i as u8 * 6, &format!("{c}\n{}", (i + 1) % 10), 0x1e + i as u32, 1.0, Cream); }
    put(&mut x, y, row, 67, "—\n-", 0x2d, 1.0, Cream);
    put(&mut x, y, row, 73, "+\n=", 0x2e, 1.0, Cream);
    put(&mut x, y, row, 79, "Backspace", 0x2a, 2.0, Art);
    put(&mut x, y, row, 85, "Delete", 0x4c, 1.0, Blue);
    let letters = |x: &mut f32, y: f32, row: usize, s: &str, first: u8, art: &str, put: &mut dyn FnMut(&mut f32, f32, usize, u8, &str, u32, f32, Tone)| {
        for (i, c) in s.chars().enumerate() { put(x, y, row, first + i as u8 * 6, &c.to_string(), 4 + c as u32 - 65, 1.0, if art.contains(c) { Art } else { Cream }); }
    };
    (x, y, row) = (0.0, Y + 1.0, 2);
    put(&mut x, y, row, 2, "Tab", 0x2b, 1.5, Blue);
    letters(&mut x, y, row, "QWERTYUIOP", 8, "W", &mut put);
    put(&mut x, y, row, 68, "{\n[", 0x2f, 1.0, Cream);
    put(&mut x, y, row, 74, "}\n]", 0x30, 1.0, Cream);
    put(&mut x, y, row, 80, "|\n\\", 0x31, 1.5, Cream);
    put(&mut x, y, row, 86, "PgUp", 0x4b, 1.0, Blue);
    (x, y, row) = (0.0, Y + 2.0, 3);
    put(&mut x, y, row, 3, "Caps Lock", 0x39, 1.75, Blue);
    letters(&mut x, y, row, "ASDFGHJKL", 9, "ASD", &mut put);
    put(&mut x, y, row, 63, ":\n;", 0x33, 1.0, Cream);
    put(&mut x, y, row, 69, "\"\n'", 0x34, 1.0, Cream);
    put(&mut x, y, row, 81, "Enter", 0x28, 2.25, Green);
    put(&mut x, y, row, 87, "PgDn", 0x4e, 1.0, Blue);
    (x, y, row) = (0.0, Y + 3.0, 4);
    put(&mut x, y, row, 4, "Shift", 0x020000, 2.25, Art);
    letters(&mut x, y, row, "ZXCVBNM", 10, "", &mut put);
    put(&mut x, y, row, 52, "<\n,", 0x36, 1.0, Cream);
    put(&mut x, y, row, 58, ">\n.", 0x37, 1.0, Cream);
    put(&mut x, y, row, 64, "?\n/", 0x38, 1.0, Cream);
    put(&mut x, y, row, 70, "Shift", 0x200000, 1.75, Blue);
    put(&mut x, y, row, 82, "↑", 0x52, 1.0, Green);
    put(&mut x, y, row, 88, "End", 0x4d, 1.0, Blue);
    (x, y, row) = (0.0, Y + 4.0, 5);
    for (id, l, u, w, t) in [(5, "Ctrl", 0x010000, 1.25, Blue), (11, "Win", 0x080000, 1.25, Blue), (17, "Alt", 0x040000, 1.25, Blue), (35, "Пробіл", 0x2c, 6.25, Art), (53, "Fn", 0x0d000000, 1.25, Blue), (59, "Ctrl", 0x100000, 1.25, Blue)] {
        put(&mut x, y, row, id, l, u, w, t);
    }
    x += 0.5;
    for (id, l, u) in [(77, "←", 0x50), (83, "↓", 0x51), (89, "→", 0x4f)] { put(&mut x, y, row, id, l, u, 1.0, Green); }
    out
});

/// "#rrggbb" → 0…1 без зміни гами.
pub fn rgb(h: &str) -> Vec3 {
    let c = |i| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f32 / 255.0;
    Vec3::new(c(1), c(3), c(5))
}

pub const STRIP_COLORS: [&str; 7] = ["#ff0000", "#00ff00", "#0000ff", "#ffff00", "#ff00ff", "#00ffff", "#ffffff"];
pub const MOUSE_LOOKS: [(&str, &str, &str); 5] = [("black", "Чорна", "#1b1c1f"), ("white", "Біла", "#e6e7ea"), ("blue", "Синя", "#2f62c9"), ("lilac", "Бузкова", "#c3b1e4"), ("mint", "М'ятна", "#a9dccb")];
/// Назва й кольори корпусу, тканини, акцентів.
pub const HEAD_LOOKS: [(&str, &str, [&str; 3]); 3] = [("black", "Чорні", ["#202125", "#2b2c31", "#3a3c42"]), ("white", "Білі", ["#e4e2df", "#c4c0bb", "#22b8a6"]), ("lilac", "Бузкові", ["#c3b5e2", "#aa9bcd", "#7ad0e0"])];
