//! Сторінки вікна.
use crate::{keyboard::Link, data::*, keyboard::*, kit::*, scene::{Hit, Scene, Shot}, state::{Dev, State, Tab, shine, vec}, store::Rule};
use egui::*;
use std::time::{Duration, Instant};

pub fn draw(ui: &mut Ui, s: &mut State, scene: Option<&mut Scene>) {
    let ctx = ui.ctx().clone();
    let full = ctx.content_rect();
    theme(&ctx, s.cfg.theme == "night");
    s.width = full.width();
    if let Some(sc) = scene { stage(ui, full, s, sc); }
    top(&ctx, full, s);
    match s.page {
        Shot::Overview => overview(&ctx, full, s),
        Shot::Keyboard => keyboard(&ctx, full, s),
        Shot::Mouse => mouse(&ctx, full, s),
        Shot::Headset => headset(&ctx, full, s),
        Shot::Rules => rules(&ctx, full, s),
    }
    toast(&ctx, full, s);
    // Налаштування програми зберігаємо, коли людина закінчила рух чи ввід.
    if s.cfg_dirty && !ctx.input(|i| i.pointer.any_down()) && !ctx.egui_wants_keyboard_input() { s.save_cfg(); }
}

fn area<R>(ctx: &Context, id: &str, at: Pos2, f: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> { Area::new(Id::unique(id)).fixed_pos(at).constrain(false).show(ctx, f) }

// ── Сцена: клацання, малювання, обертання ──

fn stage(ui: &mut Ui, full: Rect, s: &mut State, sc: &mut Scene) {
    let re = ui.interact(full, Id::unique("stage"), Sense::click_and_drag());
    let frac = |p: Pos2| ((p.x - full.left()) / full.width(), (p.y - full.top()) / full.height());
    let hit = re.hover_pos().or(re.interact_pointer_pos()).and_then(|p| { let (x, y) = frac(p); sc.pick(x, y) });
    let painting = s.page == Shot::Keyboard && s.tab == Tab::Paint;
    if painting && re.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down()) {
        if let Some(Hit::Key(k)) = hit { s.paint_key(k); }
    } else if re.dragged() { let d = re.drag_delta(); if d != Vec2::ZERO { sc.rotate(d.x, d.y); } }
    if re.double_clicked() && !painting { sc.straighten(); }
    let hover = if re.dragged() { None } else { hit };
    if sc.hover != hover { sc.hover = hover; sc.dirty = true; }
    if re.contains_pointer() { ui.ctx().set_cursor_icon(if hit.is_some_and(|h| s.page != Shot::Keyboard || sc.pickable && h != Hit::Key(KNOB)) { CursorIcon::PointingHand } else { CursorIcon::Grab }); }
    if re.clicked() {
        ui.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) });
        match hit {
            Some(Hit::Keyboard) => s.go(Shot::Keyboard),
            Some(Hit::Mouse) => s.go(Shot::Mouse),
            Some(Hit::Headset) => s.go(Shot::Headset),
            Some(h @ Hit::Key(k)) if s.tab == Tab::Keys && k != KNOB => s.selected = if s.selected == hit { None } else { Some(h) },
            Some(h @ Hit::Button(_)) if s.draft.is_some() => s.selected = if s.selected == hit { None } else { Some(h) },
            _ => {}
        }
    }
    if s.page == Shot::Mouse && s.mouse.is_some() && s.draft.is_some() { leaders(ui, full, sc); }
}

/// Місця підписів кнопок мишки: зліва й перед бічною панеллю.
fn callout(i: usize, full: Rect) -> Rect {
    let (left, y) = [(true, 0.17), (false, 0.32), (false, 0.13), (true, 0.57), (true, 0.38), (false, 0.64)][i];
    Rect::from_min_size(pos2(if left { full.left() + 18.0 } else { full.right() - 582.0 }, full.top() + full.height() * y), vec2(172.0, 50.0))
}
fn leaders(ui: &Ui, full: Rect, sc: &Scene) {
    // Коли мишку розвернули, лінії перехрещувалися б, тож вони тануть; самі підписи лишаються.
    let show = 1.0 - ((sc.turned() - 0.5) / 0.4).clamp(0.0, 1.0);
    if show == 0.0 { return; }
    let mut q = ui.painter().clone();
    q.multiply_opacity(show);
    for i in 0..6 {
        let ((x, y), r) = (sc.button_point(i), callout(i, full));
        let to = pos2(full.left() + x * full.width(), full.top() + y * full.height());
        let left = r.center().x < to.x;
        let from = pos2(if left { r.right() } else { r.left() }, r.center().y);
        q.line(vec![from, from + vec2(if left { 18.0 } else { -18.0 }, 0.0), to], Stroke::new(1.4, pal().float.gamma_multiply(0.55)));
        q.circle(to, 4.0, pal().paper, Stroke::new(2.0, pal().float));
    }
}

// ── Верхній рядок ──

fn top(ctx: &Context, full: Rect, s: &mut State) {
    area(ctx, "nav", full.min + vec2(18.0, 14.0), |ui| frame(4).corner_radius(13).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.horizontal(|ui| for (p, t) in [(Shot::Overview, "Огляд"), (Shot::Keyboard, "Клавіатура"), (Shot::Mouse, "Мишка"), (Shot::Headset, "Навушники"), (Shot::Rules, "Автоматика")] { if btn(ui, t, Kind::Ghost, s.page == p) { s.go(p); } });
    }));
    let info = |s: &State, d: Dev| match d {
        Dev::Kb => s.kb.as_ref().map(|k| (k.charge.battery, k.charge.charging)),
        Dev::Mouse => s.mouse.as_ref().map(|m| (m.battery, m.charging)),
        Dev::Head => s.head.as_ref().map(|h| (h.battery, h.charging)),
    };
    Area::new(Id::unique("batteries")).anchor(Align2::RIGHT_TOP, vec2(-18.0, 14.0)).show(ctx, |ui| ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (d, name, page) in [(Dev::Kb, "F75", Shot::Keyboard), (Dev::Mouse, "G305", Shot::Mouse), (Dev::Head, "G325", Shot::Headset)] {
            let (st, e) = (info(s, d), s.err[d as usize].clone());
            let (b, ch) = st.unwrap_or((None, false));
            let value = match (st, b) { (None, _) if e.is_some() => "немає зв'язку".into(), (None, _) => "…".into(), (_, Some(b)) => format!("{b}%"), _ if d == Dev::Kb && s.kb.as_ref().is_some_and(|k| k.charge.link == Link::Usb) => "кабель".into(), _ => "?".into() };
            let hint = e.clone().unwrap_or_else(|| if d == Dev::Kb && b.is_none() { "Заряд F75 видно лише через 2.4 ГГц або Bluetooth".into() } else { name.into() });
            if battery(ui, name, &value, b, b.is_some_and(|b| b <= s.cfg.low_battery) && !ch, e.is_some(), ch, &hint) { s.go(page); }
        }
    }));
}

fn toast(ctx: &Context, full: Rect, s: &mut State) {
    let on = s.toast.as_ref().is_some_and(|t| t.2 > Instant::now());
    let k = ctx.animate_bool_with_time(Id::unique("toast"), on, 0.18);
    let Some((t, bad, until)) = &s.toast else { return };
    if on { ctx.request_repaint_after(until.saturating_duration_since(Instant::now())); } else if k == 0.0 { s.toast = None; return; }
    let (p, bad) = (pal(), *bad);
    Area::new(Id::unique("toast-box")).order(Order::Tooltip).interactable(false).anchor(Align2::CENTER_TOP, vec2(0.0, 60.0 + 16.0 * k)).show(ctx, |ui| {
        ui.set_opacity(k);
        Frame::new().fill(if bad { p.bad } else { p.ink }).corner_radius(12).inner_margin(Margin::symmetric(18, 10)).show(ui, |ui| { ui.set_max_width((full.width() - 60.0).min(500.0)); words(ui, t, font(14.0), p.paper); });
    });
}

/// Незворотна дія: перше натискання питає, друге виконує.
fn careful(ui: &mut Ui, s: &mut State, t: &str) -> bool {
    let asked = s.sure.as_ref().is_some_and(|(x, at)| x == t && at.elapsed() < Duration::from_secs(4));
    if !btn(ui, if asked { "Точно повернути?" } else { t }, if asked { Kind::Danger } else { Kind::Plain }, false) { return false; }
    s.sure = if asked { None } else { ui.ctx().request_repaint_after(Duration::from_secs(4)); Some((t.into(), Instant::now())) };
    asked
}
fn missing(ctx: &Context, full: Rect, s: &mut State, d: Dev, name: &str) {
    area(ctx, "miss", pos2(full.center().x - 220.0, full.top() + full.height() * 0.6), |ui| frame(24).show(ui, |ui| {
        ui.set_width(392.0);
        h2(ui, name);
        let e = s.err[d as usize].clone();
        text(ui, e.as_deref().unwrap_or("Читаю пристрій…"));
        if e.is_some() && btn(ui, "Спробувати ще раз", Kind::Main, false) { s.err[d as usize] = None; s.reload(d); }
    }));
}
fn choose<T: PartialEq + Copy>(ui: &mut Ui, groups: Actions<T>, now: T) -> Option<T> {
    let mut out = None;
    for (name, list) in groups { h4(ui, name); wrap(ui, |ui| for (v, t) in *list { if chip(ui, t, *v == now) { out = Some(*v); } }); ui.add_space(4.0); }
    out
}

// ── Огляд ──

fn overview(ctx: &Context, full: Rect, s: &mut State) {
    let kb = s.kb.as_ref().map(|k| vec![EFFECTS.iter().find(|e| e.id == k.light.effect).map_or("Інший ефект", |e| e.name).to_string(), match k.charge.link { Link::Usb => "Кабель", Link::Radio => "2.4 ГГц", Link::Bt => "Bluetooth" }.to_string() + &k.charge.battery.map_or(String::new(), |b| format!(", {b}%"))]);
    let mouse = s.mouse.as_ref().map(|m| [Some(format!("{} DPI, {} Гц", m.dpi, m.rate)), m.battery.map(|b| format!("Батарейка {b}%"))].into_iter().flatten().collect());
    let head = s.head.as_ref().map(|h| [h.battery.map(|b| format!("Заряд {b}%{}", if h.charging { ", заряджаються" } else { "" })), h.sidetone.map(|v| if v > 0 { format!("Чутність себе {v}") } else { "Себе не чути".into() })].into_iter().flatten().collect());
    let cards: [(Dev, Shot, &str, Option<Vec<String>>); 3] = [(Dev::Kb, Shot::Keyboard, "AULA F75", kb), (Dev::Mouse, Shot::Mouse, "Logitech G305", mouse), (Dev::Head, Shot::Headset, "Logitech G325", head)];
    const W: f32 = 222.0;
    area(ctx, "cards", pos2(full.center().x - (W * 3.0 + 24.0) / 2.0, full.bottom() - 20.0 - 92.0), |ui| ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        for (d, page, name, lines) in cards {
            let lines = lines.unwrap_or_else(|| vec![s.err[d as usize].clone().unwrap_or("Читаю…".into())]);
            let all: Vec<_> = [(name, semi(16.0), false)].into_iter().chain(lines.iter().map(|l| (l.as_str(), font(14.0), true))).collect();
            if card(ui, W, 92.0, &all, false).clicked() { s.go(page); }
        }
    }));
}

// ── Клавіатура ──

fn keyboard(ctx: &Context, full: Rect, s: &mut State) {
    if s.kb.is_none() { return missing(ctx, full, s, Dev::Kb, "AULA F75"); }
    let h = (full.height() * 0.39).max(284.0);
    area(ctx, "dock", pos2(full.left() + 18.0, full.bottom() - 18.0 - h), |ui| frame(0).show(ui, |ui| {
        ui.set_min_size(vec2(full.width() - 36.0, h));
        ui.set_max_size(vec2(full.width() - 36.0, h));
        ui.spacing_mut().item_spacing.y = 0.0;
        Frame::new().inner_margin(Margin { left: 16, right: 20, top: 12, bottom: 8 }).show(ui, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (t, n) in [(Tab::Light, "Підсвітка"), (Tab::Paint, "Свої кольори"), (Tab::Keys, "Призначення"), (Tab::Macros, "Макроси"), (Tab::More, "Інше")] { if btn(ui, n, Kind::Ghost, s.tab == t) { s.open_tab(t); } }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if s.writing(Dev::Kb) { note(ui, if s.kb.as_ref().is_some_and(|k| k.charge.link == Link::Usb) { "Записую…" } else { "Записую… Якщо клавіатура спить, натисни на ній клавішу" }); }
                else if let Some(e) = &s.err[Dev::Kb as usize] { bad(ui, e); }
            });
        }));
        ScrollArea::vertical().id_salt(("dock", s.tab as u8)).max_height(h - 74.0).auto_shrink(false).show(ui, |ui| Frame::new().inner_margin(Margin { left: 20, right: 20, top: 6, bottom: 6 }).show(ui, |ui| match s.tab {
            Tab::Light => light_tab(ui, s), Tab::Paint => paint_tab(ui, s), Tab::Keys => keys_tab(ui, s), Tab::Macros => macro_tab(ui, s), Tab::More => more_tab(ui, s),
        }));
    }));
}

/// Повзунок, що змінює одне поле підсвітки: показ одразу, запис на відпусканні.
fn light_slider(ui: &mut Ui, s: &mut State, l: &KeyboardLight, label: &str, g: Range, now: f32, show: impl Fn(f32) -> String, put: impl Fn(&mut KeyboardLight, f32)) {
    let with = |v| { let mut n = l.clone(); put(&mut n, v); n };
    match slider(ui, label, g, now, show) { Act::Preview(v) => s.preview = Some(with(v)), Act::Commit(v) => s.set_light(with(v)), Act::None => {} }
}
/// Живі мініатюри: колір і швидкість ті, з якими ефект справді ввімкнеться, а яскравість завжди повна, щоб його було видно.
fn effect_tiles(ui: &mut Ui, s: &mut State, now: u8) {
    const STEP: Duration = Duration::from_millis(50);
    let moving = ui.input(|i| i.focused);
    let past = s.demo_at.elapsed();
    let dt = if moving && past >= STEP { s.demo_at = Instant::now(); past.as_secs_f32().min(0.2) } else { 0.0 };
    if moving { ui.ctx().request_repaint_after(STEP.saturating_sub(s.demo_at.elapsed())); }
    let colors = s.paint.as_ref().or(s.kb.as_ref().map(|k| &k.colors)).map(|m| m.iter().map(|(i, c)| (*i, vec(*c))).collect()).unwrap_or_default();
    let gap = 6.0;
    let room = ui.available_width();
    let n = ((room + gap) / (92.0 + gap)).floor().max(1.0);
    let w = ((room - gap * (n - 1.0)) / n).floor();
    let mut pick = None;
    ui.spacing_mut().item_spacing.y = gap;
    wrap(ui, |ui| for x in &EFFECTS {
        let Some(l) = s.light_of(x.id) else { continue };
        let lit = s.demos.step(dt, &crate::effects::Light { brightness: 9, ..shine(&l) }, &colors);
        let keys = KEYS.iter().zip(lit).map(|(k, c)| {
            let dark = glam::vec3(0.15, 0.17, 0.22);
            let c = (dark + (c.powf(0.8) - dark).max(glam::Vec3::ZERO)).min(glam::Vec3::ONE) * 255.0;
            (Rect::from_min_max(pos2(k.x / W, k.y / H), pos2((k.x + k.w) / W, (k.y + 1.0) / H)), Color32::from_rgb(c.x as u8, c.y as u8, c.z as u8))
        });
        if tile(ui, x.name, w, x.id == now, keys) && x.id != now { pick = Some(x.id); }
    });
    if let Some(id) = pick { s.pick_effect(id); }
}
fn light_tab(ui: &mut Ui, s: &mut State) {
    let l = s.kb.as_ref().unwrap().light.clone();
    let e = EFFECTS.iter().find(|x| x.id == l.effect);
    let (plus, plain) = (|v: f32| format!("{}", v + 1.0), |v: f32| format!("{v}"));
    cols(ui, &[2.3, 1.0, 1.0], |ui, i| match i {
        0 => {
            h3(ui, "Ефект");
            effect_tiles(ui, s, l.effect);
            if e.is_some_and(|e| e.tap) { note(ui, "Реагує на натискання. Натисни щось: сцена покаже те саме."); }
        }
        1 => {
            h3(ui, &e.map_or(format!("Ефект {}", l.effect), |e| e.name.into()));
            if l.effect != 0 { light_slider(ui, s, &l, "Яскравість", range(0.0, 9.0, 1.0), l.brightness as f32, plain, |l, v| l.brightness = v as u8); }
            if e.is_none_or(|e| e.speed) { light_slider(ui, s, &l, "Швидкість", range(0.0, 4.0, 1.0), l.speed as f32, plus, |l, v| l.speed = v as u8); }
            if e.is_none_or(|e| e.color) && (1..=20).contains(&l.effect) {
                text(ui, "Колір");
                let pal = s.kb.as_ref().unwrap().palette[l.effect as usize];
                wrap(ui, |ui| {
                    for (n, c) in pal.iter().enumerate() { if swatch(ui, &format!("Колір {}", n + 1), Some(if l.slot as usize == n { s.preview.as_ref().map_or(l.color, |p| p.color) } else { *c }), 28.0, l.slot as usize == n) { s.set_light(KeyboardLight { slot: n as u8, color: *c, ..l.clone() }); } }
                    if swatch(ui, "Різнобарвний", None, 28.0, l.slot == RAINBOW) { s.set_light(KeyboardLight { slot: RAINBOW, ..l.clone() }); }
                    if l.slot < RAINBOW { match color(ui, "slot", l.color) { Act::Preview(c) => s.preview = Some(KeyboardLight { color: c, ..l.clone() }), Act::Commit(c) => s.set_light(KeyboardLight { color: c, ..l.clone() }), Act::None => {} } }
                });
            }
            if e.is_some_and(|e| e.reverse) && let Some(v) = toggle(ui, "Навпаки", l.reverse, "") { s.set_light(KeyboardLight { reverse: v, ..l.clone() }); }
            if l.effect == PER_KEY && btn(ui, "Розфарбувати клавіші", Kind::Main, false) { s.open_tab(Tab::Paint); }
        }
        _ => {
            h3(ui, "Світлова смуга");
            let list: Vec<_> = STRIP_MODES.iter().enumerate().map(|(i, t)| (i as u8, t.to_string())).collect();
            if let Some(m) = segments(ui, "Режим", &list, l.strip.mode) { s.set_light(KeyboardLight { strip: Strip { mode: m, ..l.strip }, ..l.clone() }); }
            if l.strip.mode > 0 { light_slider(ui, s, &l, "Яскравість смуги", range(0.0, 4.0, 1.0), l.strip.brightness as f32, plain, |l, v| l.strip.brightness = v as u8); }
            if [1, 2, 4].contains(&l.strip.mode) { light_slider(ui, s, &l, "Швидкість смуги", range(0.0, 2.0, 1.0), l.strip.speed as f32, plus, |l, v| l.strip.speed = v as u8); }
            if l.strip.mode > 2 {
                text(ui, "Колір смуги");
                wrap(ui, |ui| for (n, c) in STRIP_COLORS.iter().enumerate() { if swatch(ui, &format!("Колір смуги {}", n + 1), Some(bytes(c)), 28.0, l.strip.color as usize == n) { s.set_light(KeyboardLight { strip: Strip { color: n as u8, ..l.strip }, ..l.clone() }); } });
            }
        }
    });
}
fn bytes(h: &str) -> Rgb { rgb(h).to_array().map(|v| (v * 255.0).round() as u8) }

fn paint_tab(ui: &mut Ui, s: &mut State) {
    const INKS: [&str; 10] = ["#ffffff", "#ff9d3c", "#ff4d4d", "#ff6fb5", "#9b6bff", "#3f7bff", "#35d0ff", "#3ddc84", "#ffe14d", "#000000"];
    cols(ui, &[1.0, 1.0, 1.0], |ui, i| match i {
        0 => {
            h3(ui, "Пензель");
            wrap(ui, |ui| {
                for h in INKS { let c = bytes(h); if swatch(ui, if c == [0; 3] { "Без світла" } else { h }, Some(c), 36.0, s.brush == c) { s.brush = c; } }
                if let Act::Preview(c) | Act::Commit(c) = color(ui, "ink", s.brush) { s.brush = c; }
            });
            note(ui, "Клацай або веди по клавішах. Правою кнопкою обертай сцену.");
        }
        1 => {
            h3(ui, "Залити групу");
            wrap(ui, |ui| for (n, ids) in groups() { if chip(ui, n, false) { for k in ids { s.paint_key(k); } } });
        }
        _ => {
            h3(ui, "Запис");
            if s.paint.is_some() {
                if s.writing(Dev::Kb) { ui.disable(); }
                wrap(ui, |ui| { if btn(ui, "Записати кольори", Kind::Main, false) { s.save_paint(); } if btn(ui, "Скасувати", Kind::Plain, false) { s.paint = None; } });
            } else { note(ui, "Змін немає. Після запису ввімкнеться ефект «Свої кольори»."); }
        }
    });
}

fn keys_tab(ui: &mut Ui, s: &mut State) {
    let id = match s.selected { Some(Hit::Key(k)) => Some(k), _ => None };
    let code = id.map(|i| s.code(i));
    let saved = s.kb.as_ref().unwrap().macros.clone().unwrap_or_default();
    cols(ui, if id.is_some() { &[1.0, 1.0, 1.35] } else { &[1.0, 2.0] }, |ui, i| match (i, id, code) {
        (0, ..) => {
            if let Some(l) = segments(ui, "Шар", &[(0, "Звичайний".into()), (1, "Разом із Fn".into())], s.layer) { s.layer = l; }
            if let (Some(id), Some(code)) = (id, code) {
                Frame::new().fill(pal().inset).corner_radius(12).inner_margin(Margin::symmetric(13, 11)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    words(ui, &KEYS.iter().find(|k| k.id == id).map_or(String::new(), |k| k.legend.replace('\n', " ")), semi(18.0), pal().ink);
                    text(ui, &action_title(code, &saved));
                    wrap(ui, |ui| {
                        let f = factory(s.layer, id);
                        if code != f && btn(ui, "Як із заводу", Kind::Plain, false) { s.set_key(id, f); }
                        if code != 0 && btn(ui, "Вимкнути", Kind::Plain, false) { s.set_key(id, 0); }
                    });
                });
            } else { note(ui, "Вибери клавішу на сцені."); }
            let n = s.keys[0].len() + s.keys[1].len();
            if n > 0 {
                if s.writing(Dev::Kb) { ui.disable(); }
                wrap(ui, |ui| { if btn(ui, &format!("Записати ({n})"), Kind::Main, false) { s.save_keys(); } if btn(ui, "Скасувати", Kind::Plain, false) { s.keys = Default::default(); } });
            }
        }
        (1, Some(id), Some(code)) => {
            h3(ui, "Клавіша або сполучення");
            let plain = code >> 24 == 0;
            let mods = if plain { code >> 16 & 255 } else { 0 };
            let usage = if plain { let u = (code >> 8) as u8; if u != 0 { u } else { code as u8 } } else { 0 };
            wrap(ui, |ui| for (n, m) in MODS.iter().enumerate() { if chip(ui, m, mods >> n & 1 == 1) { s.set_key(id, (mods ^ 1 << n) << 16 | usage as u32); } });
            text(ui, "Клавіша");
            let mut u = usage;
            ComboBox::from_id_salt("usage").width(ui.available_width() - 8.0).selected_text(if usage == 0 { "без клавіші".into() } else { usage_name(usage) }).show_ui(ui, |ui| {
                ui.selectable_value(&mut u, 0, "без клавіші");
                for (v, t) in BASIC.iter() { ui.selectable_value(&mut u, *v, t); }
            });
            if u != usage { s.set_key(id, mods << 16 | u as u32); }
            for (mode, t) in [(1, "Макроси, один раз"), (2, "Поки тримаю")] {
                if saved.is_empty() { break; }
                h4(ui, t);
                wrap(ui, |ui| for (n, m) in saved.iter().enumerate() { ui.push_id((mode, n), |ui| { let c = macro_code(n, mode); if chip(ui, &title(m, n), c == code) { s.set_key(id, c); } }); });
            }
        }
        (2, Some(id), Some(code)) => if let Some(c) = choose(ui, ACTIONS, code) { s.set_key(id, c); },
        _ => {}
    });
}
fn title(m: &Macro, i: usize) -> String { if m.name.is_empty() { format!("Макрос {}", i + 1) } else { m.name.clone() } }

fn macro_tab(ui: &mut Ui, s: &mut State) {
    let k = s.kb.as_ref().unwrap();
    let Some(saved) = k.macros.clone() else { return note(ui, "У клавіатурі макроси, яких цей редактор не розуміє. Щоб їх не зіпсувати, редагування вимкнено.") };
    // Призначення посилаються на номер макросу, тож видаляємо лише останній.
    let last = s.macros.len().wrapping_sub(1);
    let used = k.layers.iter().flatten().chain(s.keys.iter().flat_map(|l| l.values())).any(|c| c >> 24 == 3 && (c & 255) as usize == last);
    cols(ui, &[1.0, 1.7], |ui, i| if i == 0 {
        h3(ui, "Макроси");
        wrap(ui, |ui| {
            for n in 0..s.macros.len() { let t = title(&s.macros[n], n); if ui.push_id(n, |ui| chip(ui, &t, n == s.cur)).inner { s.stop_rec(); s.cur = n; } }
            if btn(ui, "Новий", Kind::Plain, false) { s.stop_rec(); s.macros.push(Macro { name: format!("Макрос {}", s.macros.len() + 1), steps: vec![] }); s.cur = s.macros.len() - 1; }
        });
        if !s.macros.is_empty() { ui.add_enabled_ui(!used, |ui| if btn(ui, "Видалити останній", Kind::Plain, false) { s.stop_rec(); s.macros.pop(); s.cur = s.cur.min(s.macros.len().saturating_sub(1)); }); }
        if used { note(ui, "Останній макрос призначений на клавішу, тож його не видалити."); }
        if s.dirty_macros() { ui.add_enabled_ui(!s.writing(Dev::Kb), |ui| wrap(ui, |ui| { if btn(ui, "Записати макроси", Kind::Main, false) { s.save_macros(); } if btn(ui, "Скасувати", Kind::Plain, false) { s.stop_rec(); s.macros = saved.clone(); s.cur = 0; } })); }
        note(ui, "На клавішу макрос ставиться у вкладці «Призначення».");
    } else if s.cur < s.macros.len() {
        text(ui, "Назва");
        let w = ui.available_width().min(320.0);
        ui.add(TextEdit::singleline(&mut s.macros[s.cur].name).char_limit(15).desired_width(w).margin(Margin::symmetric(10, 7)));
        wrap(ui, |ui| {
            let on = s.rec.is_some();
            if btn(ui, if on { "Зупинити запис" } else { "Записати натискання" }, if on { Kind::Danger } else { Kind::Main }, false) { if on { s.stop_rec(); } else { s.start_rec(); } ui.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }); }
            if !s.macros[s.cur].steps.is_empty() && btn(ui, "Паузи по 20 мс", Kind::Plain, false) { for x in &mut s.macros[s.cur].steps { x.delay = 20; } }
        });
        let steps = &s.macros[s.cur].steps;
        if steps.is_empty() { return note(ui, if s.rec.is_some() { "Натискай клавіші, я слухаю." } else { "Порожньо." }); }
        wrap(ui, |ui| for x in steps { Frame::new().fill(pal().inset).corner_radius(8).inner_margin(Margin::symmetric(9, 4)).show(ui, |ui| { ui.set_opacity(if x.down { 1.0 } else { 0.72 }); text(ui, &format!("{} {}", if x.down { "↓" } else { "↑" }, usage_name(x.key))); note(ui, &format!("{} мс", x.delay)); }); });
    });
}

fn more_tab(ui: &mut Ui, s: &mut State) {
    let l = s.kb.as_ref().unwrap().light.clone();
    cols(ui, &[1.0, 1.0], |ui, i| if i == 0 {
        h3(ui, "Сон і відгук");
        let show = |v: f32| if v == 0.0 { "ніколи".into() } else if v < 60.0 { format!("{v} с") } else { format!("{} хв", (v / 6.0).round() / 10.0) };
        if let Act::Commit(v) = slider(ui, "Засинати через", range(0.0, 1800.0, 30.0), l.sleep.min(1800) as f32, show) { s.set_light(KeyboardLight { sleep: v as u16, ..l.clone() }); }
        if let Act::Commit(v) = slider(ui, "Антидеренчання", range(1.0, 5.0, 1.0), l.debounce as f32, |v| format!("{v} мс")) { s.set_light(KeyboardLight { debounce: v as u8, ..l.clone() }); }
        note(ui, "Менше — швидший відгук. Якщо клавіша спрацьовує двічі, додай 1–2 мс.");
    } else {
        h3(ui, "Резервна копія");
        if State::kb_backup() { text(ui, "Стан до першої зміни збережено на цьому ПК."); if careful(ui, s, "Повернути все, як було") { s.restore_kb(); } } else { text(ui, "Копія створиться сама перед першою зміною."); }
    });
}

// ── Бічна панель ──

fn side(ctx: &Context, full: Rect, id: &str, w: f32, s: &mut State, foot: Option<&dyn Fn(&mut Ui, &mut State)>, body: impl FnOnce(&mut Ui, &mut State)) {
    area(ctx, id, pos2(full.right() - 18.0 - w, full.top() + 70.0), |ui| frame(0).show(ui, |ui| {
        ui.set_width(w);
        ui.set_max_height(full.height() - 90.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().id_salt(id).max_height(full.height() - 90.0 - if foot.is_some() { 62.0 } else { 12.0 }).auto_shrink([false, true]).show(ui, |ui| Frame::new().inner_margin(20).show(ui, |ui| { ui.spacing_mut().item_spacing.y = 10.0; body(ui, s); }));
        if foot.is_none() { ui.add_space(12.0); }
        if let Some(f) = foot { Frame::new().inner_margin(Margin { left: 20, right: 20, top: 4, bottom: 16 }).show(ui, |ui| f(ui, s)); }
    }));
}

// ── Мишка ──

fn mouse(ctx: &Context, full: Rect, s: &mut State) {
    let Some(m) = s.mouse.clone() else { return missing(ctx, full, s, Dev::Mouse, "Logitech G305") };
    let sel = match s.selected { Some(Hit::Button(b)) => Some(b), _ => None };
    if let Some(d) = s.draft.clone() {
        for i in 0..6 {
            let r = callout(i, full);
            if area(ctx, &format!("call{i}"), r.min, |ui| card(ui, r.width(), r.height(), &[(MOUSE_BUTTONS[i], font(12.5), true), (&mouse_title(d.buttons[i]), semi(14.0), false)], sel == Some(i)).clicked()).inner { s.selected = if sel == Some(i) { None } else { Some(Hit::Button(i)) }; }
        }
    }
    let dirty = s.draft != s.mem;
    let foot: &dyn Fn(&mut Ui, &mut State) = if dirty {
        &|ui, s| ui.add_enabled_ui(!s.writing(Dev::Mouse), |ui| wrap(ui, |ui| { if btn(ui, if s.writing(Dev::Mouse) { "Записую…" } else { "Записати в мишку" }, Kind::Main, false) { s.save_memory(); } if btn(ui, "Скасувати", Kind::Plain, false) { s.draft = s.mem.clone(); } })).inner
    } else { &|ui, s| ui.add_enabled_ui(!s.writing(Dev::Mouse), |ui| wrap(ui, |ui| { if State::mouse_backup() && careful(ui, s, "Повернути, як було") { s.restore_mouse(); } if careful(ui, s, "Заводський профіль") { s.factory_mouse(); } })).inner };
    let show = dirty || s.mem.as_ref().is_some_and(|m| !m.factory);
    side(ctx, full, "mouse", 372.0, s, show.then_some(foot), |ui, s| {
        if let Some(e) = &s.err[Dev::Mouse as usize] { bad(ui, e); }
        if s.ghub { Frame::new().fill(pal().paper.lerp_to_gamma(pal().van, 0.16)).corner_radius(9).inner_margin(Margin::symmetric(12, 9)).show(ui, |ui| text(ui, "Працює G HUB. Він може повертати свої DPI, тож закрий його, якщо зміни не тримаються.")); }
        if let (Some(b), Some(d)) = (sel, &mut s.draft) {
            let mut done = false;
            ui.horizontal(|ui| { h2(ui, MOUSE_BUTTONS[b]); ui.with_layout(Layout::right_to_left(Align::Center), |ui| done = btn(ui, "Готово", Kind::Plain, false)); });
            if let Some(a) = choose(ui, MOUSE_ACTIONS, d.buttons[b]) { d.buttons[b] = a; }
            if done { s.selected = None; }
            return;
        }
        // Логарифмічна шкала: різниця 400/800 відчувається як 1600/3200.
        let pos = |v: u16| (v as f32 / 200.0).ln() / 60f32.ln() * 1000.0;
        let dpi = |p: f32| ((200.0 * 60f32.powf(p / 1000.0) / 50.0).round() * 50.0) as u16;
        // Крок у пікселях, а не в DPI: значення однаково округлюється до 50.
        let scale = || range(0.0, 1000.0, 1.0);
        h2(ui, "Чутливість");
        if let Act::Commit(p) = slider(ui, "Зараз", scale(), pos(m.dpi).round(), |p| format!("{} DPI", dpi(p))) { s.set_dpi(dpi(p)); }
        note(ui, "Діє, доки мишка не засне або не перемкнеться рівень.");
        let Some(d) = &mut s.draft else { return };
        ui.add_space(4.0);
        h3(ui, "Рівні в пам'яті мишки");
        let (n, mut del) = (d.levels.len(), None);
        for i in 0..n {
            Frame::new().fill(pal().paper.lerp_to_gamma(pal().inset, 0.55)).corner_radius(12).inner_margin(Margin::symmetric(12, 9)).show(ui, |ui| ui.push_id(i, |ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                if let Act::Preview(p) | Act::Commit(p) = slider(ui, &format!("Рівень {}", i + 1), scale(), pos(d.levels[i]).round(), |p| dpi(p).to_string()) { d.levels[i] = dpi(p); }
                wrap(ui, |ui| {
                    if btn(ui, "стартовий", Kind::Small, d.default == i) { d.default = i; }
                    if btn(ui, "поки тримаю", Kind::Small, d.shift == i) { d.shift = i; }
                    if n > 1 && btn(ui, "прибрати", Kind::Small, false) { del = Some(i); }
                });
            }));
        }
        if let Some(i) = del {
            d.levels.remove(i);
            let fix = |x: usize| (if x > i { x - 1 } else { x }).min(n - 2);
            (d.default, d.shift) = (fix(d.default), fix(d.shift));
        }
        if d.levels.len() < 5 && btn(ui, "Додати рівень", Kind::Plain, false) { let l = d.levels[d.levels.len() - 1]; d.levels.push((l.saturating_mul(2)).min(12000)); }
        if let Some(r) = segments(ui, "Опитування", &[125, 250, 500, 1000].map(|r| (r, format!("{r} Гц"))), d.rate) { d.rate = r; }
        note(ui, "1000 Гц точніше, 250 Гц довше тримає батарейку.");
    });
}

// ── Навушники ──

fn headset(ctx: &Context, full: Rect, s: &mut State) {
    let Some(h) = s.head.clone() else { return missing(ctx, full, s, Dev::Head, "Logitech G325") };
    side(ctx, full, "headset", 470.0, s, None, |ui, s| {
        h2(ui, &h.battery.map_or("Навушники".into(), |b| format!("Заряд {b}%{}", if h.charging { ", заряджаються" } else { "" })));
        if let Some(e) = &s.err[Dev::Head as usize] { bad(ui, e); }
        h3(ui, "Еквалайзер");
        wrap(ui, |ui| for (n, g) in &EQ_PRESETS { if chip(ui, n, s.eq == *g) && s.eq != *g { s.eq = *g; s.send_eq(); } });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let w = ui.available_width() / 10.0;
            for i in 0..10 { let f = EQ_FREQ[i]; let t = if f < 1000 { f.to_string() } else { format!("{}k", f as f32 / 1000.0) }; if let Act::Commit(v) = band(ui, w, &t, s.eq[i]) { s.eq[i] = v; s.send_eq(); } }
        });
        note(ui, if s.cfg.eq.is_some() { "Показано останнє, що надіслала ця програма." } else { "Навушники не повідомляють поточний еквалайзер. Він зміниться, щойно посунеш смугу чи вибереш пресет." });
        if h.sidetone.is_some() || h.noise_reduction.is_some() { h3(ui, "Мікрофон"); }
        if let Some(v) = h.sidetone && let Act::Commit(v) = slider(ui, "Чути себе", range(0.0, 9.0, 1.0), v as f32, |v| if v > 0.0 { v.to_string() } else { "вимкнено".into() }) { s.set_head(|h| h.sidetone = Some(v as u8), move |h| h.set_sidetone(v as u8)); }
        if let Some(v) = h.noise_reduction && let Some(v) = toggle(ui, "Приглушувати шум", v, "Для мікрофона") { s.set_head(|h| h.noise_reduction = Some(v), move |h| h.set_noise(v)); }
        if h.limiter.is_some() || h.sleep.is_some() { h3(ui, "Інше"); }
        if let Some(v) = h.limiter && let Some(v) = toggle(ui, "Обмежувач гучності", v, "") { s.set_head(|h| h.limiter = Some(v), move |h| h.set_limiter(v)); }
        if let Some(v) = h.sleep {
            let mut l = vec![0, 5, 15, 30, 60, v];
            l.sort();
            l.dedup();
            let l: Vec<_> = l.into_iter().map(|m| (m, if m > 0 { format!("{m} хв") } else { "ніколи".into() })).collect();
            if let Some(v) = segments(ui, "Вимикатися самі", &l, v) { s.set_head(|h| h.sleep = Some(v), move |h| h.set_sleep(v)); }
        }
    });
}

// ── Автоматика ──

fn rules(ctx: &Context, full: Rect, s: &mut State) {
    side(ctx, full, "rules", 470.0, s, None, |ui, s| {
        h2(ui, "DPI для програм");
        note(ui, "Поки програма на передньому плані, мишка має свій DPI. Потім повертається попередній.");
        let (mut del, mut dirty) = (None, false);
        for (i, r) in s.cfg.rules.iter_mut().enumerate() {
            ui.push_id(i, |ui| ui.horizontal(|ui| {
                let e = ui.add(TextEdit::singleline(&mut r.exe).hint_text("game.exe").desired_width(210.0).margin(Margin::symmetric(10, 7)));
                if e.lost_focus() {
                    let mut v = r.exe.trim().rsplit(['\\', '/']).next().unwrap_or("").to_string();
                    if !v.is_empty() && !v.to_lowercase().ends_with(".exe") { v += ".exe"; }
                    r.exe = v;
                    dirty = true;
                }
                let mut d = r.dpi as f32;
                if ui.add_sized([90.0, 32.0], DragValue::new(&mut d).range(200.0..=12000.0).speed(10.0).suffix(" DPI").max_decimals(0)).changed() { r.dpi = ((d / 50.0).round() * 50.0) as u16; dirty = true; }
                if btn(ui, "Прибрати", Kind::Plain, false) { del = Some(i); }
            }));
        }
        if let Some(i) = del { s.cfg.rules.remove(i); dirty = true; }
        if btn(ui, "Додати програму", Kind::Plain, false) { s.cfg.rules.push(Rule { exe: String::new(), dpi: 800 }); dirty = true; }
        ui.add_space(6.0);
        h2(ui, "Заряд");
        if let Some(v) = toggle(ui, "Нагадувати, коли сідає", s.cfg.notify, "") { s.cfg.notify = v; dirty = true; }
        if s.cfg.notify && let Act::Commit(v) = slider(ui, "Поріг", range(5.0, 50.0, 5.0), s.cfg.low_battery as f32, |v| format!("{v}%")) { s.cfg.low_battery = v as u8; dirty = true; }
        ui.add_space(6.0);
        h2(ui, "Програма");
        if let Some(v) = toggle(ui, "Запускати з Windows", s.autostart, "Тихо, у треї") { s.set_autostart(v); }
        if let Some(t) = segments(ui, "Сцена", &[(false, "День".into()), (true, "Ніч".into())], s.cfg.theme == "night") { s.cfg.theme = if t { "night" } else { "day" }.into(); dirty = true; }
        text(ui, "Моя G305");
        wrap(ui, |ui| for (id, n, c) in MOUSE_LOOKS { if swatch(ui, n, Some(bytes(c)), 28.0, s.cfg.mouse_look == id) { s.cfg.mouse_look = id.into(); dirty = true; } });
        text(ui, "Мої G325");
        wrap(ui, |ui| for (id, n, c) in HEAD_LOOKS { if swatch(ui, n, Some(bytes(c[0])), 28.0, s.cfg.head_look == id) { s.cfg.head_look = id.into(); dirty = true; } });
        s.cfg_dirty |= dirty;
    });
}
