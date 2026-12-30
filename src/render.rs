//! Рендер на wgpu (DirectX 12). Світло студії запечене в точки моделей один раз; щокадру рахуються лампа, відбиття й діоди.
use crate::{caps::{ATLAS, Atlas}, geom::Geo, models::{MASK, Part}};
use bytemuck::{Pod, Zeroable, cast_slice};
use glam::{Mat4, Vec3, Vec4, vec3};
use wgpu::*;

const DEPTH: TextureFormat = TextureFormat::Depth32Float;
const SHADOW: u32 = 2048;
const BAKE_MAP: u32 = 1536;
const DIRS: u32 = 288;
const SAMPLES: u32 = 4;
pub const GLOW: (usize, usize) = (64, 32);
const GLOW_MIPS: u32 = 5;
const GROUND: u32 = 1;
/// Глибина прямокутної проєкції ламп, мм.
const RANGE: f32 = 2000.0;

#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)] struct Vertex { pos: [f32; 3], nor: [f32; 3], uv: [f32; 2] }
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)] struct Inst { model: Mat4, color: Vec4, emit: Vec4, hi: Vec4, tint: Vec4, tex: Vec4, misc: Vec4, flags: u32, ao: u32, pad: [u32; 2] }
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)] struct FrameU { vp: Mat4, shadow: Mat4, kb_inv: Mat4, eye: Vec4, light: Vec4, table: Vec4, a: Vec4 }
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)] struct PassU { vp: Mat4, dir: Vec4, table: Vec4, night: Vec4, pad: [Vec4; 9] }

struct Mesh { first: u32, count: u32, base: u64, verts: u32 }
/// Набір предметів, для якого запечено світло: які деталі в кадрі, де їхні точки, куди дивиться лампа.
struct Set { on: Vec<bool>, ao: Vec<u32>, start: u32, count: u32, center: Vec3, reach: f32 }
pub struct SetSpec { pub on: Vec<bool>, pub center: Vec3, pub reach: f32 }

struct Target { size: (u32, u32), color: TextureView, depth: TextureView, hdr: TextureView, bright: BindGroup, down: Vec<BindGroup>, up: Vec<BindGroup>, last: BindGroup, mips: Vec<TextureView> }

pub struct Frame<'a> {
    pub set: usize, pub parts: &'a [Part], pub models: &'a [Mat4],
    pub vp: Mat4, pub eye: Vec3, pub light: Vec3, pub kb: Mat4, pub night: f32,
    pub glow: &'a [Vec3], pub glow_amount: f32,
}

pub struct Renderer {
    dev: Device, queue: Queue,
    meshes: Vec<Mesh>, vb: Buffer, ib: Buffer,
    sets: Vec<Set>,
    frame: Buffer, inst: Buffer, pass: Buffer,
    main_bg: BindGroup, depth_bg: BindGroup, shadow: TextureView, glow: Texture,
    opaque: RenderPipeline, masked: RenderPipeline, blend: RenderPipeline, depth: RenderPipeline, depth_mask: RenderPipeline,
    bright: RenderPipeline, down: RenderPipeline, up: RenderPipeline, last: RenderPipeline, post_bgl: BindGroupLayout, linear: Sampler,
    target: Option<Target>, hdr: TextureFormat, low: bool,
    /// Повна чіткість: на вбудованій відеокарті лише для нерухомої сцени.
    pub fine: bool,
}

/// Обернена до кривої tone() з post.wgsl: яка яскравість стане цим кольором на екрані.
pub fn untone(c: Vec3) -> Vec3 {
    const W2: f32 = 12.25;
    Vec3::from(c.to_array().map(|v| { let y = v.powf(2.2); W2 / 2.0 * ((1.0 - y).mul_add(1.0 - y, 4.0 * y / W2).sqrt() - (1.0 - y)) }))
}
pub fn look(eye: Vec3, at: Vec3) -> Mat4 {
    let z = (eye - at).normalize();
    let x = if z.y.abs() > 0.999 { Vec3::X } else { Vec3::Y.cross(z).normalize() };
    Mat4::from_cols(x.extend(0.0), z.cross(x).extend(0.0), z.extend(0.0), eye.extend(1.0)).inverse()
}
fn ortho(reach: f32, dir: Vec3, center: Vec3) -> Mat4 {
    let p = Mat4::from_cols(Vec4::new(1.0 / reach, 0., 0., 0.), Vec4::new(0., 1.0 / reach, 0., 0.), Vec4::new(0., 0., -1.0 / RANGE, 0.), Vec4::new(0., 0., 0., 1.));
    p * look(center + dir * RANGE / 2.0, center)
}
fn half(x: f32) -> u16 {
    let b = x.max(0.0).min(65000.0).to_bits();
    let e = (b >> 23) as i32 - 112;
    if e <= 0 { 0 } else { ((e as u32) << 10 | (b >> 13 & 0x3ff)) as u16 }
}

fn tex2d(dev: &Device, size: (u32, u32), mips: u32, samples: u32, format: TextureFormat, usage: TextureUsages) -> Texture {
    dev.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 }, mip_level_count: mips, sample_count: samples, dimension: TextureDimension::D2, format, usage, view_formats: &[] })
}
fn view(t: &Texture) -> TextureView { t.create_view(&Default::default()) }
fn upload(q: &Queue, t: &Texture, mip: u32, w: u32, h: u32, bpp: u32, data: &[u8]) {
    q.write_texture(TexelCopyTextureInfo { texture: t, mip_level: mip, origin: Origin3d::ZERO, aspect: TextureAspect::All }, data, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bpp), rows_per_image: None }, Extent3d { width: w, height: h, depth_or_array_layers: 1 });
}
fn buffer(dev: &Device, q: &Queue, data: &[u8], usage: BufferUsages) -> Buffer {
    let b = dev.create_buffer(&BufferDescriptor { label: None, size: (data.len() as u64).next_multiple_of(16), usage: usage | BufferUsages::COPY_DST, mapped_at_creation: false });
    q.write_buffer(&b, 0, data);
    flush(dev, q);
    b
}
/// Відправляє й чекає, щоб тимчасові буфери звільнилися одразу, а не накопичувалися до кінця запуску.
fn flush(dev: &Device, q: &Queue) { q.submit([]); let _ = dev.poll(PollType::wait_indefinitely()); }
fn empty(dev: &Device, size: u64, usage: BufferUsages) -> Buffer { dev.create_buffer(&BufferDescriptor { label: None, size, usage, mapped_at_creation: false }) }

const VF: ShaderStages = ShaderStages::VERTEX_FRAGMENT;
fn entry(binding: u32, visibility: ShaderStages, ty: BindingType) -> BindGroupLayoutEntry { BindGroupLayoutEntry { binding, visibility, ty, count: None } }
fn uniform(dynamic: bool, size: u64) -> BindingType { BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: dynamic, min_binding_size: std::num::NonZeroU64::new(size) } }
fn storage(read_only: bool) -> BindingType { BindingType::Buffer { ty: BufferBindingType::Storage { read_only }, has_dynamic_offset: false, min_binding_size: None } }
fn texture() -> BindingType { BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2, multisampled: false } }
fn depth_texture() -> BindingType { BindingType::Texture { sample_type: TextureSampleType::Depth, view_dimension: TextureViewDimension::D2, multisampled: false } }
fn sampler(t: SamplerBindingType) -> BindingType { BindingType::Sampler(t) }
fn bind(dev: &Device, layout: &BindGroupLayout, list: &[BindingResource]) -> BindGroup {
    let entries: Vec<_> = list.iter().enumerate().map(|(i, r)| BindGroupEntry { binding: i as u32, resource: r.clone() }).collect();
    dev.create_bind_group(&BindGroupDescriptor { label: None, layout, entries: &entries })
}

/// Для вбудованої відеокарти: менше проб тіні.
fn quality(src: &str, low: bool) -> String { if low { src.replace("NEAR = 12", "NEAR = 6").replace("TAPS = 18", "TAPS = 10") } else { src.into() } }

impl Renderer {
    pub fn new(dev: &Device, queue: &Queue, out: TextureFormat, geos: &[Geo], parts: &[Part], models: &[Mat4], atlas: Atlas, specs: Vec<SetSpec>, floor: (u32, u32), table: [Vec3; 2], low: bool) -> Self {
        use BufferUsages as BU;
        use TextureUsages as TU;
        // Сітки
        let (mut verts, mut idx, mut meshes) = (Vec::<Vertex>::new(), Vec::<u32>::new(), vec![]);
        for g in geos {
            meshes.push(Mesh { first: idx.len() as u32, count: g.idx.len() as u32, base: (verts.len() * size_of::<Vertex>()) as u64, verts: g.pos.len() as u32 });
            verts.extend((0..g.pos.len()).map(|i| Vertex { pos: g.pos[i].into(), nor: g.nor[i].into(), uv: g.uv[i].into() }));
            idx.extend(&g.idx);
        }
        let (vb, ib) = (buffer(dev, queue, cast_slice(&verts), BU::VERTEX), buffer(dev, queue, cast_slice(&idx), BU::INDEX));
        drop((verts, idx));

        // Атлас із рівнями деталізації
        let mips = 5;
        let at = tex2d(dev, ATLAS, mips, 1, TextureFormat::Rgba8Unorm, TU::TEXTURE_BINDING | TU::COPY_DST);
        let (mut px, mut w, mut h) = (atlas.pixels, ATLAS.0 as usize, ATLAS.1 as usize);
        for m in 0..mips {
            upload(queue, &at, m, w as u32, h as u32, 4, &px);
            flush(dev, queue);
            if m + 1 < mips {
                let mut next = vec![0u8; w * h];
                for y in 0..h / 2 { for x in 0..w / 2 { for c in 0..4 {
                    let p = |i: usize, j: usize| px[((y * 2 + j) * w + x * 2 + i) * 4 + c] as u32;
                    next[(y * (w / 2) + x) * 4 + c] = ((p(0, 0) + p(1, 0) + p(0, 1) + p(1, 1) + 2) / 4) as u8;
                } } }
                (px, w, h) = (next, w / 2, h / 2);
            }
        }
        drop(px);
        let linear = dev.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, mipmap_filter: MipmapFilterMode::Linear, ..Default::default() });
        let sharp = dev.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, mipmap_filter: MipmapFilterMode::Linear, anisotropy_clamp: 16, ..Default::default() });
        let cmp = dev.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, compare: Some(CompareFunction::LessEqual), ..Default::default() });

        // Точки запікання: перша в кожному наборі — відкрите небо для порівняння.
        let mut sets: Vec<Set> = vec![];
        let mut total = 0u32;
        for s in specs {
            let start = total;
            total += 1;
            let mut ao = vec![0; parts.len()];
            for (i, p) in parts.iter().enumerate().filter(|(i, _)| s.on[*i]) { ao[i] = total; total += geos[p.mesh].pos.len() as u32; }
            sets.push(Set { on: s.on, ao, start, count: total - start, center: s.center, reach: s.reach });
        }
        let total = total as u64;
        let packed = empty(dev, total * 16, BU::STORAGE);

        let frame = empty(dev, size_of::<FrameU>() as u64, BU::UNIFORM | BU::COPY_DST);
        let inst = empty(dev, (parts.len() * size_of::<Inst>()) as u64, BU::STORAGE | BU::COPY_DST);
        let pass = empty(dev, 256, BU::UNIFORM | BU::COPY_DST);
        let shadow = view(&tex2d(dev, (SHADOW, SHADOW), 1, 1, DEPTH, TU::RENDER_ATTACHMENT | TU::TEXTURE_BINDING));
        let glow = tex2d(dev, (GLOW.0 as u32, GLOW.1 as u32), GLOW_MIPS, 1, TextureFormat::Rgba16Float, TU::TEXTURE_BINDING | TU::COPY_DST);

        let shader = |parts: &[&str]| dev.create_shader_module(ShaderModuleDescriptor { label: None, source: ShaderSource::Wgsl(parts.concat().into()) });
        let common = include_str!("common.wgsl");
        let (sm, sb, sp) = (shader(&[common, &quality(include_str!("main.wgsl"), low)]), shader(&[common, include_str!("bake.wgsl")]), shader(&[include_str!("post.wgsl")]));
        let layout = |e: &[BindGroupLayoutEntry]| dev.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: e });
        let main_bgl = layout(&[entry(0, VF, uniform(false, size_of::<FrameU>() as u64)), entry(1, VF, storage(true)), entry(2, VF, storage(true)), entry(3, VF, texture()), entry(4, VF, sampler(SamplerBindingType::Filtering)), entry(5, VF, depth_texture()), entry(6, VF, sampler(SamplerBindingType::Comparison)), entry(7, VF, texture()), entry(8, VF, sampler(SamplerBindingType::Filtering))]);
        let all = VF | ShaderStages::COMPUTE;
        let depth_bgl = layout(&[entry(0, all, uniform(true, 256)), entry(1, VF, storage(true)), entry(2, VF, texture()), entry(3, VF, sampler(SamplerBindingType::Filtering))]);
        let cs = ShaderStages::COMPUTE;
        let bake_bgl = layout(&[entry(0, cs, storage(true)), entry(1, cs, storage(false)), entry(2, cs, depth_texture()), entry(3, cs, sampler(SamplerBindingType::Comparison)), entry(4, cs, storage(false)), entry(5, cs, uniform(false, 16))]);
        let post_bgl = layout(&[entry(0, VF, texture()), entry(1, VF, sampler(SamplerBindingType::Filtering)), entry(2, VF, texture())]);
        let tv = |t: &Texture| view(t);
        let main_bg = bind(dev, &main_bgl, &[frame.as_entire_binding(), inst.as_entire_binding(), packed.as_entire_binding(), BindingResource::TextureView(&tv(&at)), BindingResource::Sampler(&sharp), BindingResource::TextureView(&shadow), BindingResource::Sampler(&cmp), BindingResource::TextureView(&tv(&glow)), BindingResource::Sampler(&linear)]);
        let pass_binding = |b: &Buffer| -> BindGroup { bind(dev, &depth_bgl, &[BindingResource::Buffer(BufferBinding { buffer: b, offset: 0, size: std::num::NonZeroU64::new(256) }), inst.as_entire_binding(), BindingResource::TextureView(&view(&at)), BindingResource::Sampler(&linear)]) };
        let depth_bg = pass_binding(&pass);

        let pl = |l: &[&BindGroupLayout]| dev.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &l.iter().map(|x| Some(*x)).collect::<Vec<_>>(), immediate_size: 0 });
        let attrs = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
        let vbl = [Some(VertexBufferLayout { array_stride: 32, step_mode: VertexStepMode::Vertex, attributes: &attrs })];
        let hdr = if dev.features().contains(Features::RG11B10UFLOAT_RENDERABLE) { TextureFormat::Rg11b10Ufloat } else { TextureFormat::Rgba16Float };
        let pipe = |m: &ShaderModule, vs: &str, fs: Option<&str>, l: &PipelineLayout, bufs: &[Option<VertexBufferLayout>], fmt: Option<TextureFormat>, blend: Option<BlendState>, depth: Option<(bool, DepthBiasState)>, samples: u32, a2c: bool| {
            let targets = [fmt.map(|format| ColorTargetState { format, blend, write_mask: ColorWrites::ALL })];
            dev.create_render_pipeline(&RenderPipelineDescriptor {
                label: None, layout: Some(l), multiview_mask: None, cache: None, primitive: PrimitiveState::default(),
                vertex: VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers: bufs },
                fragment: fs.map(|f| FragmentState { module: m, entry_point: Some(f), compilation_options: Default::default(), targets: if fmt.is_some() { &targets } else { &[] } }),
                depth_stencil: depth.map(|(write, bias)| DepthStencilState { format: DEPTH, depth_write_enabled: Some(write), depth_compare: Some(CompareFunction::LessEqual), stencil: Default::default(), bias }),
                multisample: MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: a2c },
            })
        };
        let (lm, ld, lp) = (pl(&[&main_bgl]), pl(&[&depth_bgl]), pl(&[&post_bgl]));
        let none = DepthBiasState::default();
        // Чорно-білий R11G11B10 не має альфи, тож покриття рахує сам шейдер через a2c, а накладки — звичайне змішування.
        let opaque = pipe(&sm, "vs", Some("fs"), &lm, &vbl, Some(hdr), None, Some((true, none)), SAMPLES, false);
        let masked = pipe(&sm, "vs", Some("fs"), &lm, &vbl, Some(hdr), None, Some((true, none)), SAMPLES, true);
        let blend = pipe(&sm, "vs", Some("fs"), &lm, &vbl, Some(hdr), Some(BlendState::ALPHA_BLENDING), Some((false, none)), SAMPLES, false);
        let slope = DepthBiasState { constant: 0, slope_scale: 1.5, clamp: 0.0 };
        let depth = pipe(&sb, "depth_vs", None, &ld, &vbl, None, None, Some((true, slope)), 1, false);
        let depth_mask = pipe(&sb, "depth_vs", Some("depth_mask"), &ld, &vbl, None, None, Some((true, slope)), 1, false);
        let add = BlendState { color: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add }, alpha: BlendComponent::REPLACE };
        let post = |fs: &str, f: TextureFormat, b: Option<BlendState>| pipe(&sp, "full", Some(fs), &lp, &[], Some(f), b, None, 1, false);
        let (bright, down, up, last) = (post("bright", hdr, None), post("down", hdr, None), post("up", hdr, Some(add)), post("final_fs", out, None));

        let me = Self { dev: dev.clone(), queue: queue.clone(), meshes, vb, ib, sets, frame, inst: inst.clone(), pass, main_bg, depth_bg, shadow, glow, opaque, masked, blend, depth, depth_mask, bright, down, up, last, post_bgl, linear: linear.clone(), target: None, hdr, low, fine: true };

        // ── Запікання ──

        let map = view(&tex2d(dev, (BAKE_MAP, BAKE_MAP), 1, 1, DEPTH, TU::RENDER_ATTACHMENT | TU::TEXTURE_BINDING));
        let cl = pl(&[&depth_bgl, &bake_bgl]);
        let cp = |e: &str| dev.create_compute_pipeline(&ComputePipelineDescriptor { label: None, layout: Some(&cl), module: &sb, entry_point: Some(e), compilation_options: Default::default(), cache: None });
        let (gather, store) = (cp("gather"), cp("store"));
        for (n, s) in me.sets.iter().enumerate() {
            me.instances(parts, models, n);
            let mut points: Vec<[Vec4; 2]> = Vec::with_capacity(s.count as usize);
            points.push([vec3(0.0, 1e6, 0.0).extend(1.0), Vec4::Y]);
            for (i, p) in parts.iter().enumerate().filter(|(i, _)| s.on[*i]) {
                let g = &geos[p.mesh];
                points.extend(g.pos.iter().zip(&g.nor).map(|(a, n)| [models[i].transform_point3(*a).extend(1.0), models[i].transform_vector3(*n).extend(0.0)]));
            }
            let (pv, sum) = (buffer(dev, queue, cast_slice(&points), BU::STORAGE), empty(dev, s.count as u64 * 32, BU::STORAGE));
            drop(points);
            let u: Vec<PassU> = (0..DIRS).map(|i| {
                // Спіраль Фібоначчі: рівномірні напрямки по всій сфері.
                let y = 1.0 - (i as f32 + 0.5) / DIRS as f32 * 2.0;
                let (r, a) = ((1.0 - y * y).sqrt(), i as f32 * 2.399_963_2);
                let d = vec3(a.cos() * r, y, a.sin() * r);
                PassU { vp: ortho(s.reach, d, s.center), dir: d.extend(4.0 / DIRS as f32), table: (table[0] * 0.75).extend(0.0), night: (table[1] * 0.75).extend(0.0), pad: [Vec4::ZERO; 9] }
            }).collect();
            let bg = pass_binding(&buffer(dev, queue, cast_slice(&u), BU::UNIFORM));
            let range = buffer(dev, queue, cast_slice(&[s.start, s.count, floor.0, floor.1]), BU::UNIFORM);
            let cg = bind(dev, &bake_bgl, &[pv.as_entire_binding(), sum.as_entire_binding(), BindingResource::TextureView(&map), BindingResource::Sampler(&cmp), packed.as_entire_binding(), range.as_entire_binding()]);
            for batch in (0..DIRS).collect::<Vec<_>>().chunks(12) {
                let mut e = dev.create_command_encoder(&Default::default());
                for &i in batch {
                    me.depth_pass(&mut e, &map, &bg, i * 256, parts, s);
                    let mut c = e.begin_compute_pass(&Default::default());
                    c.set_pipeline(&gather);
                    c.set_bind_group(0, &bg, &[i * 256]);
                    c.set_bind_group(1, &cg, &[]);
                    c.dispatch_workgroups(s.count.div_ceil(256), 1, 1);
                }
                queue.submit([e.finish()]);
                let _ = dev.poll(PollType::wait_indefinitely());
            }
            let mut e = dev.create_command_encoder(&Default::default());
            { let mut c = e.begin_compute_pass(&Default::default()); c.set_pipeline(&store); c.set_bind_group(0, &bg, &[0]); c.set_bind_group(1, &cg, &[]); c.dispatch_workgroups(s.count.div_ceil(256), 1, 1); }
            queue.submit([e.finish()]);
            let _ = dev.poll(PollType::wait_indefinitely());
        }
        me
    }

    fn instances(&self, parts: &[Part], models: &[Mat4], set: usize) {
        let ao = &self.sets[set].ao;
        let data: Vec<Inst> = parts.iter().enumerate().map(|(i, p)| Inst { model: models[i], color: p.color.extend(p.alpha), emit: p.emit.extend(p.rough), hi: p.hi.extend(p.metal), tint: p.tint, tex: p.tex, misc: Vec4::new(p.spec, p.grain, p.weave, 0.0), flags: p.flags, ao: ao[i], pad: [0; 2] }).collect();
        self.queue.write_buffer(&self.inst, 0, cast_slice(&data));
    }
    fn draw(&self, r: &mut RenderPass, p: &Part, i: usize) {
        let m = &self.meshes[p.mesh];
        r.set_vertex_buffer(0, self.vb.slice(m.base..m.base + m.verts as u64 * 32));
        r.draw_indexed(m.first..m.first + m.count, 0, i as u32..i as u32 + 1);
    }
    fn depth_pass(&self, e: &mut CommandEncoder, to: &TextureView, bg: &BindGroup, offset: u32, parts: &[Part], s: &Set) {
        let mut r = e.begin_render_pass(&RenderPassDescriptor { label: None, color_attachments: &[], depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: to, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }), stencil_ops: None }), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
        r.set_bind_group(0, bg, &[offset]);
        r.set_index_buffer(self.ib.slice(..), IndexFormat::Uint32);
        for mask in [false, true] {
            r.set_pipeline(if mask { &self.depth_mask } else { &self.depth });
            for (i, p) in parts.iter().enumerate() { if s.on[i] && p.shadow && !p.hidden && (p.flags & MASK != 0) == mask { self.draw(&mut r, p, i); } }
        }
    }

    fn resize(&mut self, size: (u32, u32)) {
        if self.target.as_ref().is_some_and(|t| t.size == size) { return; }
        use TextureUsages as TU;
        let mk = |s: (u32, u32), n: u32, f, u| view(&tex2d(&self.dev, s, 1, n, f, u));
        let rt = TU::RENDER_ATTACHMENT | TU::TEXTURE_BINDING;
        let hdr = mk(size, 1, self.hdr, rt);
        let mips: Vec<_> = (1..=6).map(|i| mk(((size.0 >> i).max(1), (size.1 >> i).max(1)), 1, self.hdr, rt)).collect();
        let bg = |a: &TextureView, b: &TextureView| bind(&self.dev, &self.post_bgl, &[BindingResource::TextureView(a), BindingResource::Sampler(&self.linear), BindingResource::TextureView(b)]);
        self.target = Some(Target { size, color: mk(size, SAMPLES, self.hdr, TU::RENDER_ATTACHMENT), depth: mk(size, SAMPLES, DEPTH, TU::RENDER_ATTACHMENT), bright: bg(&hdr, &hdr), down: (0..5).map(|i| bg(&mips[i], &mips[i])).collect(), up: (0..5).map(|i| bg(&mips[i + 1], &mips[i + 1])).collect(), last: bg(&hdr, &mips[0]), hdr, mips });
    }

    /// Малює сцену в проміжну текстуру; на екран її переносить present.
    pub fn render(&mut self, e: &mut CommandEncoder, size: (u32, u32), f: &Frame) {
        let k = if !self.low { 1.5 } else if self.fine { 1.0 } else { 0.75 };
        self.resize(((size.0 as f32 * k) as u32, (size.1 as f32 * k) as u32));
        let t = self.target.as_ref().unwrap();
        let s = &self.sets[f.set];
        self.instances(f.parts, f.models, f.set);
        let sun = ortho(s.reach, f.light, s.center);
        self.queue.write_buffer(&self.pass, 0, bytemuck::bytes_of(&PassU { vp: sun, dir: Vec4::ZERO, table: Vec4::ZERO, night: Vec4::ZERO, pad: [Vec4::ZERO; 9] }));
        let table = untone(crate::scene::BG[0].lerp(crate::scene::BG[1], f.night));
        self.queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(&FrameU { vp: f.vp, shadow: sun, kb_inv: f.kb.inverse(), eye: f.eye.extend(1.0), light: f.light.extend(0.0), table: table.extend(0.0), a: Vec4::new(f.night, f.glow_amount, s.reach, s.start as f32) }));
        // Карта діодів із рівнями: розмиття для далеких відсвітів.
        let (mut w, mut h, mut px) = (GLOW.0, GLOW.1, f.glow.to_vec());
        for m in 0..GLOW_MIPS {
            let raw: Vec<u16> = px.iter().flat_map(|c| [half(c.x), half(c.y), half(c.z), 0x3c00]).collect();
            upload(&self.queue, &self.glow, m, w as u32, h as u32, 8, cast_slice(&raw));
            px = (0..h / 2).flat_map(|y| { let px = &px; (0..w / 2).map(move |x| (px[y * 2 * w + x * 2] + px[y * 2 * w + x * 2 + 1] + px[(y * 2 + 1) * w + x * 2] + px[(y * 2 + 1) * w + x * 2 + 1]) * 0.25) }).collect();
            (w, h) = (w / 2, h / 2);
        }
        self.depth_pass(e, &self.shadow, &self.depth_bg, 0, f.parts, s);
        {
            let k = (1.0 + table.max_element()) as f64;
            let bg = Color { r: table.x as f64 / k, g: table.y as f64 / k, b: table.z as f64 / k, a: 1.0 };
            let mut r = e.begin_render_pass(&RenderPassDescriptor { label: None, color_attachments: &[Some(RenderPassColorAttachment { view: &t.color, depth_slice: None, resolve_target: Some(&t.hdr), ops: Operations { load: LoadOp::Clear(bg), store: StoreOp::Discard } })], depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Discard }), stencil_ops: None }), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
            r.set_bind_group(0, &self.main_bg, &[]);
            r.set_index_buffer(self.ib.slice(..), IndexFormat::Uint32);
            let kind = |p: &Part| if p.alpha < 1.0 { 3 } else if p.flags & MASK != 0 { 1 } else if p.flags & GROUND != 0 { 2 } else { 0 };
            for (k, pipe) in [&self.opaque, &self.masked, &self.opaque, &self.blend].into_iter().enumerate() {
                r.set_pipeline(pipe);
                for (i, p) in f.parts.iter().enumerate() { if s.on[i] && !p.hidden && kind(p) == k { self.draw(&mut r, p, i); } }
            }
        }
        let mut full = |to: &TextureView, p: &RenderPipeline, bg: &BindGroup, keep: bool| full(e, to, p, bg, keep);
        full(&t.mips[0], &self.bright, &t.bright, false);
        for i in 0..5 { full(&t.mips[i + 1], &self.down, &t.down[i], false); }
        for i in (0..5).rev() { full(&t.mips[i], &self.up, &t.up[i], true); }
    }
    /// Переносить готову сцену на екран: дешево, тож без змін сцену заново не рахуємо.
    pub fn present(&self, e: &mut CommandEncoder, out: &TextureView) { if let Some(t) = &self.target { full(e, out, &self.last, &t.last, false); } }
}
fn full(e: &mut CommandEncoder, to: &TextureView, p: &RenderPipeline, bg: &BindGroup, keep: bool) {
    let mut r = e.begin_render_pass(&RenderPassDescriptor { label: None, color_attachments: &[Some(RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: Operations { load: if keep { LoadOp::Load } else { LoadOp::Clear(Color::BLACK) }, store: StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
    r.set_pipeline(p);
    r.set_bind_group(0, bg, &[]);
    r.draw(0..3, 0..1);
}
