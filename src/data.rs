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
pub const MOUSE_LOOKS: [(&str, &str, &str); 5] = [("black", "Чорна", "#17181a"), ("white", "Біла", "#e6e7ea"), ("blue", "Синя", "#2f62c9"), ("lilac", "Бузкова", "#c3b1e4"), ("mint", "М'ятна", "#a9dccb")];
/// Назва й кольори корпусу, тканини, акцентів.
pub const HEAD_LOOKS: [(&str, &str, [&str; 3]); 3] = [("black", "Чорні", ["#202125", "#2b2c31", "#6353d6"]), ("white", "Білі", ["#eceae7", "#aeadac", "#1fb596"]), ("lilac", "Бузкові", ["#b3b6e0", "#9a9dcc", "#f0764a"])];

/// Номери клавіш для кнопок «залити групу».
pub fn groups() -> [(&'static str, Vec<u8>); 7] {
    let by = |f: &dyn Fn(&Key) -> bool| KEYS.iter().filter(|k| f(k)).map(|k| k.id).collect::<Vec<_>>();
    [("Усі", by(&|_| true)), ("WASD", vec![14, 9, 15, 21]), ("Літери", by(&|k| (4..30).contains(&k.usage))), ("Цифри", by(&|k| (0x1e..0x28).contains(&k.usage))), ("F-ряд", by(&|k| k.row == 0)), ("Стрілки", vec![77, 82, 83, 89]), ("Модифікатори", vec![2, 3, 4, 5, 11, 17, 53, 59, 70, 79, 81])]
}

/// Те, що справжня F75 віддала з шару Fn до будь-яких змін.
const FACTORY_FN: [(u8, u32); 35] = [
    (0, 0x07000004), (1, 0x07000008), (2, 0x08020000), (4, 0x08000001), (7, 0x07000005), (8, 0x07000019), (11, 0x07000001), (12, 0x02000223), (13, 0x07000006), (14, 0x07000018), (18, 0x0200018a), (19, 0x07000007), (20, 0x0700001a),
    (24, 0x0004002b), (30, 0x00080008), (33, 0x0700000a), (34, 0x07000011), (36, 0x08030200), (42, 0x08030100), (44, 0x46), (48, 0x020000b6), (50, 0x47), (54, 0x020000cd), (56, 0x48), (60, 0x020000b5), (66, 0x020000e2), (72, 0x020000ea),
    (77, 0x08040200), (78, 0x020000e9), (80, 0x08000000), (82, 0x08030100), (83, 0x08030200), (85, 0x49), (88, 0x4a), (89, 0x08040100),
];
pub fn factory(layer: usize, id: u8) -> u32 {
    if layer == 1 { return FACTORY_FN.iter().find(|x| x.0 == id).map_or(0, |x| x.1); }
    if id == KNOB { 0x0700001d } else { KEYS.iter().find(|k| k.id == id).map_or(0, |k| k.usage) }
}

pub struct Effect { pub id: u8, pub name: &'static str, pub color: bool, pub speed: bool, pub tap: bool, pub reverse: bool }
const fn fx(id: u8, name: &'static str, color: bool, speed: bool, tap: bool, reverse: bool) -> Effect { Effect { id, name, color, speed, tap, reverse } }
const Y1: bool = true;
const N0: bool = false;
pub const EFFECTS: [Effect; 16] = [
    fx(1, "Постійне", Y1, N0, N0, N0), fx(2, "Дихання", Y1, Y1, N0, N0), fx(3, "Веселка", N0, Y1, N0, N0), fx(4, "Спалах", Y1, Y1, Y1, N0), fx(5, "Краплі", Y1, Y1, N0, N0), fx(7, "Брижі", Y1, Y1, Y1, N0),
    fx(8, "Зорі", Y1, Y1, N0, N0), fx(10, "Змійка", Y1, Y1, N0, N0), fx(11, "Неоновий потік", Y1, Y1, N0, Y1), fx(12, "Реакція", Y1, Y1, Y1, N0), fx(13, "Синусоїда", Y1, Y1, N0, N0), fx(15, "Вітряк", N0, Y1, N0, Y1),
    fx(16, "Водоспад", N0, Y1, N0, Y1), fx(17, "Розквіт", N0, Y1, N0, N0), fx(21, "Свої кольори", N0, N0, N0, N0), fx(0, "Вимкнено", N0, N0, N0, N0),
];
pub const STRIP_MODES: [&str; 5] = ["Вимкнено", "Хвиля", "Цикл", "Постійне", "Дихання"];

pub const MODS: [&str; 8] = ["Ctrl", "Shift", "Alt", "Win", "R Ctrl", "R Shift", "R Alt", "R Win"];
/// Усі звичайні клавіші, які можна призначити: код HID і назва.
pub static BASIC: LazyLock<Vec<(u8, String)>> = LazyLock::new(|| {
    let mut v: Vec<(u8, String)> = (0..26u8).map(|i| (4 + i, ((b'A' + i) as char).to_string())).collect();
    v.extend((0..10u8).map(|i| (0x1e + i, ((i + 1) % 10).to_string())));
    v.extend([(0x28, "Enter"), (0x29, "Esc"), (0x2a, "Backspace"), (0x2b, "Tab"), (0x2c, "Пробіл"), (0x2d, "-"), (0x2e, "="), (0x2f, "["), (0x30, "]"), (0x31, "\\"), (0x33, ";"), (0x34, "'"), (0x35, "`"), (0x36, ","), (0x37, "."), (0x38, "/"), (0x39, "Caps Lock")].map(|(u, n)| (u, n.to_string())));
    v.extend((0..12u8).map(|i| (0x3a + i, format!("F{}", i + 1))));
    v.extend([(0x46, "PrtSc"), (0x47, "Scroll Lock"), (0x48, "Pause"), (0x49, "Insert"), (0x4a, "Home"), (0x4b, "PgUp"), (0x4c, "Delete"), (0x4d, "End"), (0x4e, "PgDn"), (0x4f, "→"), (0x50, "←"), (0x51, "↓"), (0x52, "↑"), (0x65, "Menu")].map(|(u, n)| (u, n.to_string())));
    v.extend((0..12u8).map(|i| (0x68 + i, format!("F{}", i + 13))));
    v
});
pub fn usage_name(u: u8) -> String { if (0xe0..=0xe7).contains(&u) { MODS[u as usize - 0xe0].into() } else { BASIC.iter().find(|x| x.0 == u).map_or_else(|| format!("код {u}"), |x| x.1.clone()) } }
/// Клавіша F75 за кодом HID, який надсилає Windows.
pub fn key_by_usage(u: u8) -> Option<u8> {
    match u { 0xe0 => Some(5), 0xe1 => Some(4), 0xe2 => Some(17), 0xe3 => Some(11), 0xe4 => Some(59), 0xe5 => Some(70), _ => KEYS.iter().find(|k| k.usage == u as u32).map(|k| k.id) }
}

pub type Actions<T> = &'static [(&'static str, &'static [(T, &'static str)])];
pub const ACTIONS: Actions<u32> = &[
    ("Медіа", &[(0x020000cd, "Пауза / грати"), (0x020000b5, "Наступний трек"), (0x020000b6, "Попередній трек"), (0x020000b7, "Стоп"), (0x020000e2, "Без звуку"), (0x020000e9, "Гучніше"), (0x020000ea, "Тихіше")]),
    ("Програми", &[(0x02000192, "Калькулятор"), (0x02000194, "Провідник"), (0x02000223, "Браузер"), (0x0200018a, "Пошта"), (0x02000221, "Пошук"), (0x02000224, "Назад"), (0x02000225, "Вперед"), (0x02000227, "Оновити")]),
    ("Сполучення", &[(0x010006, "Копіювати"), (0x010019, "Вставити"), (0x01001b, "Вирізати"), (0x01001d, "Скасувати"), (0x010016, "Зберегти"), (0x04002b, "Alt+Tab"), (0x04003d, "Закрити вікно"), (0x080007, "Стільниця"), (0x08000f, "Заблокувати ПК"), (0x0a0016, "Знімок ділянки")]),
    ("Миша", &[(0x01010100, "Лівий клац"), (0x01020100, "Правий клац"), (0x01030100, "Середній клац"), (0x01050100, "Миша: назад"), (0x01040100, "Миша: вперед"), (0x01080000, "Коліщатко вгору"), (0x01090000, "Коліщатко вниз")]),
    ("Підсвітка", &[(0x08000000, "Інший ефект"), (0x08020000, "Інший колір"), (0x08030100, "Яскравіше"), (0x08030200, "Темніше"), (0x08040100, "Швидше"), (0x08040200, "Повільніше"), (0x08000001, "Смуга: режим")]),
    ("Клавіатура", &[(0x07000008, "2.4 ГГц"), (0x07000005, "Bluetooth 1"), (0x07000006, "Bluetooth 2"), (0x07000007, "Bluetooth 3"), (0x07000011, "Показати заряд"), (0x07000001, "Замок Win"), (0x07000018, "Режим Windows"), (0x0700001a, "Режим Mac"), (0x07000019, "Режим Android")]),
];
pub fn macro_code(i: usize, mode: u32) -> u32 { 3 << 24 | mode << 16 | 1 << 8 | i as u32 }
fn combo(mods: u32, keys: &[u8]) -> String { MODS.iter().enumerate().filter(|(i, _)| mods >> i & 1 == 1).map(|(_, m)| m.to_string()).chain(keys.iter().filter(|k| **k != 0).map(|k| usage_name(*k))).collect::<Vec<_>>().join("+") }
pub fn action_title(code: u32, macros: &[crate::keyboard::Macro]) -> String {
    match code { 0 => return "Нічого".into(), 0x0d000000 => return "Fn".into(), 0x07000004 => return "Скидання (тримати)".into(), 0x0700001d => return "Дія ручки".into(), 0x0700000a => return "Недокументована".into(), _ => {} }
    if let Some(x) = ACTIONS.iter().flat_map(|g| g.1).find(|x| x.0 == code) { return x.1.into(); }
    match code >> 24 { 0 => combo(code >> 16, &[code as u8, (code >> 8) as u8]), 3 => format!("Макрос: {}", macros.get((code & 255) as usize).map_or("?", |m| &m.name)), _ => format!("Інше {code:x}") }
}

/// Дія кнопки мишки, як її зберігає G305.
pub const MOUSE_BUTTONS: [&str; 6] = ["Ліва", "Права", "Коліщатко", "Бічна задня", "Бічна передня", "Кнопка DPI"];
pub const MOUSE_ACTIONS: Actions<[u8; 4]> = &[
    ("Кнопки", &[([0x80, 1, 0, 1], "Лівий клац"), ([0x80, 1, 0, 2], "Правий клац"), ([0x80, 1, 0, 4], "Середній клац"), ([0x80, 1, 0, 8], "Назад"), ([0x80, 1, 0, 0x10], "Вперед")]),
    ("DPI", &[([0x90, 5, 0, 0], "Наступний рівень"), ([0x90, 3, 0, 0], "Вище"), ([0x90, 4, 0, 0], "Нижче"), ([0x90, 6, 0, 0], "Стартовий"), ([0x90, 7, 0, 0], "Інший, поки тримаю")]),
    ("Медіа", &[([0x80, 3, 0, 0xcd], "Пауза / грати"), ([0x80, 3, 0, 0xb5], "Наступний трек"), ([0x80, 3, 0, 0xb6], "Попередній трек"), ([0x80, 3, 0, 0xe9], "Гучніше"), ([0x80, 3, 0, 0xea], "Тихіше"), ([0x80, 3, 0, 0xe2], "Без звуку")]),
    ("Сполучення", &[([0x80, 2, 1, 6], "Копіювати"), ([0x80, 2, 1, 0x19], "Вставити"), ([0x80, 2, 1, 0x1d], "Скасувати"), ([0x80, 2, 1, 0x1a], "Закрити вкладку"), ([0xff; 4], "Нічого")]),
];
pub fn mouse_title(a: [u8; 4]) -> String {
    if let Some(x) = MOUSE_ACTIONS.iter().flat_map(|g| g.1).find(|x| x.0 == a) { return x.1.into(); }
    if a[..2] == [0x80, 2] { combo(a[2] as u32, &[a[3]]) } else { format!("Інше {}", crate::mouse::hexed(&a)) }
}

pub const EQ_FREQ: [u16; 10] = [20, 50, 125, 250, 500, 1000, 2500, 5000, 10000, 20000];
/// Власні пресети цієї програми, не з G HUB.
pub const EQ_PRESETS: [(&str, [f32; 10]); 6] = [
    ("Рівний", [0.0; 10]), ("Глибокий бас", [4.0, 4.5, 3.0, 1.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0]), ("Кроки у грі", [-4.0, -3.0, -1.5, 0.0, 0.5, 1.5, 3.5, 4.0, 2.0, 0.0]),
    ("Голос", [-4.0, -2.0, 0.0, 1.0, 2.0, 3.0, 2.5, 1.0, 0.0, -1.0]), ("Музика", [2.0, 2.5, 1.0, 0.0, -0.5, 0.0, 1.0, 1.5, 2.0, 2.0]), ("Ніч", [-5.0, -4.0, -2.0, 0.0, 0.0, 0.0, -0.5, -1.5, -2.0, -3.0]),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles() {
        assert_eq!(action_title(0x010006, &[]), "Копіювати");
        assert_eq!(action_title(0x030004, &[]), "Ctrl+Shift+A");
        assert_eq!(action_title(0x0004002b, &[]), "Alt+Tab");
        assert_eq!(mouse_title([0x80, 2, 1, 4]), "Ctrl+A");
        assert_eq!(usage_name(0xe5), "R Shift");
    }
    #[test]
    fn every_key_is_known() { for k in KEYS.iter().filter(|k| k.usage < 0x100) { assert_eq!(key_by_usage(k.usage as u8), Some(k.id)); } assert_eq!(factory(0, 53), 0x0d000000); assert_eq!(factory(1, 56), 0x48); }
}
