//! Власні елементи інтерфейсу. Кольори взято з набору ковпачків: небо, крем, сіро-синій, зелень, помаранчевий бус.
use egui::{epaint::{Mesh, Shadow}, *};
use std::{cell::{Cell, RefCell}, sync::Arc};

#[derive(Clone, Copy)]
pub struct Pal { pub paper: Color32, pub inset: Color32, pub ink: Color32, pub soft: Color32, pub line: Color32, pub main: Color32, pub on_main: Color32, pub pick: Color32, pub on_pick: Color32, pub van: Color32, pub bad: Color32, pub float: Color32, pub night: bool }
const fn c(h: u32) -> Color32 { Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8) }
const DAY: Pal = Pal { paper: c(0xf7f2e7), inset: c(0xebe4d4), ink: c(0x26304a), soft: c(0x5d6680), line: c(0xd8cfbc), main: c(0x47715a), on_main: c(0xffffff), pick: c(0x26304a), on_pick: c(0xf7f2e7), van: c(0xc9701f), bad: c(0xa8362b), float: c(0x26304a), night: false };
const NIGHT: Pal = Pal { paper: c(0x232c45), inset: c(0x30395a), ink: c(0xf3ede0), soft: c(0xb0b8d0), line: c(0x3d4769), main: c(0x8cc7a3), on_main: c(0x14241b), pick: c(0xf0ad68), on_pick: c(0x241a10), van: c(0xf0ad68), bad: c(0xff9c8f), float: c(0xf3ede0), night: true };

thread_local! {
    static PAL: Cell<Pal> = const { Cell::new(DAY) };
    /// Де зараз які написи: потрібно лише перевіркам, щоб клацати за назвою.
    pub static SPOTS: RefCell<Option<Vec<(String, Rect)>>> = const { RefCell::new(None) };
}
pub fn pal() -> Pal { PAL.get() }
fn spot(name: &str, r: Rect) { SPOTS.with_borrow_mut(|s| if let Some(s) = s { s.push((name.into(), r)); }); }

const SEMI: &str = "semi";
pub fn font(size: f32) -> FontId { FontId::proportional(size) }
pub fn semi(size: f32) -> FontId { FontId::new(size, FontFamily::Name(SEMI.into())) }

/// Шрифт Windows, щоб програма виглядала своєю; якщо його немає, лишається вбудований.
pub fn fonts(ctx: &Context) {
    let mut f = FontDefinitions::default();
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default()).join("Fonts");
    let base = f.families[&FontFamily::Proportional].clone();
    f.families.insert(FontFamily::Name(SEMI.into()), base);
    for (name, file, fam) in [("ui", "segoeui.ttf", FontFamily::Proportional), ("ui-semi", "seguisb.ttf", FontFamily::Name(SEMI.into()))] {
        if let Ok(d) = std::fs::read(dir.join(file)) { f.font_data.insert(name.into(), Arc::new(FontData::from_owned(d))); f.families.get_mut(&fam).unwrap().insert(0, name.into()); }
    }
    ctx.set_fonts(f);
}
pub fn theme(ctx: &Context, night: bool) {
    let p = if night { NIGHT } else { DAY };
    PAL.set(p);
    ctx.set_theme(if night { Theme::Dark } else { Theme::Light });
    ctx.global_style_mut(|s| {
        s.text_styles = [(TextStyle::Body, font(14.0)), (TextStyle::Button, font(14.0)), (TextStyle::Small, font(12.5)), (TextStyle::Heading, semi(19.0)), (TextStyle::Monospace, font(14.0))].into();
        s.interaction.selectable_labels = false;
        s.spacing.item_spacing = vec2(6.0, 6.0);
        s.spacing.button_padding = vec2(10.0, 6.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.combo_height = 300.0;
        // Власні заокруглені панелі самі показують, де край.
        s.spacing.scroll.fade.strength = 0.0;
        s.spacing.scroll.bar_outer_margin = 5.0;
        let v = &mut s.visuals;
        (v.dark_mode, v.override_text_color) = (night, Some(p.ink));
        (v.window_fill, v.panel_fill, v.extreme_bg_color, v.faint_bg_color) = (p.paper, p.paper, p.inset, p.inset);
        v.text_edit_bg_color = Some(p.inset);
        v.selection = style::Selection { bg_fill: p.pick, stroke: Stroke::new(1.0, p.on_pick), ..v.selection };
        (v.window_stroke, v.window_shadow, v.popup_shadow) = (Stroke::new(1.0, p.line), shadow(), shadow());
        (v.window_corner_radius, v.menu_corner_radius) = (12.into(), 12.into());
        let w = &mut v.widgets;
        for (x, fill, line) in [(&mut w.noninteractive, p.paper, Stroke::NONE), (&mut w.inactive, p.inset, Stroke::NONE), (&mut w.hovered, tilt(p.inset), Stroke::NONE), (&mut w.active, tilt(p.inset), Stroke::new(2.0, p.van)), (&mut w.open, p.inset, Stroke::NONE)] {
            (x.bg_fill, x.weak_bg_fill, x.bg_stroke, x.fg_stroke, x.corner_radius, x.expansion) = (fill, fill, line, Stroke::new(1.0, p.ink), 9.into(), 0.0);
        }
    });
}
fn shadow() -> Shadow { Shadow { offset: [0, 8], blur: 28, spread: 0, color: if pal().night { Color32::from_black_alpha(90) } else { Color32::from_rgba_unmultiplied(0x26, 0x30, 0x4a, 38) } } }
fn mix(a: Color32, b: Color32, t: f32) -> Color32 { a.lerp_to_gamma(b, t) }
fn tilt(x: Color32) -> Color32 { mix(x, pal().ink, 0.08) }

pub fn frame(pad: i8) -> Frame { Frame::new().fill(pal().paper).corner_radius(18).inner_margin(pad).shadow(shadow()) }

// ── Текст ──

pub fn words(ui: &mut Ui, s: &str, f: FontId, col: Color32) -> Response { ui.add(Label::new(RichText::new(s).font(f).color(col)).wrap()) }
pub fn h2(ui: &mut Ui, s: &str) { words(ui, s, semi(19.0), pal().ink); }
pub fn h3(ui: &mut Ui, s: &str) { words(ui, s, semi(15.0), pal().ink); }
pub fn h4(ui: &mut Ui, s: &str) { words(ui, s, semi(13.0), pal().soft); }
pub fn text(ui: &mut Ui, s: &str) { words(ui, s, font(14.0), pal().ink); }
pub fn note(ui: &mut Ui, s: &str) { words(ui, s, font(12.5), pal().soft); }
pub fn bad(ui: &mut Ui, s: &str) { words(ui, s, font(12.5), pal().bad); }
fn head(ui: &mut Ui, label: &str, value: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, label, font(14.0), pal().ink);
    ui.painter().text(r.right_center(), Align2::RIGHT_CENTER, value, semi(14.0), pal().ink);
}

// ── Кнопки ──

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Chip, Main, Plain, Danger, Ghost, Small }

fn ring(ui: &Ui, r: &Response, rect: Rect, round: f32) { if r.has_focus() { ui.painter().rect_stroke(rect.expand(3.0), round + 3.0, Stroke::new(2.5, pal().van), StrokeKind::Middle); } }

pub fn btn(ui: &mut Ui, s: &str, kind: Kind, on: bool) -> bool {
    let p = pal();
    let (f, pad) = match kind { Kind::Main | Kind::Danger => (semi(14.0), vec2(16.0, 7.0)), Kind::Ghost => (semi(14.0), vec2(14.0, 7.0)), Kind::Small => (font(12.5), vec2(9.0, 3.5)), _ => (font(14.0), vec2(12.0, 6.0)) };
    let (fill, ink) = match kind { _ if on => (p.pick, p.on_pick), Kind::Main => (p.main, p.on_main), Kind::Danger => (p.bad, p.paper), Kind::Plain | Kind::Ghost => (Color32::TRANSPARENT, p.ink), _ => (p.inset, p.ink) };
    let g = ui.painter().layout_no_wrap(s.into(), f, ink);
    let (r, re) = ui.allocate_exact_size(g.size() + pad * 2.0, Sense::click());
    if ui.is_rect_visible(r) {
        let hot = re.hovered() && !on;
        let fill = if !hot { fill } else if fill == Color32::TRANSPARENT { p.inset } else { mix(fill, p.ink, 0.1) };
        let r2 = if re.is_pointer_button_down_on() { r.translate(vec2(0.0, 1.0)) } else { r };
        ui.painter().rect(r2, 9.0, fill, if kind == Kind::Plain && !on { Stroke::new(1.5, p.line) } else { Stroke::NONE }, StrokeKind::Inside);
        ui.painter().galley(r2.center() - g.size() / 2.0, g, ink);
        ring(ui, &re, r, 9.0);
    }
    if ui.is_enabled() { spot(s, r); }
    re.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
pub fn chip(ui: &mut Ui, s: &str, on: bool) -> bool { btn(ui, s, Kind::Chip, on) }

/// Картка ефекту: клавіатура в мініатюрі й назва під нею. keys — прямокутники клавіш у частках картинки та їхні кольори.
pub fn tile(ui: &mut Ui, name: &str, w: f32, on: bool, keys: impl Iterator<Item = (Rect, Color32)>) -> bool {
    let p = pal();
    let pic = vec2(w - 8.0, (w - 8.0) * 0.4);
    let (r, re) = ui.allocate_exact_size(vec2(w, pic.y + 28.0), Sense::click());
    if ui.is_rect_visible(r) {
        ui.painter().rect_filled(r, 10.0, if on { p.pick } else if re.hovered() { tilt(p.inset) } else { p.inset });
        let b = Rect::from_min_size(r.min + vec2(4.0, 4.0), pic);
        ui.painter().rect_filled(b, 6.0, c(0x10131b));
        let b = b.shrink2(vec2(4.0, 3.5));
        let at = |k: Rect| Rect::from_min_max(b.min + k.min.to_vec2() * b.size(), b.min + k.max.to_vec2() * b.size());
        // Одна сітка на всю картинку: сотні клавіш малюються одним викликом.
        let mut m = Mesh::default();
        let keys: Vec<_> = keys.collect();
        for (k, col) in &keys { m.add_colored_rect(at(*k).expand(1.0), mix(c(0x10131b), *col, 0.45)); }
        for (k, col) in &keys { m.add_colored_rect(at(*k).shrink(0.4), mix(*col, Color32::WHITE, 0.12)); }
        ui.painter().add(m);
        let ink = if on { p.on_pick } else { p.ink };
        let g = ui.painter().layout_no_wrap(name.into(), if on { semi(12.0) } else { font(12.0) }, ink);
        ui.painter().galley(pos2(r.center().x - g.size().x / 2.0, r.bottom() - 12.5 - g.size().y / 2.0), g, ink);
        ring(ui, &re, r, 10.0);
    }
    if ui.is_enabled() { spot(name, r); }
    re.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Перемикач із кількох варіантів; повертає вибраний.
pub fn segments<T: PartialEq + Copy>(ui: &mut Ui, label: &str, list: &[(T, String)], now: T) -> Option<T> {
    if !label.is_empty() { text(ui, label); }
    let mut out = None;
    Frame::new().fill(pal().inset).corner_radius(10).inner_margin(3).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        ui.horizontal_wrapped(|ui| for (v, t) in list { if btn(ui, t, Kind::Small, *v == now) && *v != now { out = Some(*v); } });
    });
    out
}

pub fn toggle(ui: &mut Ui, label: &str, on: bool, hint: &str) -> Option<bool> {
    let p = pal();
    let g = ui.painter().layout(label.into(), font(14.0), p.ink, ui.available_width() - 51.0);
    let h = if hint.is_empty() { None } else { Some(ui.painter().layout(hint.into(), font(12.5), p.soft, ui.available_width() - 51.0)) };
    let tall = g.size().y + h.as_ref().map_or(0.0, |h| h.size().y);
    let (r, re) = ui.allocate_exact_size(vec2(ui.available_width(), tall.max(23.0)), Sense::click());
    let t = ui.ctx().animate_bool_with_time(re.id, on, 0.15);
    let k = Rect::from_min_size(pos2(r.left(), r.center().y - 11.5), vec2(40.0, 23.0));
    ui.painter().rect_filled(k, 11.5, mix(p.line, p.main, t));
    ui.painter().rect_filled(Rect::from_min_size(k.min + vec2(3.0 + 17.0 * t, 3.0), vec2(17.0, 17.0)), 6.0, Color32::WHITE);
    let y = r.center().y - tall / 2.0;
    let gh = g.size().y;
    ui.painter().galley(pos2(r.left() + 51.0, y), g, p.ink);
    if let Some(h) = h { ui.painter().galley(pos2(r.left() + 51.0, y + gh), h, p.soft); }
    ring(ui, &re, k, 11.5);
    spot(label, k);
    re.on_hover_cursor(CursorIcon::PointingHand).clicked().then_some(!on)
}

// ── Повзунки ──

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act<T> { None, Preview(T), Commit(T) }

pub struct Range { pub lo: f32, pub hi: f32, pub step: f32 }
pub const fn range(lo: f32, hi: f32, step: f32) -> Range { Range { lo, hi, step } }
impl Range { fn snap(&self, v: f32) -> f32 { (((v - self.lo) / self.step).round() * self.step + self.lo).clamp(self.lo, self.hi) } }

/// Спільна поведінка: під час руху Preview, на відпусканні чи зі стрілок — Commit.
fn drag(ui: &mut Ui, re: &Response, at: impl Fn(Pos2) -> f32, g: &Range, now: f32) -> (f32, Act<f32>) {
    let held: Option<f32> = ui.data(|d| d.get_temp(re.id));
    let mut act = Act::None;
    if re.is_pointer_button_down_on() && let Some(p) = re.interact_pointer_pos() {
        let v = g.snap(at(p));
        ui.data_mut(|d| d.insert_temp(re.id, v));
        if held != Some(v) { act = Act::Preview(v); }
        return (v, act);
    }
    if let Some(v) = held { ui.data_mut(|d| d.remove_temp::<f32>(re.id)); if v != now { act = Act::Commit(v); } return (v, act); }
    if re.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(re.id, EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
        let k = ui.input(|i| (i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowUp)) as i32 - (i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowDown)) as i32);
        let v = g.snap(now + k as f32 * g.step);
        if k != 0 && v != now { return (v, Act::Commit(v)); }
    }
    (now, act)
}
fn thumb(ui: &Ui, at: Pos2, re: &Response) { let r = Rect::from_center_size(at, vec2(18.0, 18.0)); ui.painter().rect(r, 6.0, pal().paper, Stroke::new(2.5, pal().main), StrokeKind::Inside); ring(ui, re, r, 6.0); }

pub fn slider(ui: &mut Ui, label: &str, g: Range, now: f32, show: impl Fn(f32) -> String) -> Act<f32> {
    let head_at = ui.next_widget_position();
    let w = ui.available_width();
    ui.add_space(22.0);
    let (r, re) = ui.allocate_exact_size(vec2(w, 22.0), Sense::click_and_drag());
    let (a, b) = (r.left() + 9.0, r.right() - 9.0);
    let (v, act) = drag(ui, &re, |p| g.lo + (p.x - a) / (b - a) * (g.hi - g.lo), &g, now);
    let mut h = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(head_at, vec2(w, 20.0))));
    head(&mut h, label, &show(v));
    let (x, y) = (a + (v.clamp(g.lo, g.hi) - g.lo) / (g.hi - g.lo) * (b - a), r.center().y);
    let line = |x0, x1| Rect::from_min_max(pos2(x0, y - 3.0), pos2(x1, y + 3.0));
    ui.painter().rect_filled(line(r.left(), r.right()), 3.0, pal().line);
    ui.painter().rect_filled(line(r.left(), x), 3.0, pal().main);
    thumb(ui, pos2(x, y), &re);
    spot(label, Rect::from_min_max(pos2(a, r.top()), pos2(b, r.bottom())));
    re.on_hover_cursor(CursorIcon::PointingHand);
    act
}
/// Вертикальна смуга еквалайзера.
pub fn band(ui: &mut Ui, w: f32, label: &str, now: f32) -> Act<f32> {
    let g = range(-6.0, 6.0, 0.5);
    let (all, _) = ui.allocate_exact_size(vec2(w, 176.0), Sense::hover());
    let r = Rect::from_center_size(all.center(), vec2(24.0, 132.0));
    let re = ui.interact(r, ui.scope_id().with(("eq", label)), Sense::click_and_drag());
    let (a, b) = (r.bottom() - 9.0, r.top() + 9.0);
    let (v, act) = drag(ui, &re, |p| g.lo + (p.y - a) / (b - a) * 12.0, &g, now);
    let (x, y) = (r.center().x, a + (v + 6.0) / 12.0 * (b - a));
    let mid = (a + b) / 2.0;
    ui.painter().rect_filled(Rect::from_min_max(pos2(x - 3.0, r.top()), pos2(x + 3.0, r.bottom())), 3.0, pal().line);
    ui.painter().rect_filled(Rect::from_min_max(pos2(x - 3.0, y.min(mid)), pos2(x + 3.0, y.max(mid))), 0.0, pal().main);
    thumb(ui, pos2(x, y), &re);
    let s = if v > 0.0 { format!("+{v}") } else { format!("{v}") };
    ui.painter().text(all.center_top(), Align2::CENTER_TOP, s, semi(12.0), pal().ink);
    ui.painter().text(all.center_bottom(), Align2::CENTER_BOTTOM, label, font(12.0), pal().soft);
    spot(&format!("eq{label}"), Rect::from_min_max(pos2(r.left(), b), pos2(r.right(), a)));
    re.on_hover_cursor(CursorIcon::PointingHand);
    act
}

// ── Кольори ──

/// Кружечок кольору; None — різнобарвний.
pub fn swatch(ui: &mut Ui, name: &str, col: Option<[u8; 3]>, size: f32, on: bool) -> bool {
    let (r, re) = ui.allocate_exact_size(Vec2::splat(size + 4.0), Sense::click());
    let (o, rad) = (r.center(), size / 2.0 - if on { 2.0 } else { 0.0 });
    if let Some([a, b, c]) = col { ui.painter().circle(o, rad, Color32::from_rgb(a, b, c), Stroke::new(1.0, mix(pal().line, pal().ink, 0.2))); } else {
        let mut m = Mesh::default();
        m.colored_vertex(o, Color32::from_gray(235));
        for i in 0..=36 { let a = i as f32 / 36.0; m.colored_vertex(o + Vec2::angled(a * std::f32::consts::TAU) * rad, ecolor::Hsva::new(a, 0.95, 1.0, 1.0).into()); if i > 0 { m.add_triangle(0, i, i + 1); } }
        ui.painter().add(m);
    }
    if on || re.has_focus() { ui.painter().circle_stroke(o, size / 2.0 + 0.8, Stroke::new(2.4, if on { pal().ink } else { pal().van })); }
    spot(name, r);
    re.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(name).clicked()
}
/// Довільний колір: поки курсор затиснутий, лише показуємо.
pub fn color(ui: &mut Ui, salt: &str, now: [u8; 3]) -> Act<[u8; 3]> {
    let id = ui.scope_id().with(salt);
    let mut c = ui.data(|d| d.get_temp(id)).unwrap_or(now);
    let moved = ui.push_id(salt, |ui| { ui.spacing_mut().interact_size = vec2(46.0, 30.0); ui.color_edit_button_srgb(&mut c).changed() }).inner;
    if moved { ui.data_mut(|d| d.insert_temp(id, c)); }
    if c == now { return Act::None; }
    if ui.input(|i| i.pointer.any_down()) { return if moved { Act::Preview(c) } else { Act::None }; }
    ui.data_mut(|d| d.remove_temp::<[u8; 3]>(id));
    Act::Commit(c)
}

// ── Компонування ──

/// Колонки з вагами, кожна росте вниз сама.
pub fn cols(ui: &mut Ui, weights: &[f32], mut f: impl FnMut(&mut Ui, usize)) {
    const GAP: f32 = 34.0;
    let (r, sum) = (ui.available_rect_before_wrap(), weights.iter().sum::<f32>());
    let unit = (r.width() - GAP * (weights.len() - 1) as f32) / sum;
    let (mut x, mut low) = (r.left(), r.top());
    for (i, w) in weights.iter().enumerate() {
        let mut c = ui.new_child(UiBuilder::new().id_salt(("col", i)).max_rect(Rect::from_min_size(pos2(x, r.top()), vec2(unit * w, r.height()))).layout(Layout::top_down(Align::Min)));
        c.spacing_mut().item_spacing.y = 9.0;
        f(&mut c, i);
        low = low.max(c.min_rect().bottom());
        x += unit * w + GAP;
    }
    ui.allocate_rect(Rect::from_min_max(r.min, pos2(r.right(), low)), Sense::hover());
}
pub fn wrap(ui: &mut Ui, f: impl FnOnce(&mut Ui)) { ui.horizontal_wrapped(f); }

/// Плашка заряду у верхньому рядку.
pub fn battery(ui: &mut Ui, name: &str, value: &str, percent: Option<u8>, low: bool, off: bool, charging: bool, hint: &str) -> bool {
    let p = pal();
    let ink = if off { p.soft } else { p.ink };
    let (a, b) = (ui.painter().layout_no_wrap(name.into(), semi(14.0), ink), ui.painter().layout_no_wrap(value.into(), if low { semi(14.0) } else { font(14.0) }, if low { p.bad } else { ink }));
    let bolt = if charging { 13.0 } else { 0.0 };
    let (r, re) = ui.allocate_exact_size(vec2(13.0 + a.size().x + 8.0 + 27.0 + 8.0 + b.size().x + bolt + 13.0, 38.0), Sense::click());
    let q = ui.painter();
    q.add(shadow().as_shape(r, 13));
    q.rect_filled(r, 13.0, if re.hovered() { tilt(p.paper) } else { p.paper });
    let (mut x, y) = (r.left() + 13.0, r.center().y);
    let (aw, bw) = (a.size().x, b.size().x);
    q.galley(pos2(x, y - a.size().y / 2.0), a, ink);
    x += aw + 8.0;
    let cell = Rect::from_min_size(pos2(x, y - 6.0), vec2(25.0, 12.0));
    q.rect_stroke(cell, 4.0, Stroke::new(1.5, ink), StrokeKind::Inside);
    q.rect_filled(Rect::from_min_size(pos2(cell.right() + 0.5, y - 2.0), vec2(2.0, 4.0)), 1.0, ink);
    let k = cell.shrink(3.0);
    if let Some(v) = percent { q.rect_filled(Rect::from_min_size(k.min, vec2(k.width() * v as f32 / 100.0, k.height())), 1.5, if low { p.bad } else { p.main }); }
    x += 35.0;
    q.galley(pos2(x, y - b.size().y / 2.0), b, ink);
    if charging { x += bw + 4.0; let t = |a: f32, b: f32| pos2(x + a, y + b); for s in [vec![t(5.0, -7.0), t(0.0, 1.5), t(4.5, 1.5)], vec![t(3.5, 7.0), t(8.5, -1.5), t(4.0, -1.5)]] { q.add(Shape::convex_polygon(s, p.van, Stroke::NONE)); } }
    ring(ui, &re, r, 13.0);
    spot(&format!("заряд {name}"), r);
    re.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(hint).clicked()
}
/// Картка-кнопка: дрібний рядок, жирний рядок або заголовок із поясненнями.
pub fn card(ui: &mut Ui, w: f32, h: f32, lines: &[(&str, FontId, bool)], on: bool) -> Response {
    let p = pal();
    let (r, re) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    ui.painter().add(shadow().as_shape(r, 13));
    ui.painter().rect_filled(r, 13.0, if on { p.pick } else if re.hovered() { tilt(p.paper) } else { p.paper });
    let gs: Vec<_> = lines.iter().map(|(s, f, soft)| { let c = if on { p.on_pick } else if *soft { p.soft } else { p.ink }; (ui.painter().layout(s.to_string(), f.clone(), c, w - 28.0), c) }).collect();
    let mut y = r.center().y - gs.iter().map(|g| g.0.size().y).sum::<f32>() / 2.0;
    for (g, c) in gs { let s = g.size().y; ui.painter().galley(pos2(r.left() + 14.0, y), g, c); y += s; }
    ring(ui, &re, r, 13.0);
    spot(lines[0].0, r);
    re.on_hover_cursor(CursorIcon::PointingHand)
}
