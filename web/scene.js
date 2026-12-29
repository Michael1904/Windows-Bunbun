// Одна сцена на всі сторінки: перехід між ними — переліт камери.
import { Renderer, V, M } from './gl.js';
import { keyboard, mouse, headset, rgb, U, FRAME } from './models.js';
import { KEYS, KNOB, KNOB_AT, W, H, MOUSE_LOOKS, HEAD_LOOKS, STRIP_COLORS } from './data.js';
import { Effects, hsv } from './effects.js';

const BG = { day: rgb('#b4d6df'), night: rgb('#182035') };
/** Ставить предмет на стіл: зсув, поворот навколо y, нахил. */
const place = (x, y, z, ry = 0, rx = 0) => M.mul(M.move(x, y, z), M.mul(M.rot('y', ry), M.rot('x', rx)));

const TILT = 0.085;
const KB = place(0, 14 + Math.sin(TILT) * (FRAME.d / 2) + 1, 0, 0, TILT);
const MOUSE = place(228, 0, 18, -0.16);
const HEAD = place(-92, 0, -190, 0.42);

/** Напрям погляду (рискання, підйом), половини габаритів і середина предмета. */
const SHOTS = {
  overview: { yaw: 0.1, pitch: 0.72, box: [[-165, 0, 78], [165, 0, 78], [262, 0, 82], [262, 40, -40], [-165, 20, -80], [-180, 196, -190], [10, 196, -190]], fov: 0.42 },
  keyboard: { yaw: 0, pitch: 0.98, box: [[-163, 0, 74], [163, 0, 74], [-163, 26, -74], [163, 26, -74]], fov: 0.34 },
  mouse: { yaw: 0.42, pitch: 0.92, box: [[190, 0, 78], [266, 0, 78], [190, 38, -44], [266, 38, -44]], fov: 0.3 },
  headset: { yaw: 0.2, pitch: 0.2, box: [[-187, 0, -190], [3, 0, -190], [-187, 196, -190], [3, 196, -190]], fov: 0.34 },
  rules: { yaw: -0.25, pitch: 0.55, box: [[-165, 0, 78], [262, 0, 82], [262, 40, -40], [-165, 20, -80], [-180, 196, -190], [10, 196, -190]], fov: 0.42 },
};
/** Для кожної сторінки ховаємо сусідів, які лізуть у кадр. */
const VISIBLE = { overview: 'kmh', keyboard: 'k', mouse: 'm', headset: 'h', rules: 'kmh' };

export class Scene {
  constructor(canvas) {
    this.R = new Renderer(canvas);
    this.canvas = canvas;
    this.kb = keyboard(this.R); this.mouse = mouse(this.R); this.head = headset(this.R);
    this.fx = new Effects();
    this.floor = { mesh: this.R.mesh({ pos: [-3000, 0, -3000, 3000, 0, -3000, 3000, 0, 3000, -3000, 0, 3000], nor: [0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0], uv: [0, 0, 1, 0, 1, 1, 0, 1], idx: [0, 2, 1, 0, 3, 2] }), model: M.id(), ground: true };
    this.glow = new Uint8Array(this.R.glowW * this.R.glowH * 4);
    this.splats = this.#splats();
    this.down = new Map(); this.drag = [0, 0]; this.orbit = [0, 0]; this.cam = null;
    this.shot = 'overview'; this.theme = 'day'; this.night = 0; this.fade = { k: 1, m: 1, h: 1 };
    this.light = { effect: 16, brightness: 9, speed: 2, slot: 7, reverse: false, color: '#ffffff', strip: { mode: 1, color: 0, brightness: 4, speed: 1 } };
    this.colors = new Map(); this.tints = null; this.asleep = { k: false, m: false, h: false }; this.wired = true;
    this.hover = null; this.selected = null; this.stage = [0, 0, 1, 1]; this.t = 0; this.dirty = true;
    this.looks('black', 'black');
  }

  looks(m, h) {
    const base = rgb((MOUSE_LOOKS[m] ?? MOUSE_LOOKS.black)[1]), dark = m === 'black';
    for (const p of this.mouse.body) p.color = base;
    for (const p of this.mouse.seams) p.color = base.map((x) => x * (dark ? 0.25 : 0.45));
    for (const p of this.mouse.sides) { p.color = dark ? rgb('#3c3f46') : base.map((x) => x * 0.86); p.metal = dark ? 0.5 : 0; }
    const [, shell, cloth, accent] = HEAD_LOOKS[h] ?? HEAD_LOOKS.black;
    for (const p of this.head.parts) if (p.role) p.color = rgb({ shell, cloth, accent }[p.role]);
    this.dirty = true;
  }

  /** Внесок кожного діода в карту підсвітки. */
  #splats() {
    const { glowW: w, glowH: h } = this.R;
    return KEYS.map((k) => {
      const list = [], y = (k.y + 0.72) / H * h, x0 = (k.x + 0.5) / W * w, x1 = (k.x + k.w - 0.5) / W * w, s = w / W * 0.5;
      for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) {
        const dx = Math.max(x0 - i - 0.5, 0, i + 0.5 - x1), dy = (j + 0.5 - y) * (H / h) / (W / w), v = Math.exp(-(dx * dx + dy * dy) / (2 * s * s));
        if (v > 0.02) list.push(j * w + i, v);
      }
      return list;
    });
  }

  press(id) { this.down.set(id, 1); this.fx.press(id); this.dirty = true; }
  release(id) { this.down.set(id, 0); this.dirty = true; }
  rotate(dx, dy) { this.drag = [Math.max(-1.6, Math.min(1.6, this.drag[0] - dx * 0.006)), Math.max(-0.75, Math.min(0.62, this.drag[1] + dy * 0.006))]; this.dirty = true; }
  straighten() { this.drag = [0, 0]; this.dirty = true; }
  go(shot) { if (shot !== this.shot) { this.shot = shot; this.straighten(); } }

  /** Камера, з якої предмет щойно вміщається в сцену сторінки. */
  #target() {
    const s = SHOTS[this.shot], [l, t, r, b] = this.stage, aspect = this.canvas.width / this.canvas.height;
    const yaw = s.yaw + this.orbit[0], pitch = Math.max(0.05, Math.min(1.5, s.pitch + this.orbit[1]));
    // Рамку рахуємо без обертання користувача, щоб предмет не «дихав».
    const base = [Math.sin(s.yaw) * Math.cos(s.pitch), Math.sin(s.pitch), Math.cos(s.yaw) * Math.cos(s.pitch)], k = 1 / Math.tan(s.fov / 2);
    const mid = [0, 1, 2].map((i) => (Math.min(...s.box.map((p) => p[i])) + Math.max(...s.box.map((p) => p[i]))) / 2);
    let at = mid, dist = 800;
    for (let n = 0; n < 8; n++) {
      const view = M.look(V.add(at, V.mul(base, dist)), at);
      const P = s.box.map((p) => { const q = M.point(view, p); return [q[0] * k / aspect / -q[2], q[1] * k / -q[2]]; });
      const [x0, x1, y0, y1] = [Math.min(...P.map((p) => p[0])), Math.max(...P.map((p) => p[0])), Math.min(...P.map((p) => p[1])), Math.max(...P.map((p) => p[1]))];
      const inv = M.rigid(view), move = M.point(inv, [(x0 + x1) / 2 * dist * aspect / k, (y0 + y1) / 2 * dist / k, 0], 0);
      at = V.add(at, move);
      dist *= Math.max((x1 - x0) / 2 / (r - l), (y1 - y0) / 2 / (b - t));
    }
    const dir = [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)];
    return { at, dir, dist, fov: s.fov, sx: l + r - 1, sy: 1 - t - b };
  }

  resize() {
    const d = Math.min(devicePixelRatio || 1, 2), w = Math.round(this.canvas.clientWidth * d), h = Math.round(this.canvas.clientHeight * d);
    if (this.canvas.width !== w || this.canvas.height !== h) { this.canvas.width = w; this.canvas.height = h; this.dirty = true; }
  }

  /** Повертає true, якщо треба ще кадр. */
  frame(dt) {
    this.resize();
    if (!this.canvas.width || !this.canvas.height) return false;
    this.t += dt;
    let live = this.dirty;
    this.dirty = false;
    const ease = 1 - Math.exp(-dt * 7);
    const near = (a, b) => { if (Math.abs(a - b) < 0.0008 * Math.max(1, Math.abs(b))) return b; live = true; return a + (b - a) * ease; };
    this.orbit = this.orbit.map((x, i) => near(x, this.drag[i]));
    this.night = near(this.night, this.theme === 'night' ? 1 : 0);
    const T = this.#target(), C = (this.cam ??= structuredClone(T));
    for (const k of ['dist', 'fov', 'sx', 'sy']) C[k] = near(C[k], T[k]);
    C.at = C.at.map((x, i) => near(x, T.at[i])); C.dir = V.norm(C.dir.map((x, i) => near(x, T.dir[i])));

    const show = VISIBLE[this.shot], kbOn = show.includes('k');
    // Підсвітка
    const off = this.asleep.k, L = off ? { ...this.light, effect: 0 } : this.light;
    if (kbOn && this.fx.step(dt, L, rgb(L.color), this.colors)) live = true;
    const acc = new Float32Array(this.R.glowW * this.R.glowH * 3);
    KEYS.forEach((k, n) => { const c = this.fx.out[n]; if (c[0] + c[1] + c[2] < 0.004) return; const s = this.splats[n]; for (let i = 0; i < s.length; i += 2) for (let q = 0; q < 3; q++) acc[s[i] * 3 + q] += c[q] * s[i + 1]; });
    for (let i = 0; i < acc.length / 3; i++) for (let q = 0; q < 3; q++) this.glow[i * 4 + q] = Math.min(255, (acc[i * 3 + q] / (1 + acc[i * 3 + q] * 0.25)) * 210);
    // Світлова смуга
    const S = L.strip, sp = [32, 62, 200][S.speed] * this.t / 192, sb = off ? 0 : S.brightness / 4;
    const sc = S.mode === 0 ? [0, 0, 0] : S.mode < 3 ? hsv(-sp) : rgb(STRIP_COLORS[S.color]).map((x) => x * (S.mode === 4 ? 0.5 - 0.5 * Math.cos(sp * 6) : 1));
    this.kb.strip.emit = sc.map((x) => x * sb * 1.5);
    if (kbOn && !off && [1, 2, 4].includes(S.mode)) live = true;

    // Клавіші
    for (const [id, p] of this.kb.keys) {
      const to = this.down.get(id) ?? 0, now = p.d ?? 0;
      p.d = Math.abs(to - now) < 0.01 ? to : now + (to - now) * (1 - Math.exp(-dt * 32));
      if (p.d !== to) live = true;
      p.local = M.move(p.x, 2 - p.d * 2.6, p.z);
      const paint = this.tints?.get(id);
      p.tint = paint; p.tintA = 0.72;
      p.hi = this.selected === id ? [0.95, 0.55, 0.2] : this.hover === id && this.pickable ? [0.5, 0.42, 0.3] : null;
    }
    const knobHi = this.selected === KNOB ? [0.95, 0.55, 0.2] : this.hover === KNOB && this.pickable ? [0.4, 0.35, 0.25] : null;
    for (const p of this.kb.knob) p.hi = knobHi;
    for (const c of this.kb.cable) c.hidden = !this.wired || this.shot !== 'keyboard'; // на спільній сцені він лише плутався б між пристроями
    // Мишка
    this.mouse.zones.forEach((z, i) => {
      const on = this.shot === 'mouse' && (this.selected === 'm' + i ? 1 : this.hover === 'm' + i ? 0.55 : 0);
      if (i < 2) { z.alpha = on * 0.34; z.color = [0.93, 0.55, 0.22]; z.hidden = !on; } else z.hi = on ? [0.95 * on, 0.5 * on, 0.15 * on] : null;
    });
    this.mouse.led.emit = this.asleep.m ? [0, 0, 0] : [0.1, 0.7, 1.4];
    this.head.led.emit = this.asleep.h ? [0, 0, 0] : [0.2, 1.1, 0.45];

    const items = [this.floor], blobs = [];
    const group = (on, parts, m) => { if (on) for (const p of parts) { p.model = M.mul(m, p.local); items.push(p); } };
    group(kbOn, this.kb.parts, KB); group(show.includes('m'), this.mouse.parts, MOUSE); group(show.includes('h'), this.head.parts, HEAD);
    if (kbOn) blobs.push([0, 0, FRAME.w / 2 - 2, FRAME.d / 2 - 2, 0]);
    if (show.includes('m')) blobs.push([228, 20, 22, 46, 0.16]);
    if (show.includes('h')) for (const s of [-1, 1]) { const p = M.point(HEAD, [s * 58, 0, 0]); blobs.push([p[0], p[2], 12, 14, -0.42]); }
    while (blobs.length < 4) blobs.push([0, 0, 0, 0, 0]);
    items.sort((a, b) => (b.alpha ?? 1) - (a.alpha ?? 1));

    const eye = V.add(C.at, V.mul(C.dir, C.dist)), aspect = this.canvas.width / this.canvas.height;
    const proj = M.persp(C.fov, aspect, 20, 6000, C.sx, C.sy), view = M.look(eye, C.at);
    const wide = show === 'kmh';
    this.vp = M.mul(proj, view); this.eye = eye; this.view = view; this.proj = proj;
    this.R.draw(items, { proj, view, eye, light: V.norm([-0.5, 0.95, -0.28]), bg: V.mix(BG.day, BG.night, this.night), night: this.night, glow: this.glow, glowAmt: kbOn ? 1.15 : 0, kb: KB, blobs, center: wide ? [30, 30, -50] : show === 'k' ? [0, 0, 0] : show === 'm' ? [228, 10, 20] : [-92, 90, -190], reach: wide ? 330 : show === 'k' ? 200 : show === 'm' ? 90 : 190 });
    return live;
  }

  /** Точка світу → піксель CSS. */
  project(p) {
    const v = this.vp, w = v[3] * p[0] + v[7] * p[1] + v[11] * p[2] + v[15], q = M.point(v, p);
    return [(q[0] / w * 0.5 + 0.5) * this.canvas.clientWidth, (0.5 - q[1] / w * 0.5) * this.canvas.clientHeight];
  }
  buttonPoint(i) { return this.project(M.point(MOUSE, this.mouse.points[i])); }

  #ray(x, y) {
    const nx = x / this.canvas.clientWidth * 2 - 1, ny = 1 - y / this.canvas.clientHeight * 2, p = this.proj, inv = M.rigid(this.view);
    return V.norm(M.point(inv, [(nx + p[8]) / p[0], (ny + p[9]) / p[5], -1], 0));
  }

  /** Що під курсором: номер клавіші, 'm0'…'m5', або 'k' / 'm' / 'h' для пристрою. */
  pick(x, y) {
    if (!this.vp) return null;
    const d = this.#ray(x, y), show = VISIBLE[this.shot];
    let best = Infinity, hit = null;
    const local = (m) => { const i = M.rigid(m); return [M.point(i, this.eye), M.point(i, d, 0)]; };
    const box = (o, r, lo, hi, id) => {
      let a = 0, b = Infinity;
      for (let i = 0; i < 3; i++) { const t0 = (lo[i] - o[i]) / r[i], t1 = (hi[i] - o[i]) / r[i]; a = Math.max(a, Math.min(t0, t1)); b = Math.min(b, Math.max(t0, t1)); }
      if (a < b && a < best) { best = a; hit = id; }
    };
    if (show.includes('k')) {
      const [o, r] = local(KB);
      if (this.shot === 'keyboard') {
        for (const [id, p] of this.kb.keys) box(o, r, [p.x - p.half[0] * 0.92, 2, p.z - p.half[1] * 0.95], [p.x + p.half[0] * 0.92, p.h, p.z + p.half[1] * 0.85], id);
        const kx = (KNOB_AT[0] - W / 2) * U, kz = (KNOB_AT[1] - H / 2) * U;
        box(o, r, [kx - 9, 6, kz - 9], [kx + 9, 19, kz + 9], KNOB);
      } else box(o, r, [-163, -15, -73], [163, 12, 73], 'k');
    }
    if (show.includes('m')) {
      const [o, r] = local(MOUSE);
      if (this.shot === 'mouse') this.mouse.zones.forEach((z, i) => {
        const t = ray(z.mesh.geo, V.sub(o, [z.local[12], z.local[13], z.local[14]]), r);
        // Дрібні кнопки мають перевагу над великими накладками.
        if (t && t - (i > 1 ? 4 : 0) < best) { best = t - (i > 1 ? 4 : 0); hit = 'm' + i; }
      }); else box(o, r, [-30, 0, -57], [30, 38, 57], 'm');
    }
    if (show.includes('h') && this.shot !== 'headset') { const [o, r] = local(HEAD); box(o, r, [-88, 0, -40], [88, 192, 40], 'h'); }
    return hit;
  }
}

function ray({ pos, idx }, o, d) {
  let best = 0;
  const P = (i) => [pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]];
  for (let i = 0; i < idx.length; i += 3) {
    const a = P(idx[i]), e = V.sub(P(idx[i + 1]), a), f = V.sub(P(idx[i + 2]), a), h = V.cross(d, f), k = V.dot(e, h);
    if (Math.abs(k) < 1e-9) continue;
    const s = V.sub(o, a), u = V.dot(s, h) / k;
    if (u < 0 || u > 1) continue;
    const q = V.cross(s, e), v = V.dot(d, q) / k;
    if (v < 0 || u + v > 1) continue;
    const t = V.dot(f, q) / k;
    if (t > 0 && (!best || t < best)) best = t;
  }
  return best;
}
