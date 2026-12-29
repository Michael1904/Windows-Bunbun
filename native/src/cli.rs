//! Команди для термінала.
use crate::{access, hid::{self, Res}};
use serde::Serialize;

fn show<T: Serialize>(name: &str, r: Res<T>) { match r { Ok(v) => println!("{name}: {}", serde_json::to_string(&v).unwrap()), Err(e) => println!("{name}: {e}") } }

pub fn run(cmd: &str) -> i32 {
    // SAFETY: програма віконна; під'єднуємося до термінала, з якого її викликано, якщо він є.
    unsafe { windows_sys::Win32::System::Console::AttachConsole(u32::MAX); windows_sys::Win32::System::Console::SetConsoleOutputCP(65001); }
    let r = match cmd {
        "list" => { for d in hid::list(&[0x046d, 0x258a, 0x3554]) { println!("{:04x}:{:04x} {:04x}/{:04x} in={} out={} feat={}", d.vid, d.pid, d.page, d.usage, d.input, d.output, d.feature); } Ok(String::new()) }
        "status" => {
            show("Мишка", access::mouse(|m| m.state()));
            show("Пам'ять мишки", access::mouse(|m| m.memory()));
            show("Навушники", access::head(|h| h.state()));
            show("Клавіатура", access::kb(0, |k| k.light()));
            Ok(String::new())
        }
        "kb-dump" => access::kb(0, |k| Ok(format!("model {} link {}\n{}", crate::mouse::hexed(&k.model()?).to_uppercase(), k.link().name(), k.dump()?))),
        "kb-restore" => {
            println!("Якщо клавіатура спить, натисни на ній клавішу (чекаю до 9 хвилин)");
            access::kb(540_000, |k| k.restore()).map(|_| "Клавіатуру повернуто до стану перед першою зміною".into())
        }
        "mouse-dump" => access::mouse(|m| m.dump()),
        "mouse-restore" => access::mouse(|m| m.restore()).map(|_| "Пам'ять мишки повернуто до стану перед першою зміною".into()),
        "mouse-factory" => access::mouse(|m| m.factory()).map(|_| "Мишка працює за заводським профілем".into()),
        _ => {
            println!("Bunbun [status | list | kb-dump | kb-restore | mouse-dump | mouse-restore | mouse-factory]\nБез команди відкриває вікно; --tray — одразу в трей.");
            return if cmd == "help" { 0 } else { 2 };
        }
    };
    match r { Ok(s) => { if !s.is_empty() { println!("{s}"); } 0 } Err(e) => { eprintln!("{e}"); 1 } }
}