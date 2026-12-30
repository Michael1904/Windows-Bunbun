//! Вікно: кадри, події, сцена. Окремий процес, тож після закриття вся його пам'ять повертається системі.
use crate::{data::key_by_usage, kit, render::Renderer, scene::{self, Scene}, state::{State, Then}, sys::{self, Signal}, ui};
use egui_wgpu::{RendererOptions, ScreenDescriptor};
use std::{sync::{Arc, mpsc::{Receiver, channel}}, time::{Duration, Instant}};
use winit::{application::ApplicationHandler, dpi::{LogicalSize, PhysicalPosition}, event::{ElementState, WindowEvent}, event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy}, keyboard::{KeyCode, PhysicalKey}, platform::windows::{Color, IconExtWindows, WindowAttributesExtWindows, WindowExtWindows}, window::{Icon, Window, WindowId}};

pub struct Gpu { pub adapter: wgpu::Adapter, pub dev: wgpu::Device, pub queue: wgpu::Queue, pub low: bool }
impl Gpu {
    pub fn instance() -> wgpu::Instance { wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..wgpu::InstanceDescriptor::new_without_display_handle() }) }
    pub fn new(instance: wgpu::Instance, surface: Option<&wgpu::Surface>, thrifty: bool) -> Result<Self, String> {
        let power_preference = if thrifty { wgpu::PowerPreference::LowPower } else { wgpu::PowerPreference::HighPerformance };
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference, compatible_surface: surface, ..Default::default() })).map_err(|e| e.to_string())?;
        let (dev, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_features: adapter.features() & wgpu::Features::RG11B10UFLOAT_RENDERABLE, memory_hints: wgpu::MemoryHints::MemoryUsage, ..Default::default() })).map_err(|e| e.to_string())?;
        let low = adapter.get_info().device_type != wgpu::DeviceType::DiscreteGpu;
        Ok(Self { adapter, dev, queue, low })
    }
}

/// Усе, що малює: спільне для вікна й перевірок без вікна.
pub struct Gui { ctx: egui::Context, gpu: Gpu, paint: egui_wgpu::Renderer, scene: Option<Box<(Scene, Renderer)>>, pub state: State, live: bool, shown: f32, size: (u32, u32) }

impl Gui {
    fn new(gpu: Gpu, format: wgpu::TextureFormat, state: State) -> Self {
        let ctx = egui::Context::default();
        kit::fonts(&ctx);
        kit::theme(&ctx, state.cfg.theme == "night");
        let paint = egui_wgpu::Renderer::new(&gpu.dev, format, RendererOptions { msaa_samples: 1, depth_stencil_format: None, dithering: false, ..Default::default() });
        Self { ctx, gpu, paint, scene: None, state, live: false, shown: 0.0, size: (0, 0) }
    }
    fn key(&mut self, code: PhysicalKey, down: bool, repeat: bool) {
        let PhysicalKey::Code(c) = code else { return };
        let Some(u) = usage(c) else { return };
        if self.state.rec.is_some() { if !repeat { self.state.record(u, down); } return; }
        if repeat { return; }
        if let (Some(k), Some(s)) = (key_by_usage(u), &mut self.scene) { if down { s.0.press(k); } else { s.0.release(k); } }
    }
    /// Малює кадр і каже, коли потрібен наступний.
    fn frame(&mut self, input: egui::RawInput, size: (u32, u32), to: &wgpu::TextureView, dt: f32) -> (egui::PlatformOutput, Duration) {
        let (state, scene) = (&mut self.state, &mut self.scene);
        let shown = self.shown;
        let mut out = self.ctx.run_ui(input, |ui| {
            ui::draw(ui, state, scene.as_mut().map(|s| &mut s.0));
            // Сцена проявляється, щойно її запечено.
            if shown < 1.0 { let b = scene::BG[(state.cfg.theme == "night") as usize].to_array().map(|v| (v * 255.0) as u8); ui.painter().rect_filled(ui.ctx().content_rect(), 0.0, egui::Color32::from_rgb(b[0], b[1], b[2]).gamma_multiply(1.0 - shown)); }
        });
        let ppp = out.pixels_per_point;
        let jobs = self.ctx.tessellate(out.shapes, ppp);
        let (dev, queue) = (&self.gpu.dev, &self.gpu.queue);
        for (id, d) in &out.textures_delta.set { for d in d { self.paint.update_texture(dev, queue, *id, d); } }
        let mut e = dev.create_command_encoder(&Default::default());
        if let Some(s) = &mut self.scene {
            let (sc, r) = &mut **s;
            self.state.sync(sc);
            let fresh = self.size != size;
            // Рух малюємо швидко, а коли все завмерло, — ще раз начисто.
            let clean = !self.live && !r.fine;
            if self.live || sc.dirty || fresh || clean { r.fine = !self.live; self.live = sc.frame(dt, size, r, &mut e); }
            self.size = size;
            r.present(&mut e, to);
            self.shown = (self.shown + dt * 3.0).min(1.0);
        }
        let desc = ScreenDescriptor { size_in_pixels: [size.0, size.1], pixels_per_point: ppp };
        let mut more = self.paint.update_buffers(dev, queue, &mut e, &jobs, &desc);
        {
            let load = if self.scene.is_some() { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) };
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })], ..Default::default() }).forget_lifetime();
            self.paint.render(&mut p, &jobs, &desc);
        }
        more.push(e.finish());
        queue.submit(more);
        for id in &out.textures_delta.free { self.paint.free_texture(id); }
        out.textures_delta.clear();
        let ask = out.viewport_output.get(&egui::ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay);
        let again = self.live || self.scene.as_ref().is_some_and(|s| s.0.dirty || !s.1.fine) || (self.scene.is_some() && self.shown < 1.0);
        (out.platform_output, if again { Duration::ZERO } else { ask })
    }
}

/// Код HID для фізичної клавіші.
fn usage(c: KeyCode) -> Option<u8> {
    use KeyCode::*;
    const LETTERS: [KeyCode; 26] = [KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ];
    const DIGITS: [KeyCode; 10] = [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0];
    const F: [KeyCode; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    let find = |l: &[KeyCode], first: u8| l.iter().position(|x| *x == c).map(|i| first + i as u8);
    find(&LETTERS, 4).or_else(|| find(&DIGITS, 0x1e)).or_else(|| find(&F, 0x3a)).or(match c {
        Enter => Some(0x28), Escape => Some(0x29), Backspace => Some(0x2a), Tab => Some(0x2b), Space => Some(0x2c), Minus => Some(0x2d), Equal => Some(0x2e), BracketLeft => Some(0x2f), BracketRight => Some(0x30), Backslash => Some(0x31),
        Semicolon => Some(0x33), Quote => Some(0x34), Backquote => Some(0x35), Comma => Some(0x36), Period => Some(0x37), Slash => Some(0x38), CapsLock => Some(0x39), PrintScreen => Some(0x46), ScrollLock => Some(0x47), Pause => Some(0x48),
        Insert => Some(0x49), Home => Some(0x4a), PageUp => Some(0x4b), Delete => Some(0x4c), End => Some(0x4d), PageDown => Some(0x4e), ArrowRight => Some(0x4f), ArrowLeft => Some(0x50), ArrowDown => Some(0x51), ArrowUp => Some(0x52),
        ContextMenu => Some(0x65), ControlLeft => Some(0xe0), ShiftLeft => Some(0xe1), AltLeft => Some(0xe2), SuperLeft => Some(0xe3), ControlRight => Some(0xe4), ShiftRight => Some(0xe5), AltRight => Some(0xe6), SuperRight => Some(0xe7),
        _ => None,
    })
}

enum Msg { Then(Then), Scene(Box<(Scene, Renderer)>), Show, Quit, Dpi }

struct Open { win: Arc<Window>, surface: wgpu::Surface<'static>, conf: wgpu::SurfaceConfiguration, input: egui_winit::State, gui: Gui, last: Instant, next: Option<Instant>, focus: bool, hidden: bool, night: Option<bool>, quit: bool }

struct App { proxy: EventLoopProxy<Msg>, open: Option<Open>, failed: Option<String> }

impl App {
    fn build(&self, el: &ActiveEventLoop) -> Result<Open, String> {
        let icon = Icon::from_resource(1, None).ok();
        let win = Arc::new(el.create_window(Window::default_attributes().with_title("Bunbun").with_visible(false).with_window_icon(icon.clone()).with_taskbar_icon(icon)).map_err(|e| e.to_string())?);
        // Масштаб екрана точно відомий лише тоді, коли вікно вже створене.
        if let Some(m) = win.current_monitor() {
            let (k, s) = (win.scale_factor(), m.size());
            // Місце для панелі завдань і заголовка.
            let fit = |w: f64, h: f64| LogicalSize::new(w.min(s.width as f64 / k - 16.0), h.min(s.height as f64 / k - 88.0));
            let _ = win.request_inner_size(fit(1320.0, 830.0));
            win.set_min_inner_size(Some(fit(1060.0, 670.0)));
            let o = win.outer_size();
            win.set_outer_position(PhysicalPosition::new(m.position().x + (s.width as i32 - o.width as i32) / 2, m.position().y + ((s.height as f64 - 48.0 * k) as i32 - o.height as i32).max(0) / 2));
        }
        let instance = Gpu::instance();
        let surface = instance.create_surface(win.clone()).map_err(|e| e.to_string())?;
        let gpu = Gpu::new(instance, Some(&surface), sys::on_battery())?;
        let s = win.inner_size();
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps.formats.iter().copied().find(|f| !f.is_srgb() && matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm)).ok_or("Відеокарта не має потрібного формату вікна")?;
        let mut conf = surface.get_default_config(&gpu.adapter, s.width.max(1), s.height.max(1)).ok_or("Відеокарта не може малювати у вікно")?;
        (conf.format, conf.present_mode, conf.desired_maximum_frame_latency) = (format, wgpu::PresentMode::AutoVsync, 1);
        conf.view_formats.clear();
        surface.configure(&gpu.dev, &conf);
        let p = self.proxy.clone();
        let state = State::new(Arc::new(move |t| { let _ = p.send_event(Msg::Then(t)); }));
        let (dev, queue, low, p) = (gpu.dev.clone(), gpu.queue.clone(), gpu.low, self.proxy.clone());
        std::thread::spawn(move || { let _ = p.send_event(Msg::Scene(Box::new(Scene::new(&dev, &queue, format, low)))); });
        let mut gui = Gui::new(gpu, format, state);
        gui.state.refresh();
        let input = egui_winit::State::new(gui.ctx.clone(), egui::ViewportId::ROOT, &win, Some(win.scale_factor() as f32), None, Some(gui.gpu.dev.limits().max_texture_dimension_2d as usize));
        Ok(Open { win, surface, conf, input, gui, last: Instant::now(), next: None, focus: true, hidden: false, night: None, quit: false })
    }
}

impl Open {
    fn draw(&mut self) {
        use wgpu::CurrentSurfaceTexture as T;
        if self.hidden || self.conf.width < 2 || self.win.is_minimized() == Some(true) { return; }
        let night = self.gui.state.cfg.theme == "night";
        if self.night != Some(night) {
            self.night = Some(night);
            let c = scene::BG[night as usize].to_array().map(|v| (v * 255.0).round() as u8);
            self.win.set_theme(Some(if night { winit::window::Theme::Dark } else { winit::window::Theme::Light }));
            self.win.set_title_background_color(Some(Color::from_rgb(c[0], c[1], c[2])));
        }
        let t = match self.surface.get_current_texture() {
            T::Success(t) | T::Suboptimal(t) => t,
            T::Timeout | T::Occluded => { self.next = Some(Instant::now() + Duration::from_millis(250)); return; }
            _ => { self.surface.configure(&self.gui.gpu.dev, &self.conf); self.next = Some(Instant::now() + Duration::from_millis(30)); return; }
        };
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        let raw = self.input.take_egui_input(&self.win);
        let (out, wait) = self.gui.frame(raw, (self.conf.width, self.conf.height), &t.texture.create_view(&Default::default()), dt);
        self.win.pre_present_notify();
        self.gui.gpu.queue.present(t);
        self.input.handle_platform_output(&self.win, out);
        // У фоні вистачає половини кадрів.
        let step = Duration::from_millis(if self.focus { 15 } else { 32 });
        self.next = now.checked_add(wait.max(step));
    }
    fn wake(&mut self) { self.next = Some(Instant::now()); }
    fn show(&mut self) {
        self.hidden = false;
        self.win.set_visible(true);
        self.win.set_minimized(false);
        self.win.focus_window();
        self.wake();
    }
    /// Можна зникати: запис завершено, нічого не втратиться.
    fn done(&self) -> bool { self.quit && !self.gui.state.busy() || self.hidden && !self.gui.state.drafts() }
}

impl ApplicationHandler<Msg> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.open.is_some() { return; }
        match self.build(el) {
            // Перший кадр малюємо до показу, щоб вікно не блимнуло білим.
            Ok(mut o) => { o.draw(); o.show(); self.open = Some(o); }
            Err(e) => { self.failed = Some(e); el.exit(); }
        }
    }
    fn user_event(&mut self, el: &ActiveEventLoop, m: Msg) {
        let Some(o) = &mut self.open else { return };
        match m {
            Msg::Then(f) => f(&mut o.gui.state),
            Msg::Scene(s) => { o.gui.scene = Some(s); o.gui.live = true; }
            Msg::Show => o.show(),
            Msg::Quit => o.quit = true,
            Msg::Dpi => o.gui.state.dpi_changed(),
        }
        if o.done() { el.exit(); }
        o.wake();
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        let Some(o) = &mut self.open else { return };
        match &ev {
            WindowEvent::RedrawRequested => return o.draw(),
            WindowEvent::CloseRequested => {
                // Хрестик ховає в трей: звідти працюють нагадування й правила.
                if o.gui.state.cfg_dirty { o.gui.state.save_cfg(); }
                o.hidden = true;
                o.win.set_visible(false);
                if o.done() { el.exit(); }
                return;
            }
            WindowEvent::Resized(s) => if s.width > 0 && s.height > 0 { (o.conf.width, o.conf.height) = (s.width, s.height); o.surface.configure(&o.gui.gpu.dev, &o.conf); o.draw(); },
            WindowEvent::Focused(f) => { o.focus = *f; if *f { o.gui.state.focused(); } else if let Some(s) = &mut o.gui.scene { s.0.release_all(); } }
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => { o.gui.key(event.physical_key, event.state == ElementState::Pressed, event.repeat); if o.gui.state.rec.is_some() { return o.wake(); } }
            _ => {}
        }
        if o.input.on_window_event(&o.win, &ev).repaint || matches!(ev, WindowEvent::KeyboardInput { .. }) { o.wake(); }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(o) = &mut self.open else { return };
        if o.done() { return el.exit(); }
        if o.hidden || o.win.is_minimized() == Some(true) { return el.set_control_flow(ControlFlow::Wait); }
        let now = Instant::now();
        let poll = now + o.gui.state.tick();
        if o.next.is_some_and(|n| n <= now) { o.next = None; o.win.request_redraw(); }
        el.set_control_flow(ControlFlow::WaitUntil(o.next.map_or(poll, |n| n.min(poll))));
    }
}

pub fn run() {
    let (show, busy) = Signal::create(sys::SHOW);
    if busy { Signal::send(sys::SHOW); return; }
    let Ok(el) = EventLoop::<Msg>::with_user_event().build() else { return };
    for (s, m) in [(show, (|| Msg::Show) as fn() -> Msg), (Signal::create(sys::QUIT).0, || Msg::Quit), (Signal::create(sys::DPI).0, || Msg::Dpi)] {
        let p = el.create_proxy();
        std::thread::spawn(move || loop { s.wait(); if p.send_event(m()).is_err() { return; } });
    }
    let mut app = App { proxy: el.create_proxy(), open: None, failed: None };
    let r = el.run_app(&mut app);
    if let Some(e) = app.failed.or(r.err().map(|e| e.to_string())) { crate::fatal(&format!("Не вдалося відкрити вікно: {e}")); }
}

// ── Перевірка без вікна ──

/// Виконує сценарій і зберігає знімки. Рядки: wait мс | click назва | drag назва частка | at x y | key код | page/shot ім'я | expect текст.
pub fn script(file: &str, dir: &str, size: (u32, u32), scale: f32, low: bool) {
    let gpu = Gpu::new(Gpu::instance(), None, low).unwrap();
    println!("{}", gpu.adapter.get_info().name);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let (tx, rx) = channel::<Then>();
    let state = State::new(Arc::new(move |t| { let _ = tx.send(t); }));
    let scene = Scene::new(&gpu.dev, &gpu.queue, format, gpu.low);
    let mut g = Gui::new(gpu, format, state);
    (g.scene, g.shown, g.live) = (Some(Box::new(scene)), 1.0, true);
    kit::SPOTS.set(Some(vec![]));
    let tex = g.gpu.dev.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
    let view = tex.create_view(&Default::default());
    let t0 = Instant::now();
    let step = |g: &mut Gui, rx: &Receiver<Then>, ev: Vec<egui::Event>, dt: f32| {
        while let Ok(t) = rx.try_recv() { t(&mut g.state); }
        kit::SPOTS.with_borrow_mut(|s| if let Some(s) = s { s.clear(); });
        let mut raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.0 as f32, size.1 as f32) / scale)), time: Some(t0.elapsed().as_secs_f64()), events: ev, focused: true, ..Default::default() };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        g.frame(raw, size, &view, dt);
        let _ = g.gpu.dev.poll(wgpu::PollType::wait_indefinitely());
    };
    let find = |n: &str| kit::SPOTS.with_borrow(|s| s.as_ref().unwrap().iter().find(|x| x.0 == n).map(|x| x.1));
    let press = |p: egui::Pos2, pressed: bool| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    for _ in 0..40 { step(&mut g, &rx, vec![], 0.05); }
    for line in std::fs::read_to_string(file).unwrap().lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (cmd, arg) = line.split_once(' ').unwrap_or((line, ""));
        let mut ok = true;
        match cmd {
            "wait" => { let end = Instant::now() + Duration::from_millis(arg.parse().unwrap()); while Instant::now() < end { step(&mut g, &rx, vec![], 0.03); std::thread::sleep(Duration::from_millis(20)); } }
            "idle" => { let end = Instant::now() + Duration::from_secs(60); g.state.refresh(); std::thread::sleep(Duration::from_millis(100)); while Instant::now() < end && (g.state.busy() || g.state.kb.is_none() && g.state.err[0].is_none() || g.state.mem.is_none() && g.state.err[1].is_none() || g.state.head.is_none() && g.state.err[2].is_none()) { step(&mut g, &rx, vec![], 0.03); std::thread::sleep(Duration::from_millis(20)); } }
            "saved" => { let end = Instant::now() + Duration::from_secs(90); while Instant::now() < end && g.state.busy() { step(&mut g, &rx, vec![], 0.03); std::thread::sleep(Duration::from_millis(20)); } ok = !g.state.busy() && !g.state.toast.as_ref().is_some_and(|t| t.1); if let Some(t) = &g.state.toast { println!("     повідомлення: {}", t.0); } }
            "click" | "at" => {
                let p = if cmd == "at" { let (x, y) = arg.split_once(' ').unwrap(); Some(egui::pos2(x.parse::<f32>().unwrap() * size.0 as f32 / scale, y.parse::<f32>().unwrap() * size.1 as f32 / scale)) } else { find(arg).map(|r| r.center()) };
                ok = p.is_some();
                if let Some(p) = p { for ev in [vec![egui::Event::PointerMoved(p)], vec![press(p, true)], vec![press(p, false)], vec![]] { step(&mut g, &rx, ev, 0.03); } }
            }
            "drag" => {
                let (n, k) = arg.rsplit_once(' ').unwrap();
                let k: f32 = k.parse().unwrap();
                ok = find(n).is_some();
                if let Some(r) = find(n) {
                    let to = if r.width() > r.height() { egui::pos2(r.left() + r.width() * k, r.center().y) } else { egui::pos2(r.center().x, r.bottom() - r.height() * k) };
                    for ev in [vec![egui::Event::PointerMoved(r.center())], vec![press(r.center(), true)], vec![egui::Event::PointerMoved(to)], vec![], vec![press(to, false)], vec![]] { step(&mut g, &rx, ev, 0.03); }
                }
            }
            "key" => { let u: u8 = arg.parse().unwrap(); for d in [true, false] { if g.state.rec.is_some() { g.state.record(u, d); } else if let (Some(k), Some(s)) = (key_by_usage(u), &mut g.scene) { if d { s.0.press(k) } else { s.0.release(k) } } step(&mut g, &rx, vec![], 0.03); std::thread::sleep(Duration::from_millis(30)); } }
            // Обертання сцени, як мишкою: пікселі вбік і вниз; без чисел — подвійне клацання.
            "turn" => if let Some(s) = &mut g.scene { match arg.split_once(' ') { Some((x, y)) => s.0.rotate(x.parse().unwrap(), y.parse().unwrap()), None => s.0.straighten() } },
            // Лише для знімка: у налаштування не потрапляє.
            "theme" => g.state.cfg.theme = arg.into(),
            "expect" => { ok = find(arg).is_some(); }
            "print" => { let s = &g.state; println!("     підсвітка {}\n     мишка {}\n     навушники {}", s.kb.as_ref().map_or(String::new(), |k| serde_json::to_string(&k.light).unwrap()), serde_json::to_string(&s.draft).unwrap(), serde_json::to_string(&s.head).unwrap()); }
            "shot" => { for _ in 0..30 { step(&mut g, &rx, vec![], 0.05); } save(&g.gpu, &tex, &format!("{dir}/{arg}.png")); }
            _ => ok = false,
        }
        println!("{} {line}", if ok { "ok  " } else { "FAIL" });
        if !ok && cmd != "expect" { println!("     є: {}", kit::SPOTS.with_borrow(|s| s.as_ref().unwrap().iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(" | "))); }
    }
}

pub fn save(gpu: &Gpu, tex: &wgpu::Texture, path: &str) {
    let (w, h) = (tex.width(), tex.height());
    let row = (w * 4).next_multiple_of(256);
    let buf = gpu.dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut e = gpu.dev.create_command_encoder(&Default::default());
    e.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, tex.size());
    gpu.queue.submit([e.finish()]);
    buf.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
    let _ = gpu.dev.poll(wgpu::PollType::wait_indefinitely());
    let data: Vec<u8> = buf.get_mapped_range(..).unwrap().chunks(row as usize).flat_map(|l| l[..w as usize * 4].to_vec()).collect();
    let mut p = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w, h);
    p.set_color(png::ColorType::Rgba);
    p.write_header().unwrap().write_image_data(&data).unwrap();
}
