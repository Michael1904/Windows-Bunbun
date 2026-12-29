// Спільне: студійне оточення й тональна крива. Довжини в міліметрах, y угору.
const PI = 3.14159265;
fn lin(c: vec3f) -> vec3f { return pow(max(c, vec3f(0.)), vec3f(2.2)); }

/// Прямокутний софтбокс у напрямку c; r — шорсткість поверхні, що його відбиває.
fn softbox(d: vec3f, c: vec3f, half: vec2f, r: f32) -> f32 {
  let z = normalize(c); let x = normalize(cross(vec3f(0., 1., 0.), z)); let y = cross(z, x);
  let f = dot(d, z);
  if (f <= 0.02) { return 0.; }
  let p = abs(vec2f(dot(d, x), dot(d, y)) / f);
  let s = .035 + r * r * 1.1;
  let e = smoothstep(half + s, half - s, p);
  let area = half.x * half.y;
  return e.x * e.y * area / (area + s * s * .55);
}
/// Студія: велика лампа ліворуч ззаду (key — її частка), вузька смуга праворуч, верхнє заповнення, стіл унизу.
fn studio(d: vec3f, r: f32, night: f32, table: vec3f, key: f32) -> vec3f {
  let up = d.y;
  let k = softbox(d, vec3f(-.5, .95, -.28), vec2f(.62, .4), r) * key;
  let rim = softbox(d, vec3f(.95, .42, -.35), vec2f(.16, .75), r);
  let front = softbox(d, vec3f(.1, .55, 1.), vec2f(1.1, .16), r);
  var day = mix(vec3f(.62, .66, .68), vec3f(.95, 1.06, 1.16), smoothstep(-.1, 1., up));
  day += vec3f(6.2, 5.8, 5.2) * k + vec3f(3.2, 3.5, 3.9) * rim + vec3f(1.3, 1.25, 1.2) * front;
  var dark = mix(vec3f(.050, .058, .105), vec3f(.15, .19, .33), smoothstep(-.1, 1., up));
  dark += vec3f(2.4, 2.8, 3.9) * k + vec3f(3.4, 1.75, .85) * rim + vec3f(.34, .40, .62) * front;
  let sky = mix(day, dark, night);
  let w = .02 + r * .5;
  return mix(table, sky, smoothstep(-w, w, up));
}
