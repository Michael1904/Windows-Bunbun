//! Дрібниці Windows: сигнали між процесами, автозапуск, хто на передньому плані.
use crate::hid::{Res, err, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    System::{Diagnostics::ToolHelp::*, Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS}, Registry::*, Threading::*},
    UI::WindowsAndMessaging::GetWindowThreadProcessId,
};

/// Іменована подія: так трей, вікно й повторний запуск домовляються між собою.
pub struct Signal(pub HANDLE);
// SAFETY: дескриптор події дійсний у будь-якому потоці процесу.
unsafe impl Send for Signal {}
unsafe impl Sync for Signal {}
impl Signal {
    /// Другий елемент — true, якщо така подія вже була, тобто її тримає інший процес.
    pub fn create(name: &str) -> (Self, bool) {
        // SAFETY: рядок живе до кінця виклику.
        unsafe { let h = CreateEventW(null(), 0, 0, wide(name).as_ptr()); (Self(h), GetLastError() == ERROR_ALREADY_EXISTS) }
    }
    /// Подає сигнал, якщо його хтось чекає.
    pub fn send(name: &str) -> bool {
        // SAFETY: закриваємо лише те, що самі відкрили.
        unsafe { let h = OpenEventW(EVENT_MODIFY_STATE, 0, wide(name).as_ptr()); if h.is_null() { return false; } SetEvent(h); CloseHandle(h); true }
    }
    pub fn wait(&self) { unsafe { WaitForSingleObject(self.0, INFINITE); } }
}
impl Drop for Signal { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }

pub const TRAY: &str = "bunbun-window";
pub const SHOW: &str = "bunbun-show";
pub const QUIT: &str = "bunbun-quit";
pub const CONFIG: &str = "bunbun-config";
pub const HIDDEN: &str = "bunbun-hidden";
pub const DPI: &str = "bunbun-dpi";

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub fn autostart() -> bool {
    // SAFETY: питаємо лише, чи є значення, без буфера.
    unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("Bunbun").as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 }
}
pub fn set_autostart(on: bool) -> Res<()> {
    let exe = std::env::current_exe().map(|p| wide(&format!("\"{}\" --tray", p.display()))).unwrap_or_default();
    // SAFETY: довжина в байтах відповідає буферу разом із нулем.
    let r = unsafe { if on { RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("Bunbun").as_ptr(), REG_SZ, exe.as_ptr().cast(), exe.len() as u32 * 2) } else { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("Bunbun").as_ptr()) } };
    if r == 0 || !on && r == ERROR_FILE_NOT_FOUND { Ok(()) } else { err(format!("Автозапуск не змінився: {}", std::io::Error::from_raw_os_error(r as i32))) }
}

/// Чи працює фоновий агент G HUB.
pub fn ghub() -> bool {
    // SAFETY: звичайний обхід знімка процесів.
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if s == INVALID_HANDLE_VALUE { return false; }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of_val(&e) as u32;
        let (mut more, mut found) = (Process32FirstW(s, &mut e), false);
        while more != 0 && !found {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            found = String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case("lghub_agent.exe");
            more = Process32NextW(s, &mut e);
        }
        CloseHandle(s);
        found
    }
}

/// Файл програми, якій належить вікно.
pub fn exe_of(w: HWND) -> Option<String> {
    // SAFETY: дескриптор процесу закриваємо тут же; довжину буфера передаємо чесно.
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        if pid == 0 { return None; }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() { return None; }
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) != 0;
        CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&b[..n as usize]).rsplit('\\').next().unwrap_or("").to_string())
    }
}

/// Ноутбук працює від батареї: тоді беремо ощадну відеокарту.
pub fn on_battery() -> bool { unsafe { let mut s: SYSTEM_POWER_STATUS = std::mem::zeroed(); GetSystemPowerStatus(&mut s) != 0 && s.ACLineStatus == 0 } }
