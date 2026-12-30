//! Стан вікна й дії. Пристрої працюють у своїх потоках, відповіді повертаються сюди як функції над станом.
use crate::{access, data::*, effects, headset::{Headset, HeadsetState}, hid::Res, keyboard::*, mouse::{MouseMemory, MouseState}, scene::{Hit, Scene, Shot}, store::{self, Config, EqBand}, sys::{self, Signal}};
use glam::Vec3;
use std::{collections::{BTreeMap, HashMap, HashSet}, sync::{Arc, mpsc::{Sender, channel}}, time::{Duration, Instant}};

pub type Then = Box<dyn FnOnce(&mut State) + Send>;
type Job = Box<dyn FnOnce() + Send>;

#[derive(Clone, Copy, PartialEq)]
pub enum Dev { Kb, Mouse, Head }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab { Light, Paint, Keys, Macros, More }
/// Запис макросу: коли був останній крок і що зараз затиснуто.
pub struct Rec { at: Instant, held: HashSet<u8> }

/// Стільки зміна чекає, поки людина розбудить клавіатуру, мс.
const PATIENT: u64 = 20_000;

pub struct State {
    tx: [Sender<Job>; 3],
    back: Arc<dyn Fn(Then) + Send + Sync>,
    pub page: Shot,
    /// Ширина вікна в точках: від неї залежить місце для мишки між підписами.
    pub width: f32,
    pub cfg: Config,
    pub cfg_dirty: bool,
    pub autostart: bool,
    pub ghub: bool,
    pub kb: Option<Box<KeyboardState>>,
    pub mouse: Option<MouseState>,
    pub mem: Option<MouseMemory>,
    pub draft: Option<MouseMemory>,
    pub head: Option<HeadsetState>,
    pub err: [Option<String>; 3],
    /// Скільки записів у кожен пристрій ще не завершено.
    pend: [u32; 3],
    pub tab: Tab,
    pub layer: usize,
    pub selected: Option<Hit>,
    pub brush: Rgb,
    pub paint: Option<BTreeMap<u8, Rgb>>,
    pub keys: [BTreeMap<u8, u32>; 2],
    pub macros: Vec<Macro>,
    pub cur: usize,
    pub rec: Option<Rec>,
    pub eq: [f32; 10],
    pub sure: Option<(String, Instant)>,
    pub toast: Option<(String, bool, Instant)>,
    /// Підсвітка, поки повзунок ще тягнуть.
    pub preview: Option<KeyboardLight>,
    /// Мініатюри ефектів і час їхнього останнього кроку.
    pub demos: effects::Demos,
    pub demo_at: Instant,
    read_at: Instant,
    kb_at: Instant,
}

pub fn vec(c: Rgb) -> Vec3 { Vec3::from(c.map(|v| v as f32 / 255.0)) }
/// Підсвітка клавіатури в тому вигляді, який розуміє прев'ю.
pub fn shine(l: &KeyboardLight) -> effects::Light {
    let s = l.strip;
    effects::Light { effect: l.effect, brightness: l.brightness, speed: l.speed, slot: l.slot, reverse: l.reverse, color: vec(l.color), strip: effects::Strip { mode: s.mode, color: s.color as usize, brightness: s.brightness, speed: s.speed } }
}

impl State {
    pub fn new(back: Arc<dyn Fn(Then) + Send + Sync>) -> Self {
        let tx = std::array::from_fn(|_| { let (tx, rx) = channel::<Job>(); std::thread::spawn(move || for j in rx { j(); }); tx });
        let cfg = Config::load();
        let mut eq = [0.0; 10];
        if let Some(b) = &cfg.eq { for (e, b) in eq.iter_mut().zip(b) { *e = b.gain as f32; } }
        let now = Instant::now();
        Self { tx, back, page: Shot::Overview, width: 1320.0, cfg, cfg_dirty: false, autostart: sys::autostart(), ghub: sys::ghub(), kb: None, mouse: None, mem: None, draft: None, head: None, err: [None, None, None], pend: [0; 3], tab: Tab::Light, layer: 0, selected: None, brush: [255, 157, 60], paint: None, keys: Default::default(), macros: vec![], cur: 0, rec: None, eq, sure: None, toast: None, preview: None, demos: Default::default(), demo_at: now, read_at: now, kb_at: now }
    }

    // ── Обмін ──

    fn send<T: Send + 'static>(&self, d: Dev, job: impl FnOnce() -> Res<T> + Send + 'static, then: impl FnOnce(&mut State, Res<T>) + Send + 'static) {
        let back = self.back.clone();
        let _ = self.tx[d as usize].send(Box::new(move || { let r = job(); back(Box::new(move |s| then(s, r))); }));
    }
    /// Читання у фоні: якщо тим часом почався запис, стара відповідь уже не потрібна.
    fn load<T: Send + 'static>(&mut self, d: Dev, job: impl FnOnce() -> Res<T> + Send + 'static, then: impl FnOnce(&mut State, T) + Send + 'static) {
        self.send(d, job, move |s, r| {
            if s.pend[d as usize] > 0 { return; }
            match r { Ok(v) => { s.err[d as usize] = None; then(s, v); } Err(e) => s.err[d as usize] = Some(e.to_string()) }
        });
    }
    /// Зміна на пристрої. Відповідь застосовуємо, коли в черзі більше нічого немає; після збою перечитуємо справжній стан.
    fn run<T: Send + 'static>(&mut self, d: Dev, job: impl FnOnce() -> Res<T> + Send + 'static, then: impl FnOnce(&mut State, T, bool) + Send + 'static) {
        self.pend[d as usize] += 1;
        self.send(d, job, move |s, r| {
            s.pend[d as usize] -= 1;
            let last = s.pend[d as usize] == 0;
            match r { Ok(v) => { s.err[d as usize] = None; then(s, v, last); } Err(e) => { s.say(e.to_string(), true); s.reload(d); } }
        });
    }
    pub fn busy(&self) -> bool { self.pend.iter().any(|p| *p > 0) }
    pub fn writing(&self, d: Dev) -> bool { self.pend[d as usize] > 0 }
    pub fn say(&mut self, t: impl Into<String>, bad: bool) { self.toast = Some((t.into(), bad, Instant::now() + Duration::from_millis(if bad { 7000 } else { 2600 }))); }

    pub fn reload(&mut self, d: Dev) {
        match d {
            Dev::Kb => { self.kb_at = Instant::now(); self.load(d, || access::kb(0, |k| k.state()), |s, k| s.take_kb(k)) }
            Dev::Mouse => self.load(d, || access::mouse(|m| Ok((m.state()?, m.memory()?))), |s, (m, mem)| {
                s.mouse = Some(m);
                let clean = s.draft.is_none() || s.draft == s.mem;
                if clean { s.draft = Some(mem.clone()); }
                s.mem = Some(mem);
            }),
            Dev::Head => self.load(d, || access::head(|h| h.state()), |s, h| s.head = Some(h)),
        }
    }
    pub fn refresh(&mut self) { self.read_at = Instant::now(); self.ghub = sys::ghub(); for d in [Dev::Kb, Dev::Mouse, Dev::Head] { self.reload(d); } }
    /// Повернулися до вікна: на пристроях могли щось змінити кнопками.
    pub fn focused(&mut self) { if self.read_at.elapsed() > Duration::from_secs(15) && !self.busy() { self.refresh(); } }
    /// Трей змінив DPI за правилом програми.
    pub fn dpi_changed(&mut self) { self.load(Dev::Mouse, || access::mouse(|m| m.state()), |s, m| s.mouse = Some(m)); }
    /// Заряд, поки вікно відкрите: щохвилини, клавіатура рідше за свій сон.
    pub fn tick(&mut self) -> Duration {
        const MINUTE: Duration = Duration::from_secs(60);
        if self.read_at.elapsed() >= MINUTE {
            self.read_at = Instant::now();
            self.dpi_changed();
            self.load(Dev::Head, || access::head(|h| h.state()), |s, h| s.head = Some(h));
            if self.kb_at.elapsed() >= MINUTE * 10 {
                self.kb_at = Instant::now();
                self.load(Dev::Kb, || access::kb(0, |k| Ok(k.charge())), |s, c| if let Some(k) = &mut s.kb && c.battery.is_some() { k.charge = c; });
            }
        }
        MINUTE.saturating_sub(self.read_at.elapsed())
    }

    // ── Клавіатура ──

    fn take_kb(&mut self, k: KeyboardState) {
        if !self.dirty_macros() { self.macros = k.macros.clone().unwrap_or_default(); self.cur = self.cur.min(self.macros.len().saturating_sub(1)); }
        self.kb = Some(Box::new(k));
    }
    pub fn dirty_macros(&self) -> bool { self.kb.as_ref().and_then(|k| k.macros.as_ref()).is_some_and(|m| *m != self.macros) }
    pub fn set_light(&mut self, l: KeyboardLight) {
        self.preview = None;
        let Some(k) = &mut self.kb else { return };
        if k.light == l { return; }
        k.light = l.clone();
        self.run(Dev::Kb, move || access::kb(PATIENT, |k| { k.set_light(&l)?; k.light() }), |s, l, last| if last && let Some(k) = &mut s.kb {
            let e = l.effect as usize;
            if e < 21 { k.effects[e] = EffectParams { brightness: l.brightness, speed: l.speed, slot: l.slot, reverse: l.reverse }; if e > 0 && l.slot < RAINBOW { k.palette[e][l.slot as usize] = l.color; } }
            k.light = l;
        });
    }
    /// Перехід на інший ефект із тими параметрами, які клавіатура для нього пам'ятає.
    pub fn pick_effect(&mut self, id: u8) { if let Some(l) = self.light_of(id) { self.set_light(l); } }
    /// Як світитиметься клавіатура з цим ефектом.
    pub fn light_of(&self, id: u8) -> Option<KeyboardLight> {
        let k = self.kb.as_ref()?;
        if k.light.effect == id { return Some(self.preview.as_ref().unwrap_or(&k.light).clone()); }
        let mut l = KeyboardLight { effect: id, ..k.light.clone() };
        match k.effects.get(id as usize) {
            Some(p) if id > 0 => { (l.brightness, l.speed, l.slot, l.reverse) = (p.brightness, p.speed, p.slot, p.reverse); if p.slot < RAINBOW { l.color = k.palette[id as usize][p.slot as usize]; } }
            _ => if l.brightness == 0 { l.brightness = 9 },
        }
        Some(l)
    }
    pub fn paint_key(&mut self, id: u8) { if let Some(k) = &self.kb && KEYS.iter().any(|x| x.id == id) { let b = self.brush; self.paint.get_or_insert_with(|| k.colors.clone()).insert(id, b); } }
    pub fn save_paint(&mut self) {
        let Some(p) = self.paint.clone() else { return };
        self.run(Dev::Kb, move || access::kb(PATIENT, |k| { k.set_colors(&p)?; k.state() }), |s, k, _| { s.paint = None; s.take_kb(k); s.say("Кольори в клавіатурі", false); });
    }
    pub fn code(&self, id: u8) -> u32 { self.keys[self.layer].get(&id).copied().unwrap_or_else(|| self.saved_code(id)) }
    fn saved_code(&self, id: u8) -> u32 { self.kb.as_ref().map_or(0, |k| k.layers[self.layer][id as usize]) }
    pub fn set_key(&mut self, id: u8, code: u32) { if code == self.saved_code(id) { self.keys[self.layer].remove(&id); } else { self.keys[self.layer].insert(id, code); } }
    pub fn save_keys(&mut self) {
        let l = self.keys.clone();
        self.run(Dev::Kb, move || access::kb(PATIENT, |k| { for (i, l) in l.iter().enumerate() { if !l.is_empty() { k.set_keys(i, l)?; } } k.state() }), |s, k, _| { s.keys = Default::default(); s.take_kb(k); s.say("Призначення в клавіатурі", false); });
    }
    pub fn save_macros(&mut self) {
        self.stop_rec();
        let m = self.macros.clone();
        self.run(Dev::Kb, move || access::kb(PATIENT, |k| { k.set_macros(&m)?; k.state() }), |s, k, _| { s.macros = k.macros.clone().unwrap_or_default(); s.take_kb(k); s.say("Макроси в клавіатурі", false); });
    }
    pub fn restore_kb(&mut self) {
        self.run(Dev::Kb, || access::kb(PATIENT, |k| { k.restore()?; k.state() }), |s, k, _| { (s.paint, s.keys) = (None, Default::default()); s.macros = k.macros.clone().unwrap_or_default(); s.take_kb(k); s.say("Клавіатуру повернуто", false); });
    }
    pub fn stop_rec(&mut self) { self.rec = None; }
    pub fn start_rec(&mut self) { if let Some(m) = self.macros.get_mut(self.cur) { m.steps.clear(); self.rec = Some(Rec { at: Instant::now(), held: HashSet::new() }); } }
    /// Крок макросу з клавіатури. Пауза належить кроку, після якого вона триває.
    pub fn record(&mut self, key: u8, down: bool) {
        let (Some(r), Some(m)) = (&mut self.rec, self.macros.get_mut(self.cur)) else { return };
        if down != !r.held.contains(&key) { return; }
        if let Some(l) = m.steps.last_mut() { l.delay = r.at.elapsed().as_millis().min(60_000) as u32; }
        m.steps.push(Step { key, down, delay: 10 });
        r.at = Instant::now();
        if down { r.held.insert(key); } else { r.held.remove(&key); }
    }

    // ── Мишка й навушники ──

    pub fn set_dpi(&mut self, d: u16) {
        if let Some(m) = &mut self.mouse { m.dpi = d; }
        self.run(Dev::Mouse, move || access::mouse(|m| { m.set_dpi(d)?; m.state() }), |s, m, last| if last { s.mouse = Some(m) });
    }
    fn memory(&mut self, text: &'static str, job: impl FnOnce(&mut crate::mouse::Mouse) -> Res<MouseMemory> + Send + 'static) {
        self.run(Dev::Mouse, || access::mouse(job), move |s, m, _| { s.draft = Some(m.clone()); s.mem = Some(m); s.say(text, false); s.dpi_changed(); });
    }
    pub fn save_memory(&mut self) { if let Some(d) = self.draft.clone() { self.memory("Записано в мишку й перевірено", move |m| m.set_memory(&d)); } }
    pub fn restore_mouse(&mut self) { self.memory("Пам'ять мишки повернуто", |m| m.restore()); }
    pub fn factory_mouse(&mut self) { self.memory("Діє заводський профіль", |m| m.factory()); }

    pub fn set_head(&mut self, now: impl FnOnce(&mut HeadsetState), job: impl FnOnce(&mut Headset) -> Res<()> + Send + 'static) {
        if let Some(h) = &mut self.head { now(h); }
        self.run(Dev::Head, move || access::head(|h| { job(h)?; h.state() }), |s, h, last| if last { s.head = Some(h) });
    }
    pub fn send_eq(&mut self) {
        let b: Vec<EqBand> = EQ_FREQ.iter().zip(self.eq).map(|(f, g)| EqBand { freq: *f, gain: g as f64, q: 0.688 }).collect();
        let sent = b.clone();
        self.run(Dev::Head, move || access::head(|h| h.set_eq(&b)), |s, _, _| { s.cfg.eq = Some(sent); s.cfg_dirty = true; });
    }

    // ── Програма ──

    pub fn save_cfg(&mut self) {
        self.cfg_dirty = false;
        match self.cfg.save() { Ok(()) => { Signal::send(sys::CONFIG); } Err(e) => self.say(e.to_string(), true) }
    }
    pub fn set_autostart(&mut self, on: bool) { match sys::set_autostart(on) { Ok(()) => self.autostart = on, Err(e) => self.say(e.to_string(), true) } }
    pub fn go(&mut self, p: Shot) { if self.page != p { (self.page, self.selected, self.sure, self.preview) = (p, None, None, None); self.stop_rec(); if p == Shot::Mouse { self.ghub = sys::ghub(); } } }
    pub fn open_tab(&mut self, t: Tab) { (self.tab, self.selected, self.sure, self.preview) = (t, None, None, None); self.stop_rec(); }
    /// Незаписані зміни: тоді закрите вікно не вивантажуємо, а лише ховаємо.
    pub fn drafts(&self) -> bool { self.busy() || self.rec.is_some() || self.paint.is_some() || self.keys.iter().any(|k| !k.is_empty()) || self.draft != self.mem || self.dirty_macros() }
    pub fn kb_backup() -> bool { store::has_backup(store::KB_BACKUP) }
    pub fn mouse_backup() -> bool { store::has_backup(store::MOUSE_BACKUP) }

    /// Переносить стан у сцену; перемальовує її лише тоді, коли щось справді змінилося.
    pub fn sync(&self, sc: &mut Scene) {
        let mut dirty = false;
        fn set<T: PartialEq>(to: &mut T, v: T, d: &mut bool) { if *to != v { *to = v; *d = true; } }
        if sc.look.0 != self.cfg.mouse_look || sc.look.1 != self.cfg.head_look { sc.looks(&self.cfg.mouse_look, &self.cfg.head_look); }
        set(&mut sc.night, self.cfg.theme == "night", &mut dirty);
        let e = |d: Dev| self.err[d as usize].is_some();
        set(&mut sc.asleep, [self.kb.is_none() || e(Dev::Kb), self.mouse.is_none() || e(Dev::Mouse), self.head.is_none() || e(Dev::Head)], &mut dirty);
        set(&mut sc.wired, self.kb.as_ref().is_none_or(|k| k.charge.link == Link::Usb), &mut dirty);
        if let Some(k) = &self.kb {
            let mut l = self.preview.as_ref().unwrap_or(&k.light).clone();
            if self.paint.is_some() { if l.effect != PER_KEY { l.brightness = 9; } l.effect = PER_KEY; }
            set(&mut sc.light, shine(&l), &mut dirty);
            set(&mut sc.colors, self.paint.as_ref().unwrap_or(&k.colors).iter().map(|(i, c)| (*i, vec(*c))).collect(), &mut dirty);
        }
        let on_keys = self.page == Shot::Keyboard && self.tab == Tab::Keys;
        set(&mut sc.selected, if on_keys || self.page == Shot::Mouse { self.selected } else { None }, &mut dirty);
        set(&mut sc.pickable, matches!(self.tab, Tab::Keys | Tab::Paint), &mut dirty);
        set(&mut sc.tints, if on_keys { self.keys[self.layer].keys().map(|i| (*i, rgb("#eda45c"))).collect() } else { HashMap::new() }, &mut dirty);
        set(&mut sc.stage, match self.page { Shot::Overview => [0.05, 0.12, 0.95, 0.84], Shot::Keyboard => [0.09, 0.11, 0.91, 0.54], Shot::Mouse => [212.0 / self.width, 0.17, 1.0 - 604.0 / self.width, 0.86], Shot::Headset => [0.06, 0.16, 0.5, 0.9], Shot::Rules => [0.03, 0.2, 0.5, 0.85] }, &mut dirty);
        if sc.shot != self.page { sc.go(self.page); dirty = true; }
        sc.dirty |= dirty;
    }
}
