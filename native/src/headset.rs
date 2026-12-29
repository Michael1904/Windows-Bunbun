//! Logitech G325 LIGHTSPEED (046d:0b21), протокол Centurion: кадри 50 23, навушники — за «мостом» донгла.
//! Формат перевірено спільнотою HeadsetControl на справжніх G325.
use crate::{hid::{self, Error, Info, Port, Res, err}, store::EqBand};
use serde::Serialize;
use std::{collections::HashMap, time::{Duration, Instant}};

const SW: u8 = 0x01;
const BATTERY: u16 = 0x0104;
const SLEEP: u16 = 0x0108;
const EQ: u16 = 0x020d;
const NOISE: u16 = 0x0602;
const SIDETONE: u16 = 0x0604;
const LIMITER: u16 = 0x060d;

/// None у полі — навушники цього не повідомили.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadsetState { pub battery: Option<u8>, pub charging: bool, pub sidetone: Option<u8>, pub sleep: Option<u8>, pub noise_reduction: Option<bool>, pub limiter: Option<bool> }

pub struct Headset { port: Port, features: HashMap<u16, u8>, bridge: u8 }

fn off() -> Error { Error::Asleep("Навушники вимкнені або поза зоною".into()) }
fn optional<T>(r: Res<T>) -> Res<Option<T>> { match r { Ok(v) => Ok(Some(v)), Err(e @ Error::Asleep(_)) => Err(e), Err(_) => Ok(None) } }

impl Headset {
    fn find() -> Option<Info> { hid::list(&[0x046d]).into_iter().find(|d| d.pid == 0x0b21 && d.page == 0xffa0 && d.usage == 1) }
    pub fn connect() -> Res<Self> {
        let Some(i) = Self::find() else { return err("Донгл G325 не підключено") };
        Ok(Self { port: Port::open(&i)?, features: HashMap::new(), bridge: 0 })
    }

    fn send(&mut self, payload: &[u8], flags: u8) -> Res<()> {
        let mut f = [0; 64];
        f[..4].copy_from_slice(&[0x50, 0x23, payload.len() as u8 + 1, flags]);
        f[4..4 + payload.len()].copy_from_slice(payload);
        self.port.write(&f)
    }
    fn receive(&mut self, until: Instant) -> Res<Option<Vec<u8>>> {
        loop {
            let left = until.saturating_duration_since(Instant::now()).as_millis() as u32;
            if left == 0 { return Ok(None); }
            let Some(r) = self.port.read(left)? else { continue };
            if r.len() > 5 && r[0] == 0x50 && r[1] == 0x23 { let n = r[2] as usize; if n > 1 && n + 3 <= r.len() { return Ok(Some(r[4..3 + n].to_vec())); } }
        }
    }
    fn direct(&mut self, index: u8, func: u8, p: &[u8]) -> Res<Vec<u8>> {
        self.port.drain()?;
        self.send(&[&[index, func | SW], p].concat(), 0)?;
        let until = Instant::now() + Duration::from_millis(1000);
        while let Some(r) = self.receive(until)? { if r.len() >= 2 && r[0] == index && r[1] == (func | SW) { return Ok(r[2..].to_vec()); } }
        err("Донгл G325 не відповідає")
    }

    /// Запит до самих навушників крізь донгл.
    fn through(&mut self, index: u8, func: u8, p: &[u8]) -> Res<Vec<u8>> {
        if self.bridge == 0 {
            self.bridge = self.direct(0, 0, &[0x00, 0x03])?.first().copied().unwrap_or(0);
            if self.bridge == 0 { return err("Донгл G325 має незнайомий вигляд"); }
        }
        let bridge = self.bridge;
        let sub = [&[0, index, func | SW], p].concat();
        let head = [bridge, 0x10 | SW, (sub.len() >> 8 & 0x0f) as u8, sub.len() as u8];
        self.port.drain()?;
        // Перший кадр несе 56 байтів, наступні по 60.
        let (mut at, mut i) = (0, 0u8);
        while at < sub.len() {
            let n = (if i == 0 { 56 } else { 60 }).min(sub.len() - at);
            let more = (at + n < sub.len()) as u8;
            let part = &sub[at..at + n];
            self.send(&if i == 0 { [&head, part].concat() } else { part.to_vec() }, i << 1 | more)?;
            (at, i) = (at + n, i + 1);
        }
        let until = Instant::now() + Duration::from_millis(1200);
        while let Some(r) = self.receive(until)? {
            if r.len() >= 3 && r[0] == 0xff && r[1] == bridge { break; }
            if r.len() < 2 || r[0] != bridge { continue; }
            if r[1] == 0 && r.len() >= 4 { if r[3] == 0 { return Err(off()); } continue; }
            // 0x10 — повідомлення від навушників, 0x11 — лише підтвердження донгла.
            if r[1] != 0x10 || r.len() < 7 || r[4] != 0 { continue; }
            // Коротке ff 00 xx — сповіщення про зміну, а не відмова.
            if r.len() > 8 && r[5] == 0xff && r[6] == index && r[7] == (func | SW) { return err(format!("Навушники відхилили команду, код 0x{:02x}", r[8])); }
            // Функція й наш номер мають збігтися: G HUB питає те саме паралельно.
            if r[5] == index && r[6] == (func | SW) { return Ok(r[7..].to_vec()); }
        }
        let s = self.direct(bridge, 0, &[])?;
        if s.len() >= 4 && s[2] == 0 && s[3] == 0 { return Err(off()); }
        Err(Error::Asleep("Навушники не відповіли, спробуй ще раз".into()))
    }
    fn call(&mut self, id: u16, func: u8, p: &[u8]) -> Res<Vec<u8>> {
        let i = match self.features.get(&id) {
            Some(i) => *i,
            None => { let i = self.through(0, 0, &id.to_be_bytes())?.first().copied().unwrap_or(0); self.features.insert(id, i); i }
        };
        if i == 0 { err("Навушники цього не підтримують") } else { self.through(i, func, p) }
    }

    pub fn state(&mut self) -> Res<HeadsetState> {
        let b = self.call(BATTERY, 0, &[])?;
        let mut ask = |id| optional(self.call(id, 0, &[]));
        let (side, sleep, noise, limit) = (ask(SIDETONE)?, ask(SLEEP)?, ask(NOISE)?, ask(LIMITER)?);
        let first = |v: Option<Vec<u8>>| v.and_then(|v| v.first().copied());
        Ok(HeadsetState {
            battery: b.first().copied().filter(|p| *p <= 100), charging: matches!(b.get(2), Some(1 | 2)),
            sidetone: side.filter(|s| s.len() >= 4 && s[3] <= 9).map(|s| s[3]), sleep: first(sleep), noise_reduction: first(noise).map(|v| v == 1), limiter: first(limit).map(|v| v == 1),
        })
    }
    pub fn set_sidetone(&mut self, level: u8) -> Res<()> { self.call(SIDETONE, 0x10, &[0, 0xff, level.min(9)]).map(drop) }
    pub fn set_sleep(&mut self, minutes: u8) -> Res<()> { self.call(SLEEP, 0x10, &[minutes.min(90)]).map(drop) }
    pub fn set_noise(&mut self, on: bool) -> Res<()> { self.call(NOISE, 0x10, &[on as u8]).map(drop) }
    pub fn set_limiter(&mut self, on: bool) -> Res<()> { self.call(LIMITER, 0x10, &[on as u8]).map(drop) }
    pub fn set_eq(&mut self, bands: &[EqBand]) -> Res<()> { let b = encode_eq(bands)?; self.call(EQ, 0x20, &b).map(drop) }
}

/// 00 00 00, далі десять смуг: частота u16be, Q×32, (дБ×20+120) u16be.
pub fn encode_eq(bands: &[EqBand]) -> Res<Vec<u8>> {
    if bands.len() != 10 { return err("Еквалайзер має рівно 10 смуг"); }
    let mut o = vec![0, 0, 0];
    for b in bands {
        if !b.gain.is_finite() || !b.q.is_finite() { return err("Хибне значення еквалайзера"); }
        let f = b.freq.clamp(20, 20000).to_be_bytes();
        let g = ((b.gain * 20.0).round_ties_even() as i32 + 120).clamp(0, 240) as u8;
        o.extend([f[0], f[1], (b.q * 32.0).round_ties_even().clamp(1.0, 255.0) as u8, 0, g]);
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eq_bytes() {
        let bands: Vec<_> = (1..=10).map(|i| EqBand { freq: 100 * i, gain: 0.0, q: 0.688 }).collect();
        let b = encode_eq(&bands).unwrap();
        assert_eq!(b.len(), 53);
        assert_eq!(b[..13], [0, 0, 0, 0, 100, 22, 0, 120, 0, 200, 22, 0, 120]);
        assert_eq!(encode_eq(&[EqBand { freq: 20, gain: -6.0, q: 0.688 }; 10]).unwrap()[3..8], [0, 20, 22, 0, 0]);
    }
}
