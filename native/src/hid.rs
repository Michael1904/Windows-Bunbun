//! HID у Windows: пошук колекцій, читання з очікуванням, запис.
use std::{mem::zeroed, ptr::{null, null_mut}, time::Duration};
use windows_sys::Win32::{
    Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*},
    Foundation::*,
    Storage::FileSystem::{CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadFile, WriteFile},
    System::{IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED}, Threading::{CreateEventW, ResetEvent, WaitForSingleObject}},
};

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// Пристрій не відповідає: спить, вимкнений або поза зоною.
    Asleep(String),
    Other(String),
}
impl std::fmt::Display for Error { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { let (Error::Asleep(s) | Error::Other(s)) = self; f.write_str(s) } }
pub type Res<T> = Result<T, Error>;
pub fn err<T>(s: impl Into<String>) -> Res<T> { Err(Error::Other(s.into())) }

#[derive(Debug, Clone)]
pub struct Info { pub path: String, pub vid: u16, pub pid: u16, pub page: u16, pub usage: u16, pub input: usize, pub output: usize, pub feature: usize }

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn os() -> String { std::io::Error::last_os_error().to_string() }
pub fn sleep(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }

fn open(path: &str, access: u32, flags: u32) -> HANDLE {
    // SAFETY: рядок закінчується нулем і живе до кінця виклику.
    unsafe { CreateFileW(wide(path).as_ptr(), access, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, flags, null_mut()) }
}

/// Відкритий інтерфейс. Незавершене читання переживає виклик read, тому буфер і OVERLAPPED лежать у купі.
pub struct Port { h: HANDLE, pub info: Info, ov: Box<OVERLAPPED>, buf: Box<[u8]>, pending: bool, wev: HANDLE }
// SAFETY: дескриптори Windows не прив'язані до потоку, а доступ до Port завжди монопольний (&mut).
unsafe impl Send for Port {}

impl Port {
    pub fn open(info: &Info) -> Res<Self> {
        let h = open(&info.path, GENERIC_READ | GENERIC_WRITE, FILE_FLAG_OVERLAPPED);
        if h == INVALID_HANDLE_VALUE { return err(format!("немає доступу до пристрою: {}", os())); }
        // SAFETY: h щойно відкритий; події належать цьому Port.
        unsafe {
            // Щоб накопичені події не витіснили відповідь.
            HidD_SetNumInputBuffers(h, 512);
            let mut ov: Box<OVERLAPPED> = Box::new(zeroed());
            ov.hEvent = CreateEventW(null(), 1, 0, null());
            Ok(Self { h, info: info.clone(), ov, buf: vec![0; info.input.max(1)].into(), pending: false, wev: CreateEventW(null(), 1, 0, null()) })
        }
    }

    /// Чекає один вхідний звіт; None — нічого не прийшло.
    pub fn read(&mut self, timeout: u32) -> Res<Option<Vec<u8>>> {
        // SAFETY: buf і ov не переміщуються й не звільняються, доки pending (див. Drop).
        unsafe {
            if !self.pending {
                ResetEvent(self.ov.hEvent);
                if ReadFile(self.h, self.buf.as_mut_ptr(), self.buf.len() as u32, null_mut(), &mut *self.ov) == 0 && GetLastError() != ERROR_IO_PENDING { return err(format!("пристрій від'єднався: {}", os())); }
                self.pending = true;
            }
            if WaitForSingleObject(self.ov.hEvent, timeout) != WAIT_OBJECT_0 { return Ok(None); }
            let mut n = 0;
            self.pending = false;
            if GetOverlappedResult(self.h, &*self.ov, &mut n, 0) == 0 { return err(format!("пристрій від'єднався: {}", os())); }
            Ok(Some(self.buf[..n as usize].to_vec()))
        }
    }

    pub fn drain(&mut self) -> Res<()> { while self.read(0)?.is_some() {} Ok(()) }

    pub fn write(&mut self, data: &[u8]) -> Res<()> {
        // Windows приймає лише звіт повної довжини.
        let mut buf = data.to_vec();
        buf.resize(self.info.output.max(data.len()), 0);
        // SAFETY: функція не повертається, доки система користується buf і ov.
        unsafe {
            let mut ov: OVERLAPPED = zeroed();
            ov.hEvent = self.wev;
            ResetEvent(self.wev);
            if WriteFile(self.h, buf.as_ptr(), buf.len() as u32, null_mut(), &mut ov) == 0 && GetLastError() != ERROR_IO_PENDING { return err(format!("пристрій не приймає команду: {}", os())); }
            let late = WaitForSingleObject(self.wev, 1500) != WAIT_OBJECT_0;
            if late { CancelIoEx(self.h, &ov); }
            let mut n = 0;
            if GetOverlappedResult(self.h, &ov, &mut n, 1) != 0 { return Ok(()); }
            if late { Err(Error::Asleep("пристрій не приймає команду".into())) } else { err(format!("пристрій не приймає команду: {}", os())) }
        }
    }

    pub fn set_feature(&mut self, d: &[u8]) -> Res<()> {
        // SAFETY: буфер дійсний на час синхронного виклику, драйвер лише читає його.
        if unsafe { HidD_SetFeature(self.h, d.as_ptr().cast(), d.len() as u32) } { Ok(()) } else { err(format!("команду не прийнято: {}", os())) }
    }
    pub fn get_feature(&mut self, id: u8, len: usize) -> Res<Vec<u8>> {
        let mut b = vec![0; len];
        b[0] = id;
        // SAFETY: буфер дійсний на час синхронного виклику.
        if unsafe { HidD_GetFeature(self.h, b.as_mut_ptr().cast(), len as u32) } { Ok(b) } else { err(format!("немає відповіді: {}", os())) }
    }
}
impl Drop for Port {
    fn drop(&mut self) {
        // SAFETY: спершу дочікуємося скасованого читання, лише потім віддаємо буфер.
        unsafe {
            if self.pending { CancelIoEx(self.h, &*self.ov); let mut n = 0; GetOverlappedResult(self.h, &*self.ov, &mut n, 1); }
            CloseHandle(self.h);
            CloseHandle(self.ov.hEvent);
            CloseHandle(self.wev);
        }
    }
}

pub fn list(vendors: &[u16]) -> Vec<Info> {
    let mut found = vec![];
    // SAFETY: звичайний обхід SetupAPI; буфер деталей вирівняний і має розмір, який назвала система.
    unsafe {
        let mut guid = zeroed();
        HidD_GetHidGuid(&mut guid);
        let set = SetupDiGetClassDevsW(&guid, null(), null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
        if set == INVALID_HANDLE_VALUE as isize { return found; }
        let mut d: SP_DEVICE_INTERFACE_DATA = zeroed();
        d.cbSize = size_of_val(&d) as u32;
        let mut i = 0;
        while SetupDiEnumDeviceInterfaces(set, null(), &guid, i, &mut d) != 0 {
            i += 1;
            let mut need = 0;
            SetupDiGetDeviceInterfaceDetailW(set, &d, null_mut(), 0, &mut need, null_mut());
            let mut mem = vec![0u64; (need as usize).div_ceil(8).max(1)];
            let p = mem.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            (*p).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &d, p, need, null_mut(), null_mut()) == 0 { continue; }
            let text = std::slice::from_raw_parts(mem.as_ptr().cast::<u16>().add(2), (need as usize - 4) / 2);
            let path = String::from_utf16_lossy(text.split(|c| *c == 0).next().unwrap_or(&[]));
            // Швидкий відсів за шляхом, щоб не відкривати чужі пристрої.
            let low = path.to_lowercase();
            if !vendors.iter().any(|v| low.contains(&format!("vid_{v:04x}")) || low.contains(&format!("vid&02{v:04x}"))) { continue; }
            found.extend(describe(&path));
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    found
}

fn describe(path: &str) -> Option<Info> {
    // Без прав читання-запису: клавіатури й мишки Windows тримає монопольно.
    let h = open(path, 0, 0);
    if h == INVALID_HANDLE_VALUE { return None; }
    // SAFETY: h відкритий, розібраний опис звільняємо після використання.
    unsafe {
        let mut a: HIDD_ATTRIBUTES = zeroed();
        a.Size = size_of_val(&a) as u32;
        let mut pre = zeroed();
        let mut out = None;
        if HidD_GetAttributes(h, &mut a) && HidD_GetPreparsedData(h, &mut pre) {
            let mut c: HIDP_CAPS = zeroed();
            if HidP_GetCaps(pre, &mut c) == HIDP_STATUS_SUCCESS { out = Some(Info { path: path.into(), vid: a.VendorID, pid: a.ProductID, page: c.UsagePage, usage: c.Usage, input: c.InputReportByteLength as usize, output: c.OutputReportByteLength as usize, feature: c.FeatureReportByteLength as usize }); }
            HidD_FreePreparsedData(pre);
        }
        CloseHandle(h);
        out
    }
}
