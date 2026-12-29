// Геометрія трьох пристроїв, усе в міліметрах.
import { V, M } from './gl.js';
import { KEYS, W, H, KNOB_AT, SLOT } from './data.js';
import { drawCap } from './caps.js';

export const U = 19.05;
const clamp = (x, a, b) => Math.min(b, Math.max(a, x)), lerp = (a, b, t) => a + (b - a) * t, smooth = (a, b, x) => { const t = clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
export const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);

/** Поверхня з сітки точок fn(u,v); гладкі нормалі, замкнена по u за потреби. */
function sheet(nu, nv, fn, { wrap = false, uv, flip = false } = {}) {
  const pos = [], uvs = [], idx = [], P = [];
  for (let j = 0; j <= nv; j++) for (let i = 0; i <= nu; i++) { const p = fn(i / nu, j / nv); P.push(p); pos.push(...p); uvs.push(...(uv ? uv(p, i / nu, j / nv) : [i / nu, j / nv])); }
  const nor = P.map(() => [0, 0, 0]), at = (i, j) => j * (nu + 1) + i;
  for (let j = 0; j < nv; j++) for (let i = 0; i < nu; i++) {
    const [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
    for (const t of [[a, b, c], [a, c, d]]) {
      const f = flip ? [t[0], t[2], t[1]] : t;
      idx.push(...f);
      const n = V.cross(V.sub(P[f[1]], P[f[0]]), V.sub(P[f[2]], P[f[0]]));
      for (const k of f) nor[k] = V.add(nor[k], n);
    }
  }
  if (wrap) for (let j = 0; j <= nv; j++) { const s = V.add(nor[at(0, j)], nor[at(nu, j)]); nor[at(0, j)] = nor[at(nu, j)] = s; }
  return { pos, uv: uvs, idx, nor: nor.flatMap(V.norm) };
}

/** Кільця точок однакової довжини, з'єднані в оболонку. Кут між сусідніми кільцями зберігаємо гострим через sharp. */
function loft(rings, opt = {}) {
  const n = rings[0].length;
  return sheet(n, rings.length - 1, (u, v) => rings[Math.round(v * (rings.length - 1))][Math.round(u * n) % n], { wrap: true, ...opt });
}

/** Прямокутник зі скругленими кутами в площині xz. */
function rounded(w, d, r, y, cx = 0, cz = 0, seg = 6) {
  const o = [], hw = w / 2, hd = d / 2;
  r = Math.min(r, hw, hd);
  for (const [x, z, a] of [[hw - r, hd - r, 0], [-hw + r, hd - r, 1], [-hw + r, -hd + r, 2], [hw - r, -hd + r, 3]])
    for (let i = 0; i <= seg; i++) { const t = (a + i / seg) * Math.PI / 2; o.push([cx + x + Math.cos(t) * r, y, cz + z + Math.sin(t) * r]); }
  return o;
}
const cylinder = (r0, r1, h, seg = 48) => {
  const ring = (r, y) => [...Array(seg)].map((_, i) => [Math.cos(i / seg * 6.28319) * r, y, Math.sin(i / seg * 6.28319) * r]);
  return loft([ring(r0, 0), ring(r0, 0.02), ring(r1, h - 1), ring(r1 - 0.25, h - 0.35), ring(r1 - 1, h), ring(r1 - 1.05, h), ring(0.01, h)], { flip: true });
};

// ── Клавіатура ──

/** Висота, глибина верху й нахил верхньої грані за рядами (профіль Cherry). */
const ROWS = [[10.6, 4.5], [10.6, 4.5], [9.4, 3], [8.6, 0], [9.3, -4], [9.3, -4]];
export const CAP_BASE = 2;

function cap(k) {
  const w = k.w * U - 0.85, d = U - 0.85, [h, tilt] = ROWS[k.row], tw = w - 5.6, td = d - 5.2, back = -1.15, rings = [];
  const slope = Math.tan(-tilt * Math.PI / 180);
  const ring = (rw, rd, r, y, z, top) => rounded(rw, rd, r, y, 0, z).map((p) => {
    if (!top) return p;
    // Неглибокий жолоб уздовж клавіші; пробіл, навпаки, трохи опуклий.
    const dish = k.w > 3 ? -(((p[2] - z) / (td / 2)) ** 2) * 0.5 : ((p[0] / (tw / 2)) ** 2) * 0.55 * Math.min(1, 1.6 / k.w);
    return [p[0], y + (p[2] - z) * slope * top + dish * top, p[2]];
  });
  for (const [t, y] of [[0, 0], [0.02, 0.05], [0.35, h * 0.35], [0.7, h * 0.7], [0.93, h - 1]]) rings.push(ring(lerp(w, tw, t), lerp(d, td, t), lerp(1.2, 2.6, t), y, back * t, t > 0.6 ? (t - 0.6) / 0.4 : 0));
  rings.push(ring(tw - 0.1, td - 0.1, 2.6, h - 0.45, back, 1), ring(tw - 0.6, td - 0.6, 2.5, h - 0.1, back, 1), ring(tw - 1.4, td - 1.4, 2.3, h, back, 1));
  for (const s of [0.7, 0.35, 0.0005]) rings.push(ring((tw - 1.4) * s, (td - 1.4) * s, 2.2 * s, h, back, 1));
  return loft(rings, { flip: true, uv: (p) => [p[0] / w + 0.5, p[2] / d + 0.5] });
}

const kx = (x) => (x - W / 2) * U, kz = (y) => (y - H / 2) * U;

/** Отвори рамки: Esc, три четвірки F-клавіш і основне поле з виступом перед стрілками. */
function holes() {
  const g = 0.9, list = [];
  const rect = (x0, y0, x1, y1) => [[kx(x0) - g, kz(y0) - g], [kx(x1) + g, kz(y0) - g], [kx(x1) + g, kz(y1) + g], [kx(x0) - g, kz(y1) + g]];
  list.push(rect(0, 0, 1, 1));
  for (let i = 0; i < 3; i++) list.push(rect(2 + i * 4.31, 0, 6 + i * 4.31, 1));
  const [t, b, l, r, m] = [kz(1.33) - g, kz(H) + g, kx(0) - g, kx(16) + g, kz(5.33) + g];
  list.push([[l, t], [r, t], [r, b], [kx(13) - g, b], [kx(13) - g, m], [kx(12.5) + g, m], [kx(12.5) + g, b], [l, b]]);
  return list.map((p) => roundPoly(p, 1.8));
}
function roundPoly(p, r, seg = 5) {
  return p.flatMap((c, i) => {
    const a = p[(i + p.length - 1) % p.length], b = p[(i + 1) % p.length], ua = V.norm([a[0] - c[0], a[1] - c[1], 0]), ub = V.norm([b[0] - c[0], b[1] - c[1], 0]);
    const s = [c[0] + ua[0] * r, c[1] + ua[1] * r], e = [c[0] + ub[0] * r, c[1] + ub[1] * r];
    return [...Array(seg + 1)].map((_, j) => { const t = j / seg; return [0, 1].map((k) => (1 - t) ** 2 * s[k] + 2 * t * (1 - t) * c[k] + t * t * e[k]); });
  });
}

export const FRAME = { w: 304.8 + 17, d: 120.6 + 20, top: 6.6 };

export function keyboard(R) {
  const parts = [], add = (geo, o) => { const i = { mesh: R.mesh(geo), local: M.id(), ...o }; parts.push(i); return i; };
  const cream = rgb('#e9e1d1'), blue = rgb('#98a4c8'), { w, d, top } = FRAME;
  // Нижня чаша, крем'яна рамка, дно під клавішами.
  add(loft([rounded(w - 6, d - 6, 9, -15), rounded(w + 1, d + 1, 11, -13.5), rounded(w + 5, d + 5, 12, -8), rounded(w + 5.4, d + 5.4, 12, 2.6), rounded(w + 4.6, d + 4.6, 11.7, 3.5), rounded(w + 3.4, d + 3.4, 11.4, 3.8), rounded(w - 1, d - 1, 10, 3.8)], { flip: true }), { color: blue, rough: 0.42 });
  add(loft([rounded(w, d, 10, 2), rounded(w, d, 10, top - 1.2), rounded(w - 0.6, d - 0.6, 9.8, top - 0.35), rounded(w - 2, d - 2, 9.2, top)], { flip: true }), { color: cream, rough: 0.5 });
  const px = 6, mask = document.createElement('canvas');
  mask.width = Math.round((w - 2) * px); mask.height = Math.round((d - 2) * px);
  const g = mask.getContext('2d');
  g.scale(px, px); g.translate((w - 2) / 2, (d - 2) / 2);
  g.fillStyle = '#fff'; g.beginPath(); g.roundRect(-(w - 2) / 2 - 1, -(d - 2) / 2 - 1, w, d, 10.2); g.fill();
  g.fillStyle = '#000';
  const cut = holes();
  for (const h of cut) { g.beginPath(); h.forEach((p, i) => (i ? g.lineTo(...p) : g.moveTo(...p))); g.fill(); }
  const [sx, sz, sh] = [kx(SLOT[0]), kz(SLOT[1]), SLOT[2] * U];
  g.beginPath(); g.roundRect(sx - 1.5, sz - sh / 2, 3, sh, 1.5); g.fill();
  add(sheet(1, 1, (u, v) => [(u - 0.5) * (w - 2), top, (v - 0.5) * (d - 2)], { flip: true }), { color: cream, rough: 0.5, tex: R.texture(mask), mask: true });
  for (const h of cut) add(loft([h.map((p) => [p[0], top, p[1]]), h.map((p) => [p[0], -1, p[1]])], {}), { color: rgb('#cfc7b7'), rough: 0.7, glow: 1 });
  add(sheet(1, 1, (u, v) => [(u - 0.5) * (w - 8), 0, (v - 0.5) * (d - 8)], { flip: true }), { color: rgb('#5b5a5c'), rough: 0.8, glow: 1 });
  const strip = add(loft([rounded(3.4, sh + 0.4, 1.7, top - 1.4, sx, sz), rounded(3, sh, 1.5, top - 0.2, sx, sz), rounded(0.02, 0.02, 0.01, top - 0.1, sx, sz)], { flip: true }), { color: rgb('#f3f3f3'), rough: 0.35, noShadow: true });
  // Ручка: сріблясте кільце, темна фаска, крем'яна вставка.
  const at = M.move(kx(KNOB_AT[0]), top, kz(KNOB_AT[1]));
  const knob = [add(cylinder(10.6, 10.2, 11.5, 64), { color: rgb('#c9ccd3'), rough: 0.26, metal: 0.9, local: at }), add(cylinder(8.7, 8.7, 11.7, 64), { color: rgb('#5d6069'), rough: 0.3, metal: 0.85, local: at }), add(cylinder(7.3, 7.2, 12.2, 64), { color: cream, rough: 0.45, local: at })];
  add(cylinder(11.6, 11.6, 0.8, 64), { color: rgb('#bdb6a8'), rough: 0.6, local: M.move(kx(KNOB_AT[0]), top - 0.7, kz(KNOB_AT[1])) });
  const geo = new Map(), keys = new Map();
  for (const k of KEYS) {
    const id = k.w + ':' + k.row;
    if (!geo.has(id)) geo.set(id, R.mesh(cap(k)));
    const x = kx(k.x + k.w / 2), z = kz(k.y + 0.5);
    const i = { mesh: geo.get(id), x, z, local: M.move(x, CAP_BASE, z), tex: R.texture(drawCap(k, k.w > 3 ? 2.6 : 2.6)), rough: 0.62, spec: 0.8, glow: 1, key: k, half: [k.w * U / 2 - 0.4, U / 2 - 0.4], h: ROWS[k.row][0] + CAP_BASE };
    parts.push(i); keys.set(k.id, i);
  }
  // Кабель USB-C від лівої частини задньої стінки.
  const cable = [];
  cable.push(add(loft([-d / 2 - 1, -d / 2 - 1.5, -d / 2 - 21, -d / 2 - 24, -d / 2 - 24.1].map((z, i) => [...Array(20)].map((_, a) => { const t = a / 20 * 6.283, s = [0.9, 1, 1, 0.75, 0.3][i]; return [-52 + Math.cos(t) * 5.4 * s, -3 + Math.sin(t) * 3.2 * s, z]; })), {}), { color: rgb('#e8e8ea'), rough: 0.45 }));
  cable.push(add(sheet(14, 60, (u, v) => { const t = u * 6.283; return [-52 + Math.sin(v * 3) * 12 + Math.cos(t) * 1.9, -3 - smooth(0, 0.12, v) * 7.5 + Math.sin(t) * 1.9, -d / 2 - 22 - v * 330]; }, { wrap: true }), { color: rgb('#e4e4e7'), rough: 0.5 }));
  return { parts, keys, knob, strip, cable };
}

// ── G305 ──

/** Точка корпусу: a — кут перерізу 0…π (права сторона → ліва), z — уздовж, −58 ніс, 58 хвіст; out — відступ назовні. */
function shell(a, z, out = 0) {
  const back = clamp((z - 8) / 50, 0, 1), front = clamp((-20 - z) / 38, 0, 1);
  const w = 31 * Math.sqrt(Math.max(1 - back ** 2.25, 0)) * (1 - 0.17 * front ** 2) - 0.9 * Math.exp(-(((z + 14) / 16) ** 2));
  const h = z > 4 ? 38.2 * Math.max(1 - ((z - 4) / 54) ** 2.5, 0) ** 0.52 : 38.2 - 20.5 * smooth(0, 1.12, (4 - z) / 62) - 3 * ((4 - z) / 62) ** 2;
  const c = Math.cos(a), s = Math.sin(a), e = 0.62;
  let x = Math.sign(c) * Math.abs(c) ** e * w, y = Math.abs(s) ** 0.72 * h;
  // Боки підібгані донизу, найширше місце — на середині висоти.
  x *= 1 - 0.13 * Math.max(0, 1 - y / (h * 0.55 + 0.01)) ** 1.6;
  const zz = z + (Math.abs(x) / 26) ** 2 * 7.5 * front;
  if (out) {
    const E = 0.02, n = V.norm(V.cross(V.sub(shell(a, z + 0.4), shell(a, z - 0.4)), V.sub(shell(a + E, z), shell(a - E, z))));
    const p = [x, y, zz], sign = V.dot(n, [x, y * 0.6, 0]) < 0 ? -1 : 1;
    return V.add(p, V.mul(n, out * sign));
  }
  return [x, y, zz];
}
/** Кут a, за якого точка корпусу має задане x. */
const angleAt = (x, z) => { let lo = 0, hi = Math.PI; for (let i = 0; i < 24; i++) { const m = (lo + hi) / 2; shell(m, z)[0] > x ? (lo = m) : (hi = m); } return (lo + hi) / 2; };
/** Те саме для висоти на лівому боці. */
const leftAt = (y, z) => { let lo = Math.PI / 2, hi = Math.PI; for (let i = 0; i < 24; i++) { const m = (lo + hi) / 2; shell(m, z)[1] > y ? (lo = m) : (hi = m); } return (lo + hi) / 2; };

/** Клаптик поверх корпусу: p(u,v) → [a, z], краї плавно сходять до нуля. */
const patch = (nu, nv, p, out, edge = 0.08, flip = false) => sheet(nu, nv, (u, v) => { const e = Math.min(u, 1 - u) / edge, f = Math.min(v, 1 - v) / edge, k = Math.min(1, e, f); return shell(...p(u, v), lerp(-0.6, out, Math.sqrt(clamp(k, 0, 1)))); }, { flip });
/** Стрічка сталої ширини вздовж кривої на корпусі — для швів. */
const seam = (n, p, width, out) => sheet(1, n, (u, v) => { const [x, z] = p(v), [x1, z1] = p(Math.min(1, v + 0.01)), [x0, z0] = p(Math.max(0, v - 0.01)), l = Math.hypot(x1 - x0, z1 - z0) || 1, o = (u - 0.5) * width; const X = x - (z1 - z0) / l * o, Z = z + (x1 - x0) / l * o; return shell(angleAt(X, Z), Z, out); }, {});

export function mouse(R) {
  const parts = [], add = (geo, o) => { const i = { mesh: R.mesh(geo), local: M.id(), ...o }; parts.push(i); return i; };
  const N = 90;
  const zs = (v) => -58 + 116 * (v < 0.5 ? v : 1 - ((1 - v) * 2) ** 1.8 / 2);
  const body = [add(sheet(N, 120, (u, v) => shell(u * Math.PI, zs(v)), { flip: true }), { body: 1, rough: 0.55, spec: 0.7 })];
  // Ніс: торець від контуру до середини, трохи скошений.
  body.push(add(sheet(N, 6, (u, v) => { const p = shell(u * Math.PI, -58); return [lerp(p[0], p[0] * 0.92, v), lerp(p[1], 0, v), p[2] + Math.sin(v * 1.57) * 5]; }, {}), { body: 1, rough: 0.5 }));
  // Центральний жолоб і те, що в ньому.
  const half = 4.7;
  add(sheet(8, 60, (u, v) => { const z = lerp(-58, -3.5, v), r = z > -3.5 - half ? Math.sqrt(Math.max(0, half ** 2 - (z + 3.5 + half) ** 2)) : half; return shell(angleAt(lerp(-r, r, u), z), z, 0.12); }, {}), { color: rgb('#0c0d10'), rough: 0.14, noShadow: true });
  add(sheet(10, 6, (u, v) => { const p = shell(angleAt(lerp(-half, half, u), -58), -58, 0.12); return [p[0], lerp(p[1], 2, v), p[2] - 0.12 + Math.sin(v * 1.57) * 4.6]; }, { flip: true }), { color: rgb('#0c0d10'), rough: 0.18, noShadow: true });
  const wheelY = shell(Math.PI / 2, -35)[1] - 6.2;
  const wheel = add(sheet(384, 14, (u, v) => { const t = u * 6.28319, s = (v - 0.5) * 2, r = 10.4 - Math.abs(s) ** 3 * 1.5 + (Math.abs(s) < 0.8 ? Math.sin(t * 48) * 0.32 : 0); return [s * 3.4, Math.cos(t) * r, Math.sin(t) * r]; }, { wrap: true, flip: true }), { color: rgb('#24262b'), rough: 0.55, local: M.move(0, wheelY, -35) });
  const oval = (zc, hx, hz) => (u, v) => { const t = u * 6.283, r = v; const z = zc + Math.sin(t) * hz * r; return [angleAt(Math.cos(t) * hx * r, z), z]; };
  const capsule = (zc, hx, hz, out) => sheet(32, 6, (u, v) => { const [a, z] = oval(zc, hx, hz)(u, Math.max(v, 0.001)); return shell(a, z, lerp(out, 0, v ** 4)); }, { wrap: true });
  const dpi = add(capsule(-17, 2.7, 5.2, 1.7), { color: rgb('#2c2e34'), rough: 0.35 });
  const led = add(capsule(-8, 0.9, 0.9, 0.35), { color: rgb('#3aa7ff'), emit: [0.1, 0.7, 1.4], noShadow: true });
  // Шви: від жолоба навскоси до боків і вздовж головних кнопок.
  const seams = [];
  for (const s of [-1, 1]) {
    seams.push(add(seam(40, (t) => [s * lerp(4.4, 30.2, t), lerp(-13, -2.5, t ** 0.9)], 0.55, 0.06), { seam: 1, rough: 0.8, noShadow: true }));
    seams.push(add(sheet(1, 40, (u, v) => shell((s > 0 ? 0.42 : Math.PI - 0.42) + (u - 0.5) * 0.022, lerp(-55, -2.5, v), 0.06), {}), { seam: 1, rough: 0.8, noShadow: true }));
  }
  const side = (z0, z1) => patch(26, 12, (u, v) => { const z = lerp(z0, z1, u), y = lerp(24.5, 19, v) - (z + 3) * -0.02; return [leftAt(y + smooth(-20, 14, z) * 1.6, z), z]; }, 1.7, 0.12);
  const front = add(side(-20.5, -4.5), { side: 1, rough: 0.3 }), rear = add(side(-3, 14), { side: 1, rough: 0.3 });
  // Знак на спинці.
  const logo = document.createElement('canvas');
  logo.width = logo.height = 256;
  const g = logo.getContext('2d');
  g.fillStyle = '#000'; g.fillRect(0, 0, 256, 256);
  g.strokeStyle = g.fillStyle = '#fff'; g.lineWidth = 44; g.beginPath(); g.arc(128, 128, 84, Math.PI * 0.42, Math.PI * 1.5); g.stroke();
  g.fillRect(138, 106, 96, 44); g.fillRect(190, 106, 44, 88);
  const mark = add(sheet(20, 20, (u, v) => { const z = 30 + (v - 0.5) * 15; return shell(angleAt((u - 0.5) * 15, z), z, 0.1); }, { }), { color: rgb('#8d9199'), rough: 0.25, metal: 0.8, tex: R.texture(logo), mask: true, noShadow: true });
  // Накладки, що підсвічують головні кнопки; вони ж — ділянки для кліку.
  const big = (s) => sheet(24, 30, (u, v) => { const z1 = lerp(-13, -2.5, u ** 0.9), z = lerp(-57, z1 - 0.5, v), x = lerp(5, Math.abs(shell(0.42, z)[0]) - 0.5, u); return shell(angleAt(s * x, z), z, 0.12); }, { flip: s < 0 });
  const over = { alpha: 0, color: [1, 1, 1], rough: 0.6, noShadow: true };
  const left = add(big(-1), { ...over }), right = add(big(1), { ...over });
  const at = (x, z) => shell(angleAt(x, z), z);
  return {
    parts, body, seams, sides: [front, rear], led, mark, overlays: [left, right],
    /** Ділянки кнопок у порядку пам'яті мишки: ліва, права, коліщатко, бічна задня, бічна передня, DPI. */
    zones: [left, right, wheel, rear, front, dpi],
    points: [at(-15, -38), at(15, -38), [0, wheelY + 10.4, -35], shell(leftAt(22, 6), 6, 1.7), shell(leftAt(21, -12), -12, 1.7), shell(Math.PI / 2, -17, 1.7)],
  };
}

// ── G325 ──

export function headset(R) {
  const parts = [], add = (geo, o) => { const i = { mesh: R.mesh(geo), local: M.id(), ...o }; parts.push(i); return i; };
  const CY = 55, HY = 47, HZ = 40;
  // Дуга: півеліпс угорі, прямі плечі до осей чашок.
  const arc = (t, inset = 0) => { const a = t * Math.PI; return [Math.cos(a) * (87 - inset), 84 + Math.sin(a) * (106 - inset), 0]; };
  const line = (t) => { const e = 0.13; return t < e ? [lerp(81, 87, smooth(0, 1, t / e)), lerp(CY - 4, 84, t / e), 0] : t > 1 - e ? [-lerp(81, 87, smooth(0, 1, (1 - t) / e)), lerp(CY - 4, 84, (1 - t) / e), 0] : arc((t - e) / (1 - 2 * e)); };
  const sweep = (curve, hw, ht, n, exp) => sheet(28, n, (u, v) => {
    const p = curve(v), q = V.sub(curve(Math.min(1, v + 0.004)), curve(Math.max(0, v - 0.004))), T = V.norm(q), N = [-T[1], T[0], 0], a = u * 6.28319, c = Math.cos(a), s = Math.sin(a);
    const z = Math.sign(c) * Math.abs(c) ** exp * hw(v), o = Math.sign(s) * Math.abs(s) ** exp * ht(v);
    return V.add(p, [N[0] * o, N[1] * o, z]);
  }, { wrap: true, uv: (p, u, v) => [u * 2, v * 9] });
  const bell = (v) => smooth(0.05, 0.35, v) * smooth(0.95, 0.65, v);
  add(sweep(line, (v) => lerp(9, 17, bell(v)), () => 2.6, 120, 0.45), { role: 'shell', rough: 0.45 });
  add(sweep((v) => arc(lerp(0.13, 0.87, v), 9.5), (v) => lerp(4, 17.5, Math.min(1, Math.min(v, 1 - v) * 14) ** 0.5), (v) => lerp(2, 7, Math.min(1, Math.min(v, 1 - v) * 14) ** 0.5), 90, 0.65), { role: 'cloth', rough: 0.95, spec: 0.3, weave: 16 });
  /** Профіль чашки плавною кривою через задані точки. */
  const curve = (p, n = 7) => p.slice(1).flatMap((b, i) => { const a = p[i], z = p[i - 1] ?? a, c = p[i + 2] ?? b; return [...Array(n)].map((_, j) => { const t = (j + (i ? 1 : 0)) / (n - (i ? 0 : 1)); return [0, 1].map((k) => 0.5 * (2 * a[k] + (b[k] - z[k]) * t + (2 * z[k] - 5 * a[k] + 4 * b[k] - c[k]) * t * t + (3 * a[k] - z[k] - 3 * b[k] + c[k]) * t ** 3)); }); });
  const oval = (x, s, ox = 0) => [...Array(168)].map((_, i) => { const a = i / 168 * 6.28319; return [x, CY + Math.sin(a) * HY * s + ox, Math.cos(a) * HZ * s]; });
  for (const s of [-1, 1]) {
    const f = { flip: s < 0 };
    const cloth = { ...f, uv: (p, u, v) => [u * 8, v * 2.4] };
    // Зовнішня чаша з уступом, далі тканинна подушка й темний динамік.
    add(loft(curve([[60, 0.95], [61, 0.985], [66, 1], [70, 0.99], [70.6, 0.955], [71.2, 0.95], [76, 0.86], [79, 0.7], [80.5, 0.5], [81, 0.3], [81, 0.01]]).map(([x, k]) => oval(s * x, k)), f), { role: 'shell', rough: 0.45 });
    add(loft(curve([[61, 0.93], [58, 1], [52, 1.035], [45, 1.03], [40, 0.985], [37.5, 0.9], [37, 0.81], [38.5, 0.72], [43, 0.65], [50, 0.62], [55, 0.62]]).map(([x, k]) => oval(s * x, k)), { ...cloth, flip: s > 0 }), { role: 'cloth', rough: 0.95, spec: 0.3, weave: 12 });
    add(loft([[53, 0.64], [53, 0.01]].map(([x, k]) => oval(s * x, k)), { flip: s > 0 }), { color: rgb('#17181b'), rough: 0.9, spec: 0.3 });
    // Вісь на зовнішньому боці та спіральний дріт біля плеча.
    add(loft([[79, 0.27], [84, 0.27], [84.8, 0.25], [85, 0.2], [85, 0.01]].map(([x, k]) => oval(s * x, k, -2)), f), { role: 'shell', rough: 0.4 });
    add(sheet(8, 130, (u, v) => { const t = v * 6 * 6.283, a = u * 6.283, r = 3 + Math.cos(a) * 0.9; return [s * (76 + Math.cos(t) * r), 97 + v * 20 + Math.sin(a) * 0.9, 2 + Math.sin(t) * r]; }, { wrap: true }), { role: 'accent', rough: 0.4 });
  }
  // Керування на ободі лівої чашки: живлення, Bluetooth, гучність, мікрофон, USB-C.
  const rim = (deg, hx, len, lift, o) => add(sheet(32, 6, (u, v) => {
    const t = u * 6.283, r = 1 - v, a = deg * Math.PI / 180 + Math.sign(Math.sin(t)) * Math.abs(Math.sin(t)) ** 0.7 * len * r / 43, n = V.norm([0, Math.sin(a) / HY, Math.cos(a) / HZ]), h = lift * (1 - r ** 6);
    return [-(66 + Math.sign(Math.cos(t)) * Math.abs(Math.cos(t)) ** 0.7 * hx * r), CY + Math.sin(a) * HY + n[1] * h, Math.cos(a) * HZ + n[2] * h];
  }, { wrap: true }), { rough: 0.4, noShadow: true, ...o });
  const power = rim(44, 2.2, 5, 1, { role: 'shell' });
  const bt = rim(27, 2.2, 2.6, 1, { role: 'shell' });
  const vol = rim(4, 2.4, 9.5, 1.5, { role: 'accent' });
  const mic = rim(-21, 2.4, 3.6, 1.1, { role: 'shell' });
  rim(-40, 1.6, 4.4, 0.35, { color: rgb('#101114') });
  const led = rim(55, 0.7, 0.7, 0.7, { color: rgb('#7dffb0'), emit: [0.2, 1.1, 0.45] });
  return { parts, controls: { power, bt, vol, mic }, led };
}
