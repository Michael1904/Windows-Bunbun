//! Logitech G305, HID++ 2.0 через ресивер LIGHTSPEED (046d:c53f). Порт src/hidpp.rs з avana7399/periphctl: ті самі сектори, CRC і перечитування.
//! На Windows короткі (0x10) й довгі (0x11) звіти — окремі колекції, а мишка — пристрій №1 ресивера.
use crate::{hid::{self, Error, Port, Res, err}, store};
use serde::Serialize;
use std::{collections::HashMap, time::{Duration, Instant}};

const SW: u8 = 0x0a;
const DEVICE: u8 = 0x01;
const SECTOR: usize = 255;
const BUTTONS: usize = 6;
const MAX_LEVELS: usize = 5;
const BUTTONS_AT: usize = 32;
const USER: u16 = 0x0001;
const ROM: u16 = 0x0101;
const LEFT: [u8; 4] = [0x80, 1, 0, 1];
const DPI: (u16, &str) = (0x2201, "DPI");
const RATE: (u16, &str) = (0x8060, "частота");
const ONBOARD: (u16, &str) = (0x8100, "власна пам'ять");

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MouseState { pub dpi: u16, pub dpi_min: u16, pub dpi_max: u16, pub dpi_step: u16, pub rate: u16, pub rates: Vec<u16>, pub battery: Option<u8>, pub charging: bool, pub level: u8, pub onboard: bool }

/// Налаштування в пам'яті мишки: діють на будь-якому ПК.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MouseMemory { pub levels: Vec<u16>, pub default: usize, pub shift: usize, pub rate: u16, #[serde(serialize_with = "hex")] pub buttons: [[u8; 4]; BUTTONS], pub factory: bool }
fn hex<S: serde::Serializer>(b: &[[u8; 4]; BUTTONS], s: S) -> Result<S::Ok, S::Error> { s.collect_seq(b.iter().map(|x| hexed(x))) }
pub fn hexed(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }

pub struct Mouse { long: Port, short: Option<Port>, features: HashMap<u16, u8> }

impl Mouse {
    pub fn connect() -> Res<Self> {
        let all: Vec<_> = hid::list(&[0x046d]).into_iter().filter(|d| d.pid == 0xc53f && d.page == 0xff00).collect();
        let Some(l) = all.iter().find(|d| d.input == 20 && d.output == 20) else { return err("Ресивер G305 не підключено") };
        Ok(Self { long: Port::open(l)?, short: all.iter().find(|d| d.input == 7).map(Port::open).transpose()?, features: HashMap::new() })
    }

    fn request(&mut self, index: u8, func: u8, p: &[u8]) -> Res<[u8; 16]> {
        self.long.drain()?;
        if let Some(s) = &mut self.short { s.drain()?; }
        let f = func << 4 | SW;
        let mut msg = [0; 20];
        msg[..4].copy_from_slice(&[0x11, DEVICE, index, f]);
        msg[4..4 + p.len()].copy_from_slice(p);
        self.long.write(&msg)?;
        let asleep = || Err(Error::Asleep("Мишка спить або вимкнена. Поворуши нею.".into()));
        let until = Instant::now() + Duration::from_millis(1000);
        while Instant::now() < until {
            if let Some(r) = self.long.read(8)? && r.len() >= 20 && r[1] == DEVICE {
                if r[2] == 0xff && r[3] == index && r[4] == f { return err(format!("Мишка відхилила команду, код 0x{:02x}", r[5])); }
                if r[2] == index && r[3] == f { return Ok(r[4..20].try_into().unwrap()); }
            }
            if let Some(s) = &mut self.short && let Some(e) = s.read(0)? && e.len() >= 7 && e[1..5] == [DEVICE, 0x8f, index, f] { return asleep(); }
        }
        asleep()
    }
    fn feature(&mut self, id: u16) -> Res<u8> {
        if let Some(i) = self.features.get(&id) { return Ok(*i); }
        // Перший запит часто лише будить мишку.
        let r = match self.request(0, 0, &id.to_be_bytes()) { Err(Error::Asleep(_)) => self.request(0, 0, &id.to_be_bytes())?, r => r? };
        self.features.insert(id, r[0]);
        Ok(r[0])
    }
    fn ask(&mut self, (id, what): (u16, &str), func: u8, p: &[u8]) -> Res<[u8; 16]> {
        match self.feature(id)? { 0 => err(format!("Мишка не підтримує: {what}")), i => self.request(i, func, p) }
    }

    pub fn state(&mut self) -> Res<MouseState> {
        let now = self.ask(DPI, 2, &[0])?;
        let mut dpi = u16::from_be_bytes([now[1], now[2]]);
        if dpi == 0 { dpi = u16::from_be_bytes([now[3], now[4]]); }
        let (dpi_min, dpi_max, dpi_step) = self.range()?;
        let mask = self.ask(RATE, 0, &[])?[0];
        let ms = self.ask(RATE, 1, &[])?[0].max(1);
        let whole = |p: u8| Some(p).filter(|p| (1..=100).contains(p));
        let (battery, charging) = match (self.feature(0x1004)?, self.feature(0x1000)?, self.feature(0x1001)?) {
            (u @ 1.., _, _) => { let b = self.request(u, 1, &[])?; (whole(b[0]), (1..=3).contains(&b[2])) }
            (_, o @ 1.., _) => { let b = self.request(o, 0, &[])?; (whole(b[0]), (1..=4).contains(&b[2])) }
            // Приблизна крива однієї лужної AA під навантаженням.
            (_, _, v @ 1..) => { let b = self.request(v, 0, &[])?; let mv = u16::from_be_bytes([b[0], b[1]]) as i32; (Some(((mv - 1000) * 100 / 550).clamp(1, 100) as u8), b[2] & 0x80 != 0) }
            _ => (None, false),
        };
        let onboard = self.ask(ONBOARD, 2, &[])?[0] == 1;
        let level = self.ask(ONBOARD, 11, &[])?[0];
        Ok(MouseState { dpi, dpi_min, dpi_max, dpi_step, rate: 1000 / ms as u16, rates: (0..8).filter(|b| mask >> b & 1 == 1).map(|b| 1000 / (b + 1)).collect(), battery, charging, level, onboard })
    }
    fn range(&mut self) -> Res<(u16, u16, u16)> {
        let r = self.ask(DPI, 1, &[0])?;
        let (mut list, mut step) = (vec![], 0);
        for w in r[1..15].chunks_exact(2).map(|w| u16::from_be_bytes([w[0], w[1]])) {
            if w == 0 { break; }
            if w & 0xe000 == 0xe000 { step = w & 0x1fff; } else { list.push(w); }
        }
        Ok(match (list.iter().min(), list.iter().max()) { (Some(a), Some(b)) => (*a, *b, step.max(1)), _ => (200, 12000, 50) })
    }

    /// Режим «керує ПК» вимикає кнопку DPI, тому повертаємо мишку до власної пам'яті.
    fn use_onboard(&mut self) -> Res<()> { if self.ask(ONBOARD, 2, &[])?[0] != 1 { self.ask(ONBOARD, 1, &[1])?; } Ok(()) }
    pub fn set_dpi(&mut self, dpi: u16) -> Res<()> {
        let (min, max, step) = self.range()?;
        let d = (((dpi as f64 - min as f64) / step as f64).round() * step as f64 + min as f64).clamp(min as f64, max as f64) as u16;
        self.ask(DPI, 3, &[0, (d >> 8) as u8, d as u8]).map(drop)
    }

    fn read_sector(&mut self, s: u16) -> Res<Vec<u8>> {
        let (mut o, [hi, lo]) = (vec![0; SECTOR], s.to_be_bytes());
        for i in (0..SECTOR).step_by(16) {
            // Далі за кінець сектора мишка читати відмовляється.
            let at = i.min(SECTOR - 16);
            o[at..at + 16].copy_from_slice(&self.ask(ONBOARD, 5, &[hi, lo, 0, at as u8])?);
        }
        Ok(o)
    }
    fn write_once(&mut self, s: u16, data: &[u8]) -> Res<()> {
        let [hi, lo] = s.to_be_bytes();
        self.ask(ONBOARD, 6, &[hi, lo, 0, 0, 0, SECTOR as u8])?;
        for part in data.chunks(16) {
            let mut p = [0xff; 16];
            p[..part.len()].copy_from_slice(part);
            self.ask(ONBOARD, 7, &p)?;
        }
        self.ask(ONBOARD, 8, &[])?;
        if self.read_sector(s)? == data { Ok(()) } else { err("записане не збіглося з прочитаним") }
    }
    /// Збій посеред запису зсуває решту сектора, тож повторюємо лише від початку.
    fn write_sector(&mut self, s: u16, data: &[u8]) -> Res<()> {
        assert_eq!(data.len(), SECTOR);
        let mut last = self.write_once(s, data);
        for _ in 0..2 { if last.is_err() { last = self.write_once(s, data); } }
        last.or_else(|e| err(format!("Пам'ять мишки не записалася: {e}")))
    }
    fn select(&mut self, s: u16) -> Res<()> { self.ask(ONBOARD, 3, &s.to_be_bytes()).map(drop) }

    /// Сектор, за яким мишка працює зараз, і чи він заводський.
    pub fn read_raw(&mut self) -> Res<(Vec<u8>, bool)> {
        let now = self.ask(ONBOARD, 4, &[])?;
        if now[..2] == USER.to_be_bytes() { let r = self.read_sector(USER)?; if sealed(&r) { return Ok((r, false)); } }
        Ok((self.read_sector(ROM)?, true))
    }
    pub fn memory(&mut self) -> Res<MouseMemory> { let (raw, factory) = self.read_raw()?; parse(&raw, factory) }

    pub fn set_memory(&mut self, m: &MouseMemory) -> Res<MouseMemory> {
        let raw = encode(m, &self.read_raw()?.0)?;
        let mut dir = vec![0xff; SECTOR];
        dir[..8].copy_from_slice(&[0, 1, 1, 0, 0xff, 0xff, 0, 0]);
        seal(&mut dir);
        self.use_onboard()?;
        let level = self.ask(ONBOARD, 11, &[])?[0];
        let r = (|| {
            self.backup()?;
            self.write_sector(USER, &raw)?;
            if self.read_sector(0)? != dir { self.write_sector(0, &dir)?; }
            self.select(USER)
        })();
        if let Err(e) = r {
            // Заводський профіль у ROM стерти неможливо: з ним мишка працює завжди.
            let _ = self.select(ROM);
            return Err(e);
        }
        self.ask(ONBOARD, 12, &[level.min(m.levels.len() as u8 - 1)])?;
        self.memory()
    }

    /// Копія того, що було в мишці до першого запису.
    fn backup(&mut self) -> Res<()> { store::backup_once(store::MOUSE_BACKUP, || Ok([self.read_sector(0)?, self.read_sector(USER)?].concat())) }

    /// Повертає сектори, збережені до першого запису.
    pub fn restore(&mut self) -> Res<MouseMemory> {
        let Some(b) = store::read_backup(store::MOUSE_BACKUP) else { return err("Копії ще немає: програма пам'яті мишки не змінювала") };
        if b.len() != SECTOR * 2 { return err("Резервна копія пошкоджена"); }
        let (dir, profile) = b.split_at(SECTOR);
        // Без цілого профілю в копії мишка працювала за заводським.
        if !sealed(profile) { return self.factory(); }
        self.use_onboard()?;
        self.write_sector(USER, profile)?;
        if sealed(dir) && self.read_sector(0)? != dir { self.write_sector(0, dir)?; }
        self.select(USER)?;
        self.memory()
    }
    pub fn factory(&mut self) -> Res<MouseMemory> { self.use_onboard()?; self.select(ROM)?; self.memory() }
    pub fn dump(&mut self) -> Res<String> { Ok(format!("dir {}\nuser {}\nprofile {}", hexed(&self.read_sector(0)?), hexed(&self.read_sector(USER)?), hexed(&self.ask(ONBOARD, 4, &[])?))) }
}

fn crc(data: &[u8]) -> u16 { data.iter().fold(0xffff, |c, b| (0..8).fold(c ^ (*b as u16) << 8, |c, _| if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 })) }
fn seal(d: &mut [u8]) { let n = d.len() - 2; let c = crc(&d[..n]); d[n..].copy_from_slice(&c.to_be_bytes()); }
fn sealed(d: &[u8]) -> bool { let n = d.len() - 2; crc(&d[..n]).to_be_bytes() == d[n..] }

fn parse(raw: &[u8], factory: bool) -> Res<MouseMemory> {
    let levels: Vec<u16> = (0..MAX_LEVELS).map(|i| u16::from_le_bytes([raw[3 + i * 2], raw[4 + i * 2]])).take_while(|d| *d != 0 && *d != 0xffff).collect();
    if levels.is_empty() || !(1..=8).contains(&raw[0]) { return err("Пам'ять мишки має незнайомий вигляд"); }
    let last = levels.len() - 1;
    Ok(MouseMemory { default: (raw[1] as usize).min(last), shift: (raw[2] as usize).min(last), rate: 1000 / raw[0] as u16, buttons: std::array::from_fn(|i| raw[BUTTONS_AT + i * 4..][..4].try_into().unwrap()), levels, factory })
}
fn encode(m: &MouseMemory, old: &[u8]) -> Res<Vec<u8>> {
    let n = m.levels.len();
    if !(1..=MAX_LEVELS).contains(&n) || m.default >= n || m.shift >= n || m.levels.iter().any(|d| !(200..=12000).contains(d)) { return err("Рівнів DPI має бути від 1 до 5, від 200 до 12000"); }
    if !m.buttons.contains(&LEFT) { return err("Жодна кнопка не є лівою: мишкою не можна було б клацати"); }
    if ![125, 250, 500, 1000].contains(&m.rate) { return err(format!("Частоти {} Гц немає", m.rate)); }
    let mut raw = old.to_vec();
    raw[..3].copy_from_slice(&[(1000 / m.rate) as u8, m.default as u8, m.shift as u8]);
    for i in 0..MAX_LEVELS { raw[3 + i * 2..][..2].copy_from_slice(&m.levels.get(i).copied().unwrap_or(0).to_le_bytes()); }
    for (i, b) in m.buttons.iter().enumerate() { raw[BUTTONS_AT + i * 4..][..4].copy_from_slice(b); }
    seal(&mut raw);
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Vec<u8> {
        let mut r = vec![0xff; SECTOR];
        r[..13].copy_from_slice(&[1, 1, 0, 0x90, 1, 0x20, 3, 0x40, 6, 0x80, 0x0c, 0, 0]);
        r[32..56].copy_from_slice(&[0x80, 1, 0, 1, 0x80, 1, 0, 2, 0x80, 1, 0, 4, 0x80, 1, 0, 8, 0x80, 1, 0, 16, 0x90, 5, 0, 0]);
        seal(&mut r);
        r
    }
    #[test]
    fn crc_is_ccitt_false() { assert_eq!(crc(b"123456789"), 0x29b1); }
    #[test]
    fn profile_round_trip() {
        let raw = sample();
        let p = parse(&raw, false).unwrap();
        assert_eq!((p.levels.as_slice(), p.default, p.shift, p.rate), ([400, 800, 1600, 3200].as_slice(), 1, 0, 1000));
        assert_eq!(encode(&p, &raw).unwrap(), raw);
        let q = MouseMemory { levels: vec![600, 1200], default: 1, shift: 0, rate: 500, ..p.clone() };
        assert_eq!(parse(&encode(&q, &raw).unwrap(), false).unwrap(), q);
        assert!(encode(&MouseMemory { buttons: [[0xff; 4]; 6], ..p.clone() }, &raw).is_err());
        assert!(encode(&MouseMemory { default: 4, ..p }, &raw).is_err());
    }
}
