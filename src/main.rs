#![windows_subsystem = "windows"]
mod access;
mod caps;
mod cli;
mod data;
mod effects;
mod geom;
mod headset;
mod hid;
mod keyboard;
mod kit;
mod models;
mod mouse;
mod render;
mod scene;
mod state;
mod store;
mod sys;
mod tray;
mod ui;
mod win;

use scene::{Scene, Shot};
use std::time::Instant;

/// Знімки самої сцени без вікна: bunbun --render тека [ширина висота] [--low]
fn snapshots(dir: &str, w: u32, h: u32, low: bool) {
    let t0 = Instant::now();
    let gpu = win::Gpu::new(win::Gpu::instance(), None, low).unwrap();
    println!("{}", gpu.adapter.get_info().name);
    let (dev, queue) = (&gpu.dev, &gpu.queue);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let (mut scene, mut r) = Scene::new(dev, queue, format, gpu.low);
    let wait = || { dev.poll(wgpu::PollType::wait_indefinitely()).unwrap(); };
    wait();
    println!("старт і запікання: {} мс", t0.elapsed().as_millis());
    let tex = dev.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
    let view = tex.create_view(&Default::default());
    let shots = [("overview", Shot::Overview, [0.05, 0.12, 0.95, 0.84]), ("keyboard", Shot::Keyboard, [0.09, 0.11, 0.91, 0.54]), ("mouse", Shot::Mouse, [0.2, 0.17, 0.52, 0.86]), ("headset", Shot::Headset, [0.06, 0.16, 0.5, 0.9])];
    // Ті самі предмети з інших боків: (знімок, рискання, підйом).
    let turned = [("mouse_top", 2, 0.36, 0.68), ("mouse_side", 2, -1.21, -0.32), ("mouse_nose", 2, -2.2, -0.3), ("headset_side", 3, -1.6, 0.0), ("headset_front", 3, 0.22, -0.1), ("keyboard_side", 1, 1.0, -0.7), ("keyboard_top", 1, 0.0, 0.5)];
    for (name, i, yaw, pitch) in turned {
        (scene.shot, scene.stage, scene.night) = (shots[i].1, [0.05, 0.08, 0.95, 0.92], false);
        scene.aim(yaw, pitch);
        scene.jump();
        let mut e = dev.create_command_encoder(&Default::default());
        scene.frame(0.05, (w, h), &mut r, &mut e);
        r.present(&mut e, &view);
        queue.submit([e.finish()]);
        win::save(&gpu, &tex, &format!("{dir}/n_{name}.png"));
    }
    scene.straighten();
    for (name, shot, stage) in shots {
        for night in [false, true] {
            (scene.shot, scene.stage, scene.night) = (shot, stage, night);
            scene.jump();
            let t = Instant::now();
            for _ in 0..20 {
                let mut e = dev.create_command_encoder(&Default::default());
                scene.frame(0.05, (w, h), &mut r, &mut e);
                r.present(&mut e, &view);
                queue.submit([e.finish()]);
            }
            wait();
            println!("{name} {}: {:.1} мс/кадр", if night { "ніч" } else { "день" }, t.elapsed().as_secs_f32() * 50.0);
            win::save(&gpu, &tex, &format!("{dir}/n_{name}_{}.png", if night { "night" } else { "day" }));
        }
    }
}

/// Повідомлення, коли вікна показати не вдалося.
pub fn fatal(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    // SAFETY: обидва рядки живуть до закриття повідомлення.
    unsafe { MessageBoxW(std::ptr::null_mut(), hid::wide(text).as_ptr(), hid::wide("Bunbun").as_ptr(), MB_ICONERROR); }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let has = |x: &str| a.iter().any(|y| y == x);
    let n = |i: usize, d: u32| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
    match a.first().map(String::as_str) {
        None => tray::run(false),
        Some("--tray") => tray::run(true),
        Some("--window") => win::run(),
        Some("--render") if a.len() > 1 => snapshots(&a[1], n(2, 1632), n(3, 974), has("--low")),
        // Для розробки: сценарій клацань без вікна.
        Some("--script") if a.len() > 2 => win::script(&a[1], &a[2], (n(3, 1650), n(4, 1030)), 1.25, has("--low")),
        Some(c) => std::process::exit(cli::run(c)),
    }
}
