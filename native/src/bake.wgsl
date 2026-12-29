struct Pass { vp: mat4x4f, dir: vec4f, table: vec4f, table_night: vec4f };
struct Inst { model: mat4x4f, color: vec4f, emit: vec4f, hi: vec4f, tint: vec4f, tex: vec4f, misc: vec4f, flags: u32, ao: u32, p0: u32, p1: u32 };
@group(0) @binding(0) var<uniform> P: Pass;
@group(0) @binding(1) var<storage, read> inst: array<Inst>;
@group(0) @binding(2) var atlas: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;
struct D { @builtin(position) clip: vec4f, @location(0) uv: vec2f };
@vertex fn depth_vs(@builtin(instance_index) id: u32, @location(0) pos: vec3f, @location(2) uv: vec2f) -> D {
  let I = inst[id]; return D(P.vp * I.model * vec4f(pos, 1.), I.tex.xy + uv * I.tex.zw);
}
@fragment fn depth_mask(v: D) { if (textureSampleLevel(atlas, smp, v.uv, 0.).r < .5) { discard; } }

// Запікання: для кожної точки моделей сумуємо світло студії з напрямків, яких ніщо не затуляє.
struct Vert { pos: vec4f, nor: vec4f };
@group(1) @binding(0) var<storage, read> verts: array<Vert>;
@group(1) @binding(1) var<storage, read_write> sum: array<vec4f>;
@group(1) @binding(2) var map: texture_depth_2d;
@group(1) @binding(3) var cmp: sampler_comparison;
@group(1) @binding(4) var<storage, read_write> packed: array<vec4u>;
@group(1) @binding(5) var<uniform> R: vec4u;

@compute @workgroup_size(256) fn gather(@builtin(global_invocation_id) g: vec3u) {
  if (g.x >= R.y) { return; }
  let i = R.x + g.x; let v = verts[i]; let d = P.dir.xyz;
  let c = dot(v.nor.xyz, d);
  if (c <= 0.) { return; }
  let q = P.vp * vec4f(v.pos.xyz + v.nor.xyz * .5 + d * .25, 1.); let uv = q.xy * vec2f(.5, -.5) + .5;
  var s = 1.;
  if (all(uv > vec2f(0.)) && all(uv < vec2f(1.)) && q.z < 1.) { s = textureSampleCompareLevel(map, cmp, uv, q.z - .00015); }
  let w = c * s * P.dir.w;
  sum[i * 2u] += vec4f(studio(d, .5, 0., P.table.rgb, 0.) * w, w);
  sum[i * 2u + 1u] += vec4f(studio(d, .5, 1., P.table_night.rgb, 0.) * w, w);
}
@compute @workgroup_size(256) fn store(@builtin(global_invocation_id) g: vec3u) {
  if (g.x >= R.y) { return; }
  let i = R.x + g.x; let a = sum[i * 2u]; let b = sum[i * 2u + 1u];
  packed[i] = vec4u(pack2x16float(a.xy), pack2x16float(a.zw), pack2x16float(b.xy), pack2x16float(b.zw));
}
