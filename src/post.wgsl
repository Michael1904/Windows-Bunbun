@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var bloom: texture_2d<f32>;
struct V { @builtin(position) clip: vec4f, @location(0) uv: vec2f };
@vertex fn full(@builtin(vertex_index) i: u32) -> V { let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return V(vec4f(p * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.), p); }
fn at(uv: vec2f) -> vec3f { return textureSampleLevel(src, smp, uv, 0.).rgb; }
fn box(uv: vec2f) -> vec3f {
  let t = 1. / vec2f(textureDimensions(src));
  return at(uv) * .25 + (at(uv + t * vec2f(-1.5, -.5)) + at(uv + t * vec2f(.5, -1.5)) + at(uv + t * vec2f(1.5, .5)) + at(uv + t * vec2f(-.5, 1.5))) * .1875;
}
@fragment fn bright(v: V) -> @location(0) vec4f { let c = box(v.uv); let m = max(c.r, max(c.g, c.b)); return vec4f(c * smoothstep(1.7, 4.5, m), 1.); }
@fragment fn down(v: V) -> @location(0) vec4f { return vec4f(box(v.uv), 1.); }
@fragment fn up(v: V) -> @location(0) vec4f {
  let t = 1. / vec2f(textureDimensions(src)); var c = at(v.uv) * .25;
  for (var i = 0; i < 4; i++) { let s = vec2f(f32(i & 1) * 2. - 1., f32(i >> 1) * 2. - 1.); c += at(v.uv + s * t) * .0625 + at(v.uv + vec2f(s.x, 0.) * t * f32(i >> 1)) * .125 + at(v.uv + vec2f(0., s.x) * t * f32(i >> 1)) * .125; }
  return vec4f(c * .9, 1.);
}
fn tone(x: vec3f) -> vec3f { return x * (1. + x / 12.25) / (1. + x); }
@fragment fn final_fs(v: V) -> @location(0) vec4f {
  var c = at(v.uv) + textureSampleLevel(bloom, smp, v.uv, 0.).rgb * .22;
  let d = (v.uv - .5) * vec2f(1.1, 1.); c *= 1. - dot(d, d) * .28;
  c = pow(clamp(tone(c), vec3f(0.), vec3f(1.)), vec3f(1. / 2.2));
  let g = fract(52.9829189 * fract(dot(v.clip.xy, vec2f(.06711056, .00583715)))) - .5;
  return vec4f(c + g / 255., 1.);
}
