//! Файли програми: %APPDATA%\Bunbun.
use crate::hid::{Res, err};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

pub const KB_BACKUP: &str = "f75-backup.bin";
pub const MOUSE_BACKUP: &str = "g305-sectors.bin";

fn dir() -> PathBuf { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Bunbun") }

/// Файл з'являється одразу цілим: спершу поруч, потім перейменування.
fn put(name: &str, data: &[u8]) -> std::io::Result<()> {
    let p = dir().join(name);
    fs::create_dir_all(dir())?;
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, data)?;
    fs::rename(tmp, p)
}

/// Наявну копію не перезаписує; не вдалося зберегти — запису в пристрій не буде.
pub fn backup_once(name: &str, data: impl FnOnce() -> Res<Vec<u8>>) -> Res<()> {
    match dir().join(name).try_exists() {
        Ok(true) => Ok(()),
        Ok(false) => { let d = data()?; put(name, &d).or_else(|e| err(format!("Не вдалося зберегти копію, нічого не змінюю: {e}"))) }
        Err(e) => err(format!("Не видно теки з копіями, нічого не змінюю: {e}")),
    }
}
pub fn read_backup(name: &str) -> Option<Vec<u8>> { fs::read(dir().join(name)).ok() }
pub fn has_backup(name: &str) -> bool { dir().join(name).exists() }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule { pub exe: String, pub dpi: u16 }
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqBand { pub freq: u16, pub gain: f64, pub q: f64 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub theme: String,
    pub mouse_look: String,
    pub head_look: String,
    pub notify: bool,
    pub low_battery: u8,
    pub rules: Vec<Rule>,
    /// Навушники не віддають еквалайзер назад, тому пам'ятаємо надіслане.
    pub eq: Option<Vec<EqBand>>,
}
impl Default for Config { fn default() -> Self { Self { theme: "day".into(), mouse_look: "black".into(), head_look: "black".into(), notify: true, low_battery: 20, rules: vec![], eq: None } } }
impl Config {
    pub fn load() -> Self { fs::read_to_string(dir().join("config.json")).ok().and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()).unwrap_or_default() }
    pub fn save(&self) -> Res<()> { put("config.json", &serde_json::to_vec(self).unwrap()).or_else(|e| err(format!("Налаштування не збереглися: {e}"))) }
}
