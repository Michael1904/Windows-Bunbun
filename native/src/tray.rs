//! Фоновий процес: іконка в треї, нагадування про заряд, DPI для програм. Вікно — окремий процес, тож тут немає ні відеокарти, ні шрифтів.
use crate::{access, hid::{Error, wide}, store::{Config, Rule}, sys::{self, Signal}};
use std::{cell::RefCell, collections::HashMap, mem::zeroed, ptr::{null, null_mut}, sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, Threading::*}, UI::{Accessibility::*, Controls::{LIM_SMALL, LoadIconMetric}, HiDpi::*, Shell::*, WindowsAndMessaging::*}};

const WM_TRAY: u32 = WM_APP + 1;
const WM_NOTE: u32 = WM_APP + 2;

enum Note { Tip(String), Say { title: String, text: String, warn: bool } }
enum Task { Focus(Option<String>), Config }

/// Чи час нагадати: раз на порозі й ще раз на його половині. warned — рівень останнього нагадування.
fn warning(cfg: &Config, warned: &mut HashMap<usize, u8>, dev: usize, percent: u8, charging: bool) -> bool {
    if charging || percent > cfg.low_battery + 5 { warned.remove(&dev); return false; }
    if !cfg.notify || percent > cfg.low_battery { return false; }
    let level = if percent <= cfg.low_battery / 2 { 2 } else { 1 };
    if warned.get(&dev).is_some_and(|l| *l >= level) { return false; }
    warned.insert(dev, level);
    true
}

const NAMES: [&str; 3] = ["G305", "G325", "F75"];
const MOUSE: usize = 0;
const HEAD: usize = 1;
const KB: usize = 2;

/// Уся робота з пристроями: спить, доки не настане час перевірки чи не зміниться активне вікно.
struct Worker { cfg: Config, hwnd: isize, charge: [Option<(u8, bool)>; 3], warned: HashMap<usize, u8>, before: Option<u16>, active: Option<Rule>, want: Option<String> }
impl Worker {
    fn post(&self, n: Note) {
        let p = Box::into_raw(Box::new(n));
        // SAFETY: вікно забирає вказівник назад; якщо його вже немає, звільняємо самі.
        unsafe { if PostMessageW(self.hwnd as HWND, WM_NOTE, 0, p as LPARAM) == 0 { drop(Box::from_raw(p)); } }
    }
    fn note(&mut self, dev: usize, battery: Option<u8>, charging: bool) {
        self.charge[dev] = battery.map(|b| (b, charging));
        let tip: Vec<String> = self.charge.iter().zip(NAMES).filter_map(|(c, n)| c.map(|(p, c)| format!("{n}: {p}%{}", if c { " ⚡" } else { "" }))).collect();
        self.post(Note::Tip(if tip.is_empty() { "Bunbun".into() } else { tip.join("\n") }));
        if let Some(p) = battery && warning(&self.cfg, &mut self.warned, dev, p, charging) {
            self.post(Note::Say { title: format!("{}: лишилося {p}%", NAMES[dev]), text: if dev == MOUSE { "Час підготувати нову батарейку AA." } else { "Постав на зарядку." }.into(), warn: p <= self.cfg.low_battery / 2 });
        }
    }
    /// Сонний або вимкнений пристрій лишає останнє відоме значення.
    fn check(&mut self, with_kb: bool) {
        if let Ok(s) = access::mouse(|m| m.state()) { self.note(MOUSE, s.battery, s.charging); }
        if let Ok(s) = access::head(|h| h.state()) { self.note(HEAD, s.battery, s.charging); }
        if with_kb && let Ok(c) = access::kb(0, |k| Ok(k.charge())) && c.battery.is_some() { self.note(KB, c.battery, c.charging); }
    }
    /// DPI тимчасовий: пам'ять мишки правило не чіпає. Повертає false, якщо мишка спить і варто спробувати ще.
    fn follow(&mut self) -> bool {
        let Some(exe) = &self.want else { return true };
        let rule = self.cfg.rules.iter().find(|r| !r.exe.is_empty() && r.exe.eq_ignore_ascii_case(exe)).cloned();
        if rule == self.active { return true; }
        let before = self.before;
        let target = rule.as_ref().map(|r| r.dpi);
        match access::mouse(|m| { let was = match before { Some(d) => d, None => m.state()?.dpi }; m.set_dpi(target.unwrap_or(was))?; Ok(was) }) {
            Ok(was) => { self.before = rule.is_some().then_some(was); self.active = rule; Signal::send(sys::DPI); true }
            Err(Error::Asleep(_)) => false,
            Err(_) => true,
        }
    }
    fn run(mut self, rx: Receiver<Task>) {
        const EACH: Duration = Duration::from_secs(300);
        let (mut next, mut round, mut retry) = (Instant::now(), 0u32, None::<Instant>);
        loop {
            let at = retry.map_or(next, |r| r.min(next));
            match rx.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(Task::Focus(exe)) => { if exe.is_some() { self.want = exe; } if !self.cfg.rules.is_empty() || self.before.is_some() { retry = Some(Instant::now()); } }
                Ok(Task::Config) => {
                    let new = Config::load();
                    if (new.notify, new.low_battery) != (self.cfg.notify, self.cfg.low_battery) { self.warned.clear(); }
                    self.cfg = new;
                    retry = Some(Instant::now());
                }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {
                    if retry.is_some_and(|r| r <= Instant::now()) { retry = if self.follow() { None } else { Some(Instant::now() + Duration::from_secs(1)) }; }
                    if next <= Instant::now() {
                        // Клавіатуру питаємо рідше за її сон, щоб запити не тримали її ввімкненою.
                        self.check(round % 2 == 0);
                        round += 1;
                        next = Instant::now() + EACH;
                    }
                }
            }
        }
    }
}

struct Ui { icon: NOTIFYICONDATAW, tx: Sender<Task>, told: bool, created: u32 }
thread_local! { static UI: RefCell<Option<Ui>> = const { RefCell::new(None) }; }
fn with(f: impl FnOnce(&mut Ui)) { UI.with(|u| if let Ok(mut u) = u.try_borrow_mut() && let Some(u) = &mut *u { f(u) }) }

fn put(to: &mut [u16], s: &str) {
    let n = to.len() - 1;
    let mut i = 0;
    for c in s.encode_utf16().take(n) { to[i] = c; i += 1; }
    to[i] = 0;
}
fn say(u: &mut Ui, title: &str, text: &str, warn: Option<bool>) {
    u.icon.uFlags = NIF_INFO;
    put(&mut u.icon.szInfoTitle, title);
    put(&mut u.icon.szInfo, text);
    u.icon.dwInfoFlags = match warn { None => NIIF_NONE, Some(false) => NIIF_INFO, Some(true) => NIIF_WARNING };
    // SAFETY: структура заповнена й належить нам.
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &u.icon); }
}
fn show_icon(u: &mut Ui) { u.icon.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP; unsafe { Shell_NotifyIconW(NIM_ADD, &u.icon); } }

/// Показує вже відкрите вікно або запускає його процес.
fn reveal() {
    unsafe { AllowSetForegroundWindow(ASFW_ANY); }
    if !Signal::send(sys::SHOW) && let Ok(exe) = std::env::current_exe() { let _ = std::process::Command::new(exe).arg("--window").spawn(); }
}

fn menu(h: HWND) {
    // SAFETY: меню створюємо й знищуємо тут; без SetForegroundWindow воно не закрилося б від клацання повз.
    unsafe {
        let m = CreatePopupMenu();
        AppendMenuW(m, MF_STRING, 1, wide("Відкрити").as_ptr());
        AppendMenuW(m, MF_STRING, 2, wide("Вийти").as_ptr());
        SetMenuDefaultItem(m, 1, 0);
        let mut p = zeroed();
        GetCursorPos(&mut p);
        SetForegroundWindow(h);
        let pick = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
        PostMessageW(h, WM_NULL, 0, 0);
        DestroyMenu(m);
        match pick { 1 => reveal(), 2 => { Signal::send(sys::QUIT); DestroyWindow(h); } _ => {} }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_TRAY => match l as u32 { WM_LBUTTONUP | NIN_BALLOONUSERCLICK => reveal(), WM_RBUTTONUP => menu(h), _ => {} },
        // SAFETY: вказівник створив Worker::post саме для цього повідомлення.
        WM_NOTE => { let n = unsafe { Box::from_raw(l as *mut Note) }; with(|u| match *n {
            Note::Tip(s) => { put(&mut u.icon.szTip, &s); u.icon.uFlags = NIF_TIP; unsafe { Shell_NotifyIconW(NIM_MODIFY, &u.icon); } }
            Note::Say { title, text, warn } => say(u, &title, &text, Some(warn)),
        }) }
        WM_DESTROY => { with(|u| unsafe { Shell_NotifyIconW(NIM_DELETE, &u.icon); }); unsafe { PostQuitMessage(0) } }
        // Провідник перезапустився: іконку треба додати знову.
        _ => { with(|u| if m == u.created { show_icon(u) }); return unsafe { DefWindowProcW(h, m, w, l) }; }
    }
    0
}
unsafe extern "system" fn focus(_: HWINEVENTHOOK, _: u32, w: HWND, _: i32, _: i32, _: u32, _: u32) { with(|u| { let _ = u.tx.send(Task::Focus(sys::exe_of(w))); }); }

pub fn run(quiet: bool) {
    let (me, busy) = Signal::create(sys::TRAY);
    if busy {
        // Другий запуск показує вже відкрите вікно; тихий автозапуск нічого не чіпає.
        if !quiet { unsafe { AllowSetForegroundWindow(ASFW_ANY); } Signal::send(sys::TRAY); }
        return;
    }
    let (config, hidden) = (Signal::create(sys::CONFIG).0, Signal::create(sys::HIDDEN).0);
    // SAFETY: стандартне приховане вікно для повідомлень трея; усі рядки живуть довше за виклики.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let (inst, class) = (GetModuleHandleW(null()), wide("BunbunTray"));
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class.as_ptr(), ..zeroed() });
        let hwnd = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), inst, null());
        let mut icon: NOTIFYICONDATAW = zeroed();
        (icon.cbSize, icon.hWnd, icon.uID, icon.uCallbackMessage) = (size_of::<NOTIFYICONDATAW>() as u32, hwnd, 1, WM_TRAY);
        LoadIconMetric(inst, 1 as _, LIM_SMALL, &mut icon.hIcon);
        put(&mut icon.szTip, "Bunbun");
        let (tx, rx) = channel();
        let worker = Worker { cfg: Config::load(), hwnd: hwnd as isize, charge: [None; 3], warned: HashMap::new(), before: None, active: None, want: None };
        std::thread::spawn(move || worker.run(rx));
        let _ = tx.send(Task::Focus(sys::exe_of(GetForegroundWindow())));
        UI.with(|u| *u.borrow_mut() = Some(Ui { icon, tx, told: false, created: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) }));
        with(show_icon);
        let hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, null_mut(), Some(focus), 0, 0, WINEVENT_OUTOFCONTEXT);
        if !quiet { reveal(); }
        let handles = [me.0, config.0, hidden.0];
        'main: loop {
            match MsgWaitForMultipleObjectsEx(3, handles.as_ptr(), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE) {
                0 => reveal(),
                1 => with(|u| { let _ = u.tx.send(Task::Config); }),
                2 => with(|u| if !u.told { u.told = true; say(u, "Bunbun лишається в треї", "Щоб закрити зовсім, вибери «Вийти» в меню іконки.", None); }),
                WAIT_FAILED => break,
                _ => {
                    let mut m = zeroed();
                    while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { if m.message == WM_QUIT { break 'main; } TranslateMessage(&m); DispatchMessageW(&m); }
                }
            }
        }
        UnhookWinEvent(hook);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn warns_at_threshold_then_at_half() {
        let (c, mut w) = (Config::default(), HashMap::new());
        let said: Vec<bool> = [(50, false), (20, false), (19, false), (10, false), (9, false), (15, true), (18, false)].map(|(p, c2)| warning(&c, &mut w, 1, p, c2)).to_vec();
        assert_eq!(said, [false, true, false, true, false, false, true]);
        assert!(!warning(&Config { notify: false, ..c }, &mut HashMap::new(), 1, 5, false));
    }
    #[test]
    fn long_text_is_cut_with_zero() { let mut b = [1u16; 4]; put(&mut b, "абвгд"); assert_eq!(b[3], 0); }
}
