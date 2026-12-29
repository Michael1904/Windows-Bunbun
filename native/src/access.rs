//! Доступ до пристроїв: один за раз, навіть якщо питають і трей, і вікно, і команда в терміналі.
use crate::{headset::Headset, hid::{Res, wide}, keyboard::Keyboard, mouse::Mouse};
use std::ptr::null;
use windows_sys::Win32::{Foundation::{CloseHandle, HANDLE}, System::Threading::{CreateMutexW, INFINITE, ReleaseMutex, WaitForSingleObject}};

struct Lock(HANDLE);
impl Lock {
    fn new(name: &str) -> Self {
        // SAFETY: рядок живе до кінця виклику; покинутий іншим процесом м'ютекс теж стає нашим.
        unsafe { let h = CreateMutexW(null(), 0, wide(name).as_ptr()); WaitForSingleObject(h, INFINITE); Self(h) }
    }
}
// SAFETY: звільняємо в тому ж потоці, що й захопили: Lock не виходить за межі функцій нижче.
impl Drop for Lock { fn drop(&mut self) { unsafe { ReleaseMutex(self.0); CloseHandle(self.0); } } }

pub fn kb<T>(patience: u64, f: impl FnOnce(&mut Keyboard) -> Res<T>) -> Res<T> { let _l = Lock::new("bunbun-kb"); f(&mut Keyboard::connect(patience)?) }
pub fn mouse<T>(f: impl FnOnce(&mut Mouse) -> Res<T>) -> Res<T> { let _l = Lock::new("bunbun-mouse"); f(&mut Mouse::connect()?) }
pub fn head<T>(f: impl FnOnce(&mut Headset) -> Res<T>) -> Res<T> { let _l = Lock::new("bunbun-head"); f(&mut Headset::connect()?) }