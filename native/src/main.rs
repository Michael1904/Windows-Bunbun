mod caps;
mod data;
mod effects;
mod geom;
mod models;
mod render;
mod scene;

use scene::{Scene, Shot};
use std::time::Instant;

/// Знімки сцени без вікна: bunbun --render тека [ширина висота]
fn snapshots(dir: &str, w: u32, h: u32, power: wgpu::PowerPreference) {
    let t0 = Instant::now();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: power, ..Default::default() })).expect("відеокарта");
    println!("{}", adapter.get_info().name);
    let (dev, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_features: adapter.features() & wgpu::Features::RG11B10UFLOAT_RENDERABLE, ..Default::default() })).expect("пристрій");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let (mut scene, mut r) = Scene::new(&dev, &queue, format);
    let wait = || { dev.poll(wgpu::PollType::wait_indefinitely()).unwrap(); };
    wait();
    println!("старт і запікання: {} мс", t0.elapsed().as_millis());
    let tex = dev.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
    let view = tex.create_view(&Default::default());
    let row = (w * 4).next_multiple_of(256);
    let buf = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let shots = [("overview", Shot::Overview, [0.05, 0.12, 0.95, 0.84]), ("keyboard", Shot::Keyboard, [0.09, 0.11, 0.91, 0.54]), ("mouse", Shot::Mouse, [0.2, 0.17, 0.52, 0.86]), ("headset", Shot::Headset, [0.06, 0.16, 0.5, 0.9])];
    for (name, shot, stage) in shots {
        for night in [false, true] {
            (scene.shot, scene.stage, scene.night) = (shot, stage, night);
            scene.jump();
            let t = Instant::now();
            for i in 0..20 {
                let mut e = dev.create_command_encoder(&Default::default());
                scene.frame(0.05, (w, h), &mut r, &mut e, &view);
                if i == 19 { e.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, tex.size()); }
                queue.submit([e.finish()]);
            }
            wait();
            println!("{name} {}: {:.1} мс/кадр", if night { "ніч" } else { "день" }, t.elapsed().as_secs_f32() * 50.0);
            buf.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
            wait();
            let data: Vec<u8> = buf.get_mapped_range(..).unwrap().chunks(row as usize).flat_map(|l| l[..w as usize * 4].to_vec()).collect();
            buf.unmap();
            let file = std::fs::File::create(format!("{dir}/n_{name}_{}.png", if night { "night" } else { "day" })).unwrap();
            let mut p = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            p.set_color(png::ColorType::Rgba);
            p.write_header().unwrap().write_image_data(&data).unwrap();
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.get(1).is_some_and(|x| x == "--render") {
        let n = |i: usize, d| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
        let power = if a.iter().any(|x| x == "--low") { wgpu::PowerPreference::LowPower } else { wgpu::PowerPreference::HighPerformance };
        snapshots(&a[2], n(3, 1632), n(4, 974), power);
    }
}
