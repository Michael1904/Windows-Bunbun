//! AULA F75: кабель 258a:010c (feature-звіти 0x06 по 520 байтів), приймач 2.4 ГГц 3554:fa09 і Bluetooth 3554:fa07 (звіти 0x13 по 20).
//! Протокол: marcoslor/Aula-F87-Controller, docs/PROTOCOL.md (MIT). Блоки читаються назад, тож кожен запис перевіряємо.
//! Перепрошивки тут навмисно немає; команд поза цією таблицею не надсилаємо.
use crate::{hid::{self, Error, Info, Port, Res, err, sleep}, mouse::hexed, store};
use serde::Serialize;
use std::{collections::BTreeMap, time::{Duration, Instant}};

pub const SLOTS: usize = 126;
pub const PER_KEY: u8 = 0x15;
pub const RAINBOW: u8 = 7;
const MAX_BRIGHTNESS: u8 = 9;
const CONFIG: usize = 128;
const COLORS: usize = 384;
const BLOCK: usize = 512;
const MACRO_MAX: usize = 4096;

pub type Rgb = [u8; 3];
fn as_hex<S: serde::Serializer>(c: &Rgb, s: S) -> Result<S::Ok, S::Error> { s.collect_str(&format_args!("#{}", hexed(c))) }

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct EffectParams { pub brightness: u8, pub speed: u8, pub slot: u8, pub reverse: bool }
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Strip { pub mode: u8, pub color: u8, pub brightness: u8, pub speed: u8 }
/// Підсвітка й поведінка. color — колір поточного слота; slot 7 — різнобарвний.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KeyboardLight { pub effect: u8, pub brightness: u8, pub speed: u8, pub slot: u8, pub reverse: bool, #[serde(serialize_with = "as_hex")] pub color: Rgb, pub strip: Strip, pub sleep: u16, pub debounce: u8 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Link { Usb, Radio, Bt }
impl Link { pub fn name(self) -> &'static str { match self { Link::Usb => "usb", Link::Radio => "2.4", Link::Bt => "bt" } } }
#[derive(Clone, Copy, Debug)]
pub struct Charge { pub link: Link, pub battery: Option<u8>, pub charging: bool }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step { pub key: u8, pub down: bool, pub delay: u32 }
#[derive(Clone, Debug, PartialEq)]
pub struct Macro { pub name: String, pub steps: Vec<Step> }

#[derive(Clone, Debug)]
pub struct KeyboardState {
    pub light: KeyboardLight, pub charge: Charge, pub effects: [EffectParams; 21], pub palette: [[Rgb; 7]; 21],
    pub colors: BTreeMap<u8, Rgb>, pub layers: [Vec<u32>; 2],
    /// None — макроси в незнайомому вигляді, їх не чіпаємо.
    pub macros: Option<Vec<Macro>>,
}

/// Команда по кабелю й по радіо; читання — той самий номер із бітом 7 або 6.
#[derive(Clone, Copy, PartialEq)]
enum Block { Matrix, Colors, Macros, Config, Palette }
impl Block {
    fn wired(self) -> u8 { match self { Block::Matrix => 3, Block::Config => 4, Block::Macros => 5, Block::Colors => 6, Block::Palette => 0x0a } }
    fn radio(self) -> u8 { match self { Block::Matrix => 1, Block::Colors => 2, Block::Macros => 3, Block::Config => 4, Block::Palette => 9 } }
    fn size(self) -> usize { match self { Block::Config => CONFIG, Block::Colors => COLORS, _ => BLOCK } }
}

pub struct Keyboard { port: Port, link: Link, /** Скільки чекати на сонну клавіатуру; нуль — здаватися одразу. Зміни чекають, фонове читання ні. */ patience: Duration }

fn asleep<T>() -> Res<T> { Err(Error::Asleep("Клавіатура спить. Натисни на ній будь-яку клавішу.".into())) }
fn wired_packet(cmd: u8, arg: u8, len: usize, data: &[u8]) -> Vec<u8> {
    let mut p = vec![0; 520];
    p[..8].copy_from_slice(&[0x06, cmd, arg, 0, 1, 0, len as u8, (len >> 8) as u8]);
    p[8..8 + data.len()].copy_from_slice(data);
    p
}
fn sum(f: &[u8]) -> u8 { f[..19].iter().fold(0, |a, b| a.wrapping_add(*b)) }
fn frame(cmd: u8, count: usize, index: usize, arg: u8, data: &[u8]) -> [u8; 20] {
    let mut f = [0; 20];
    f[..5].copy_from_slice(&[0x13, cmd, count as u8, index as u8, arg << 4 | data.len() as u8]);
    f[5..5 + data.len()].copy_from_slice(data);
    f[19] = sum(&f);
    f
}
fn retry<T>(mut f: impl FnMut() -> Res<T>) -> Res<T> {
    for _ in 0..2 { if let Ok(v) = f() { return Ok(v); } sleep(70); }
    f()
}

impl Keyboard {
    fn find() -> Option<(Info, Link)> {
        let all = hid::list(&[0x258a, 0x3554]);
        let get = |f: &dyn Fn(&&Info) -> bool, l| all.iter().find(f).map(|i| (i.clone(), l));
        get(&|d| (d.vid, d.pid, d.page, d.usage) == (0x258a, 0x010c, 0xff00, 1) && d.feature >= 520, Link::Usb)
            .or_else(|| get(&|d| (d.vid, d.pid, d.page) == (0x3554, 0xfa09, 0xff02), Link::Radio))
            .or_else(|| get(&|d| (d.vid, d.pid, d.page) == (0x3554, 0xfa07, 0xff02), Link::Bt))
    }
    pub fn connect(patience: u64) -> Res<Self> {
        let Some((i, link)) = Self::find() else { return err("Клавіатуру AULA F75 не знайдено") };
        let mut k = Self { port: Port::open(&i)?, link, patience: Duration::from_millis(patience) };
        // Інші клавіатури мають ті самі USB-номери, але інші таблиці: у них нічого не пишемо.
        let m = k.model()?;
        if m.len() < 6 || m[0] != 3 || m[4] != 0 || ![0xcd, 0xe1].contains(&m[5]) { return err(format!("Це не AULA F75 (модель {}), нічого не змінюю", hexed(&m))); }
        Ok(k)
    }
    pub fn model(&mut self) -> Res<Vec<u8>> { if self.link == Link::Usb { self.wired_read(0x82, 1, 6) } else { self.awake(|k| k.radio_read(0x05, 0, 6)) } }
    pub fn link(&self) -> Link { self.link }

    // ── Обмін ──

    fn wired_read(&mut self, cmd: u8, arg: u8, size: usize) -> Res<Vec<u8>> {
        retry(|| {
            sleep(20);
            self.port.set_feature(&wired_packet(cmd, arg, size, &[]))?;
            sleep(20);
            let r = self.port.get_feature(0x06, 520)?;
            // Інша команда у відповіді означає, що між нами втрутилася інша програма.
            if r[1] != cmd { return err("Клавіатура відповіла на чужий запит. Закрий програму AULA й спробуй ще раз."); }
            Ok(r[8..8 + size].to_vec())
        })
    }
    fn radio_receive(&mut self, cmd: u8, timeout: u64) -> Res<Option<Vec<u8>>> {
        let until = Instant::now() + Duration::from_millis(timeout);
        loop {
            let left = until.saturating_duration_since(Instant::now()).as_millis() as u32;
            if left == 0 { return Ok(None); }
            if let Some(f) = self.port.read(left)? && f.len() >= 20 && f[0] == 0x13 && f[1] == cmd && sum(&f) == f[19] { return Ok(Some(f)); }
        }
    }
    fn radio_read(&mut self, cmd: u8, arg: u8, size: usize) -> Res<Vec<u8>> {
        // Пакети складаємо за номером: приймач часом повторює їх, а Bluetooth губить.
        let bt = self.link == Link::Bt;
        let mut parts: Vec<Option<Vec<u8>>> = vec![];
        let whole = |p: &[Option<Vec<u8>>]| !p.is_empty() && p.iter().all(|x| x.is_some());
        let mut silent = 0;
        for _ in 0..if bt { 40 } else { 25 } {
            if whole(&parts) { break; }
            let mut heard = false;
            sleep(15);
            self.port.drain()?;
            for _ in 0..if bt { 10 } else { 1 } { self.port.write(&frame(cmd, 1, 0, arg, &[]))?; }
            while let Some(f) = self.radio_receive(cmd, 300)? {
                heard = true;
                let (n, i) = ((f[2] & 0x7f) as usize, f[3] as usize);
                if parts.is_empty() { parts = vec![None; n]; }
                if i < parts.len() && n == parts.len() && f[4] >> 4 == arg { parts[i] = Some(f[5..5 + (f[4] & 15).min(14) as usize].to_vec()); }
                if !bt && whole(&parts) { break; }
            }
            // Без натискань клавіатура дрімає й відповідає через раз; довга тиша — уже сон.
            silent = if heard { 0 } else { silent + 1 };
            if silent >= 12 { return asleep(); }
        }
        if parts.is_empty() { return asleep(); }
        if !whole(&parts) { return err("Частина відповіді клавіатури загубилася, спробуй ближче до приймача"); }
        let mut all: Vec<u8> = parts.into_iter().flatten().flatten().collect();
        all.truncate(size);
        Ok(all)
    }
    fn radio_write(&mut self, cmd: u8, arg: u8, data: &[u8]) -> Res<()> {
        let n = data.len().div_ceil(14);
        for (i, c) in data.chunks(14).enumerate() {
            let f = frame(cmd, n, i, arg, c);
            let mut ok = false;
            for _ in 0..14 {
                sleep(15);
                self.port.drain()?;
                self.port.write(&f)?;
                ok = self.radio_receive(cmd, 250)?.is_some_and(|e| e[3] as usize == i && e[2] & 0x80 == 0);
                if ok { break; }
            }
            if !ok { return asleep(); }
        }
        Ok(())
    }
    /// Сонна клавіатура мовчить і губить розпочатий блок, тож чекаємо її й починаємо блок спочатку.
    fn awake<T>(&mut self, mut f: impl FnMut(&mut Self) -> Res<T>) -> Res<T> {
        let until = Instant::now() + self.patience;
        loop {
            match f(self) {
                Err(Error::Asleep(_)) if Instant::now() < until => {
                    while Instant::now() < until {
                        self.port.drain()?;
                        match self.port.write(&frame(0x05, 1, 0, 0, &[])) { Ok(()) => {} Err(Error::Asleep(_)) => continue, Err(e) => return Err(e) }
                        if self.radio_receive(0x05, 400)?.is_some() { break; }
                    }
                    sleep(150);
                }
                r => return r,
            }
        }
    }

    fn read(&mut self, b: Block, arg: u8) -> Res<Vec<u8>> {
        let mut got = if self.link == Link::Usb { self.wired_read(b.wired() | 0x80, arg, b.size())? } else { self.awake(|k| k.radio_read(b.radio() | 0x40, arg, b.size()))? };
        // По радіо невикористаного кінця блоку клавіатура не надсилає.
        got.resize(b.size(), 0);
        Ok(got)
    }
    fn write(&mut self, b: Block, arg: u8, data: &[u8]) -> Res<()> {
        if self.link != Link::Usb { return self.awake(|k| k.radio_write(b.radio(), arg, data)); }
        retry(|| { sleep(20); self.port.set_feature(&wired_packet(b.wired(), arg, data.len(), data)) })?;
        sleep(if b == Block::Macros { 120 } else { 60 });
        Ok(())
    }
    /// Записати й переконатися, що перші used байтів справді там.
    fn write_checked(&mut self, b: Block, arg: u8, data: &[u8], used: usize) -> Res<()> {
        for _ in 0..3 { self.write(b, arg, data)?; if self.read(b, arg)?[..used] == data[..used] { return Ok(()); } }
        err("Клавіатура не зберегла зміни, спробуй ще раз")
    }
    /// Перевіряємо лише змінені байти: решту клавіатура може міняти сама.
    fn write_config(&mut self, old: &[u8], want: &[u8]) -> Res<()> {
        if old == want { return Ok(()); }
        for _ in 0..3 { self.write(Block::Config, 0, want)?; let now = self.read_config()?; if (0..CONFIG).all(|i| want[i] == old[i] || now[i] == want[i]) { return Ok(()); } }
        err("Клавіатура не зберегла налаштування, спробуй ще раз")
    }

    // ── Налаштування ──

    fn read_config(&mut self) -> Res<Vec<u8>> {
        for _ in 0..3 { let c = self.read(Block::Config, 0)?; if valid(&c) { return Ok(c); } }
        err("Налаштування клавіатури мають незнайомий вигляд, нічого не записую")
    }
    /// Заряд є лише по радіо: на запит кабелем клавіатура його не каже.
    pub fn charge(&mut self) -> Charge {
        let none = Charge { link: self.link, battery: None, charging: false };
        if self.link == Link::Usb { return none; }
        match self.radio_read(0x4a, 0, 14) { Ok(b) if b.len() > 1 && b[0] <= 100 => Charge { battery: Some(b[0]), charging: b[1] & 0x11 != 0, ..none }, _ => none }
    }
    pub fn state(&mut self) -> Res<KeyboardState> {
        let c = self.read_config()?;
        let pal = self.read(Block::Palette, 0)?;
        let col = self.read(Block::Colors, c[0x0b] & 7)?;
        let charge = self.charge();
        let macros = self.read_macro_bytes().and_then(|b| decode_macros(&b)).ok();
        Ok(KeyboardState {
            light: light_of(&c, &pal), charge, macros, effects: std::array::from_fn(|e| params_of(&c, e as u8)), palette: std::array::from_fn(|e| std::array::from_fn(|s| rgb_at(&pal, e * 21 + s * 3))),
            colors: (0..SLOTS).map(|i| (i as u8, [col[i], col[SLOTS + i], col[SLOTS * 2 + i]])).filter(|(_, c)| *c != [0; 3]).collect(),
            layers: [codes(&self.read(Block::Matrix, 0)?), codes(&self.read(Block::Matrix, 1)?)],
        })
    }
    /// Лише підсвітка: швидко.
    pub fn light(&mut self) -> Res<KeyboardLight> { let c = self.read_config()?; Ok(light_of(&c, &self.read(Block::Palette, 0)?)) }

    pub fn set_light(&mut self, l: &KeyboardLight) -> Res<()> {
        self.backup()?;
        if l.effect > 20 && l.effect != PER_KEY { return err("Такого ефекту немає"); }
        let old = self.read_config()?;
        let c = light_config(&old, l);
        self.write_config(&old, &c)?;
        if (1..=20).contains(&l.effect) && l.slot < RAINBOW {
            let mut pal = self.read(Block::Palette, 0)?;
            let at = l.effect as usize * 21 + l.slot as usize * 3;
            if pal[at..at + 3] == l.color { return Ok(()); }
            pal[at..at + 3].copy_from_slice(&l.color);
            stamp(&mut pal, PALETTE_MARK);
            self.write_checked(Block::Palette, 0, &pal, 441)?;
        }
        Ok(())
    }
    pub fn set_colors(&mut self, colors: &BTreeMap<u8, Rgb>) -> Res<()> {
        self.backup()?;
        let mut b = vec![0; COLORS];
        for (i, c) in colors.iter().filter(|(i, _)| (**i as usize) < SLOTS) { for k in 0..3 { b[SLOTS * k + *i as usize] = c[k]; } }
        let slot = self.read_config()?[0x0b] & 7;
        self.write_checked(Block::Colors, slot, &b, SLOTS * 3)?;
        let old = self.read_config()?;
        if effect_of(&old) == PER_KEY { return Ok(()); }
        let mut c = old.clone();
        (c[9], c[0x0a]) = (1, PER_KEY);
        self.write_config(&old, &c)
    }
    /// Призначення: лише перелічені клавіші, решта лишається, як прочитано.
    pub fn set_keys(&mut self, layer: usize, list: &BTreeMap<u8, u32>) -> Res<()> {
        if layer > 1 { return err("Такого шару немає"); }
        self.backup()?;
        let mut m = self.read(Block::Matrix, layer as u8)?;
        if layer == 0 && codes(&m).iter().all(|c| *c == 0) { return err("Таблиця клавіш прочиталася порожньою, нічого не записую"); }
        for (i, code) in list.iter().filter(|(i, _)| (**i as usize) < SLOTS) { m[*i as usize * 4..][..4].copy_from_slice(&code.to_be_bytes()); }
        if layer == 0 && !codes(&m).contains(&0x0d000000) { return err("Хоч одна клавіша має лишитися Fn, інакше втратиш другий шар"); }
        stamp(&mut m, MATRIX_MARK);
        self.write_checked(Block::Matrix, layer as u8, &m, SLOTS * 4)
    }

    // ── Макроси ──

    fn read_macro_bytes(&mut self) -> Res<Vec<u8>> {
        let mut all = self.read(Block::Macros, 0)?;
        let dir = le(&all, 0);
        if dir == 0 { return Ok(vec![]); }
        if dir % 4 != 0 || dir > BLOCK { return err(STRANGE); }
        let end = (0..dir).step_by(4).map(|i| le(&all, i) + le(&all, i + 2)).max().unwrap_or(0);
        if end > MACRO_MAX { return err(STRANGE); }
        let mut b = 1;
        while all.len() < end { all.extend(self.read(Block::Macros, b)?); b += 1; }
        all.truncate(end);
        Ok(all)
    }
    fn write_macro_bytes(&mut self, data: &[u8]) -> Res<()> {
        for (i, p) in data.chunks(BLOCK).enumerate() { self.write_checked(Block::Macros, i as u8, p, p.len())?; }
        Ok(())
    }
    pub fn set_macros(&mut self, macros: &[Macro]) -> Res<()> {
        self.backup()?;
        // Чужий формат зупиняє нас ще до запису.
        decode_macros(&self.read_macro_bytes()?)?;
        let data = if macros.is_empty() { vec![0; BLOCK] } else { encode_macros(macros)? };
        self.write_macro_bytes(&data)
    }

    // ── Копія й відновлення ──

    /// До першої зміни зберігає все, що є в клавіатурі.
    fn backup(&mut self) -> Res<()> {
        store::backup_once(store::KB_BACKUP, || Ok([self.read_config()?, self.read(Block::Palette, 0)?, self.read(Block::Colors, 0)?, self.read(Block::Matrix, 0)?, self.read(Block::Matrix, 1)?, self.read_macro_bytes()?].concat()))
    }
    pub fn restore(&mut self) -> Res<()> {
        let Some(b) = store::read_backup(store::KB_BACKUP) else { return err("Копії ще немає: програма нічого не змінювала") };
        if b.len() < CONFIG + COLORS + BLOCK * 3 || !valid(&b[..CONFIG]) { return err("Резервна копія пошкоджена"); }
        let mut rest = &b[CONFIG..];
        let mut take = |n: usize| { let (a, z) = rest.split_at(n); rest = z; a.to_vec() };
        let (mut pal, col, m0, m1) = (take(BLOCK), take(COLORS), take(BLOCK), take(BLOCK));
        for (i, mut m) in [m0, m1].into_iter().enumerate() { stamp(&mut m, MATRIX_MARK); self.write_checked(Block::Matrix, i as u8, &m, SLOTS * 4)?; }
        let empty = vec![0; BLOCK];
        self.write_macro_bytes(if rest.is_empty() { &empty } else { rest })?;
        // Байт з'єднання лишаємо поточним.
        let mut c = b[..CONFIG].to_vec();
        let now = self.read_config()?;
        (c[0x0c], c[0x0e]) = (now[0x0c], now[0x0e]);
        self.write_config(&now, &c)?;
        stamp(&mut pal, PALETTE_MARK);
        self.write_checked(Block::Palette, 0, &pal, 441)?;
        self.write_checked(Block::Colors, c[0x0b] & 7, &col, SLOTS * 3)
    }
    pub fn dump(&mut self) -> Res<String> {
        let mut o = vec![];
        for (n, b, a) in [("config", Block::Config, 0), ("palette", Block::Palette, 0), ("colors", Block::Colors, 0), ("base", Block::Matrix, 0), ("fn", Block::Matrix, 1), ("macros", Block::Macros, 0)] {
            o.push(format!("{n}:"));
            let d = if b == Block::Config { self.read_config()? } else { self.read(b, a)? };
            o.extend(d.chunks(32).enumerate().filter(|(_, r)| r.iter().any(|x| *x != 0)).map(|(i, r)| format!("  {:03x} {}", i * 32, hexed(r))));
        }
        Ok(o.join("\n"))
    }
}

const STRANGE: &str = "Макроси мають незнайомий вигляд";
fn le(b: &[u8], i: usize) -> usize { b[i] as usize | (b[i + 1] as usize) << 8 }
/// Мітка цілого блоку. У палітри вона стоїть на чотири байти раніше, ніж у таблиць клавіш.
const PALETTE_MARK: usize = 0x1fa;
const MATRIX_MARK: usize = 0x1fe;
fn stamp(b: &mut [u8], at: usize) { b[at..at + 2].copy_from_slice(&[0x5a, 0xa5]); }
fn valid(c: &[u8]) -> bool { c.len() == CONFIG && c[0x7e] == 0x5a && c[0x7f] == 0xa5 && c[3] < 5 && c[0x0a] <= PER_KEY }
fn effect_of(c: &[u8]) -> u8 { if c[9] != 0 { PER_KEY } else { c[0x0a] } }
fn rgb_at(b: &[u8], at: usize) -> Rgb { [b[at], b[at + 1], b[at + 2]] }
fn codes(m: &[u8]) -> Vec<u32> { m[..SLOTS * 4].chunks_exact(4).map(|c| u32::from_be_bytes(c.try_into().unwrap())).collect() }
fn params_of(c: &[u8], e: u8) -> EffectParams {
    if e == PER_KEY { return EffectParams { brightness: c[0x75 + (c[0x0b] & 7) as usize].min(MAX_BRIGHTNESS), speed: 0, slot: RAINBOW, reverse: false }; }
    if !(1..=20).contains(&e) { return EffectParams { brightness: 0, speed: 0, slot: RAINBOW, reverse: false }; }
    let at = 0x3a + (e as usize - 1) * 2;
    EffectParams { brightness: (c[at] & 0x1f).min(MAX_BRIGHTNESS), speed: (c[at + 1] >> 4).min(4), slot: c[at + 1] & 7, reverse: c[at] & 0x80 != 0 }
}
fn light_of(c: &[u8], pal: &[u8]) -> KeyboardLight {
    let e = effect_of(c);
    let p = params_of(c, e);
    let color = if (1..=20).contains(&e) && p.slot < RAINBOW { rgb_at(pal, e as usize * 21 + p.slot as usize * 3) } else { [255; 3] };
    KeyboardLight { effect: e, brightness: p.brightness, speed: p.speed, slot: p.slot, reverse: p.reverse, color, strip: Strip { mode: if c[0x12] > 4 { 0 } else { c[0x12] }, color: c[0x13].min(6), brightness: c[0x14].min(4), speed: c[0x15].min(2) }, sleep: c[0x18] as u16 * 30, debounce: c[3] + 1 }
}
/// Усе, чого не розуміємо, повертається клавіатурі таким самим.
fn light_config(old: &[u8], l: &KeyboardLight) -> Vec<u8> {
    let mut c = old.to_vec();
    (c[0x0a], c[9]) = (l.effect, (l.effect == PER_KEY) as u8);
    let bright = l.brightness.min(MAX_BRIGHTNESS);
    if l.effect == PER_KEY { let i = 0x75 + (c[0x0b] & 7) as usize; c[i] = bright; } else if l.effect > 0 {
        let at = 0x3a + (l.effect as usize - 1) * 2;
        c[at] = bright | if l.reverse { 0x80 } else { 0 };
        c[at + 1] = l.speed.min(4) << 4 | l.slot.min(7);
    }
    (c[0x12], c[0x13], c[0x14], c[0x15]) = (l.strip.mode.min(4), l.strip.color.min(6), l.strip.brightness.min(4), l.strip.speed.min(2));
    c[0x18] = (l.sleep / 30).min(255) as u8;
    c[3] = l.debounce.clamp(1, 5) - 1;
    c
}

pub fn decode_macros(b: &[u8]) -> Res<Vec<Macro>> {
    if b.is_empty() { return Ok(vec![]); }
    let mut list = vec![];
    for i in (0..le(b, 0)).step_by(4) {
        if i + 4 > b.len() { return err(STRANGE); }
        let at = le(b, i);
        let end = at + le(b, i + 2);
        if at >= b.len() || end > b.len() { return err(STRANGE); }
        let ev = at + 1 + b[at] as usize;
        if ev > end || (end - ev) % 4 != 0 { return err(STRANGE); }
        let mut steps = vec![];
        for e in b[ev..end].chunks_exact(4) {
            // Редактор знає лише клавіші; чужий макрос із рухами мишки не псуємо.
            if e[0] >> 4 & 7 != 1 { return err("Макрос має кроки, яких редактор не знає"); }
            steps.push(Step { key: e[3], down: e[0] & 0x80 == 0, delay: (e[0] as u32 & 15) << 16 | (e[1] as u32) << 8 | e[2] as u32 });
        }
        let name: Vec<u16> = b[at + 1..ev].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        list.push(Macro { name: String::from_utf16_lossy(&name), steps });
    }
    Ok(list)
}
pub fn encode_macros(macros: &[Macro]) -> Res<Vec<u8>> {
    let bodies: Vec<Vec<u8>> = macros.iter().map(|m| {
        let name: Vec<u8> = m.name.encode_utf16().take(30).flat_map(u16::to_le_bytes).collect();
        let mut o = vec![name.len() as u8];
        o.extend(name);
        for s in &m.steps { let d = s.delay.min(0xfffff); o.extend([if s.down { 0 } else { 0x80 } | 0x10 | (d >> 16) as u8, (d >> 8) as u8, d as u8, s.key]); }
        o
    }).collect();
    let mut at = macros.len() * 4;
    let total = at + bodies.iter().map(Vec::len).sum::<usize>();
    if total > MACRO_MAX || macros.len() > 100 { return err(format!("Макроси не вміщаються: {total} байтів із {MACRO_MAX}")); }
    let mut o = vec![];
    for b in &bodies { o.extend([at as u8, (at >> 8) as u8, b.len() as u8, (b.len() >> 8) as u8]); at += b.len(); }
    o.extend(bodies.concat());
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn macros_round_trip() {
        let m = vec![Macro { name: "Тест".into(), steps: vec![Step { key: 4, down: true, delay: 70000 }, Step { key: 4, down: false, delay: 10 }] }, Macro { name: String::new(), steps: vec![] }];
        assert_eq!(decode_macros(&encode_macros(&m).unwrap()).unwrap(), m);
        assert!(decode_macros(&[4, 0, 200, 0, 0]).is_err());
        assert!(encode_macros(&vec![Macro { name: String::new(), steps: vec![Step { key: 4, down: true, delay: 1 }; 1100] }]).is_err());
    }
    #[test]
    fn light_round_trip_keeps_unknown_bytes() {
        let mut c: Vec<u8> = (0..128).map(|i| i as u8 ^ 0x55).collect();
        (c[3], c[9], c[0x0a], c[0x0b], c[0x7e], c[0x7f]) = (1, 0, 16, 0, 0x5a, 0xa5);
        let pal = vec![7; 512];
        let l = KeyboardLight { effect: 4, brightness: 5, speed: 3, slot: 2, reverse: true, color: [7; 3], strip: Strip { mode: 3, color: 6, brightness: 1, speed: 2 }, sleep: 600, debounce: 4 };
        let n = light_config(&c, &l);
        assert_eq!(light_of(&n, &pal), l);
        let changed: Vec<usize> = (0..128).filter(|i| n[*i] != c[*i]).collect();
        assert!(changed.iter().all(|i| [3, 9, 0x0a, 0x12, 0x13, 0x14, 0x15, 0x18, 0x40, 0x41].contains(i)), "{changed:x?}");
    }
    #[test]
    fn marks() {
        let mut b = vec![0; BLOCK];
        stamp(&mut b, PALETTE_MARK);
        assert_eq!((b[0x1fa], b[0x1fb], b[0x1fe], b[0x1ff]), (0x5a, 0xa5, 0, 0));
        stamp(&mut b, MATRIX_MARK);
        assert_eq!((b[0x1fe], b[0x1ff]), (0x5a, 0xa5));
    }
    #[test]
    fn frames() {
        let f = frame(0x44, 10, 3, 1, &[1, 2, 3]);
        assert_eq!(f[..8], [0x13, 0x44, 10, 3, 0x13, 1, 2, 3]);
        assert_eq!(f[19], sum(&f));
        assert_eq!(wired_packet(0x84, 0, 128, &[])[..8], [6, 0x84, 0, 0, 1, 0, 128, 0]);
    }
}
