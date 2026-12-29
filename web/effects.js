// Прев'ю ефектів F75 на сцені. Приблизне: характер руху й порядок швидкостей — за описом протоколу, не копія прошивки.
import { KEYS } from './data.js';

const ROWS = 6, COLS = 15;
const cell = (k) => [k.id % 6, Math.floor(k.id / 6)];
const CELLS = KEYS.map(cell);
const INDEX = new Map(KEYS.map((k, i) => [k.id, i]));
const GRID = new Map(CELLS.map(([r, c], i) => [r * 32 + c, i]));

export function hsv(h) {
  h = ((h % 1) + 1) % 1 * 6;
  const f = h % 1;
  return [[1, f, 0], [1 - f, 1, 0], [0, 1, f], [0, 1 - f, 1], [f, 0, 1], [1, 0, 1 - f]][Math.floor(h)];
}
/** Інтервал кроку ефекту, мс, за швидкостями 0–4. */
const STEP = { 2: [64, 54, 44, 34, 24], 3: [59, 50, 40, 30, 21], 4: [100, 68, 67, 35, 34], 5: [131, 131, 99, 67, 35], 7: [107, 104, 69, 36, 35], 8: [130, 130, 98, 66, 34], 10: [129, 97, 97, 65, 33], 11: [47, 41, 35, 29, 23], 12: [63, 56, 50, 47, 37], 13: [140, 107, 107, 74, 42], 15: [58, 50, 42, 34, 27], 16: [46, 36, 26, 16, 15.6], 17: [50, 40, 30, 20, 19] };
const FADES = new Set([4, 5, 7, 8, 10, 12, 13]);

export class Effects {
  out = KEYS.map(() => [0, 0, 0]);
  #ink = KEYS.map(() => [0, 0, 0]);
  #level = new Float32Array(KEYS.length);
  #rise = new Uint8Array(KEYS.length);
  #waves = [];
  #drops = [];
  #t = 0;
  #n = 0;
  #effect = -1;
  #snake = 0;

  press(id) {
    const i = INDEX.get(id);
    if (i === undefined) return;
    if (this.#effect === 12) this.#light(i);
    if (this.#effect === 4 || this.#effect === 7) this.#waves.push({ at: CELLS[i], r: 0 });
  }

  #light(i) {
    this.#ink[i] = this.multi ? hsv(Math.random()) : this.color;
    this.#level[i] = 1;
  }

  /** light: {effect, brightness 0–9, speed, slot, reverse}; color 0–1; colors — кольори клавіш. Повертає true, поки картинка рухається. */
  step(dt, light, color, colors) {
    const e = light.effect, k = light.brightness / 9;
    this.multi = light.slot === 7; this.color = color;
    if (e !== this.#effect) { this.#effect = e; this.#t = this.#n = this.#snake = 0; this.#waves = []; this.#drops = []; this.#level.fill(0); this.#rise.fill(0); }
    const put = (f) => KEYS.forEach((key, i) => { const c = f(CELLS[i][0], CELLS[i][1], i, key); this.out[i] = [c[0] * k, c[1] * k, c[2] * k]; });
    if (e === 0) { put(() => [0, 0, 0]); return false; }
    if (e === 21) { put((r, c, i, key) => colors.get(key.id) ?? [0, 0, 0]); return false; }
    if (e === 1) { put((r, c) => (this.multi ? hsv(Math.hypot(c - 7, (r - 2.5) * 1.6) / 15) : color)); return false; }
    const ms = STEP[e]?.[light.speed] ?? 50;
    this.#t += Math.min(dt, 0.2) * 1000;
    let steps = 0;
    while (this.#t >= ms) { this.#t -= ms; steps++; }
    const dir = light.reverse ? 1 : -1;
    const p = (this.#n += steps) + this.#t / ms, dim = (c, a) => [c[0] * a, c[1] * a, c[2] * a];
    if (e === 2) { const b = 0.5 - 0.5 * Math.cos(p / 100 * 6.283); put((r, c) => dim(this.multi ? hsv(c * 11 / 192) : color, b * b)); }
    if (e === 3) put(() => hsv(p / 192));
    if (e === 11) put((r, c) => (this.multi ? hsv((dir * p * 2 + c * 7) / 192) : dim(color, (0.5 + 0.5 * Math.cos((dir * p * 2 + c * 10) / 60 * 6.283)) ** 2)));
    if (e === 15) put((r, c) => hsv(Math.atan2((r - 2.5) * 1.3, c - 7) / 6.283 * 2 + dir * p / 128));
    if (e === 16) put((r) => hsv((dir * p + r * 25) / 192));
    if (e === 17) put((r, c) => hsv((-p * 2 + Math.hypot(c - 7, (r - 2.5) * 1.3) * 13) / 192));
    if (!FADES.has(e)) return true;
    for (let s = 0; s < steps; s++) this.#advance(e);
    const fade = dt / (e === 12 ? ms * 32 / 1000 : e === 13 ? 0.55 : 1.06);
    for (let i = 0; i < KEYS.length; i++) {
      if (this.#rise[i]) { this.#level[i] += fade; if (this.#level[i] >= 1) this.#rise[i] = 0; } else this.#level[i] = Math.max(0, this.#level[i] - fade);
    }
    put((r, c, i) => dim(this.#ink[i], this.#level[i]));
    return true;
  }

  #hit(r, c) {
    const i = GRID.get(r * 32 + c);
    if (i !== undefined) this.#light(i);
  }

  #advance(e) {
    if (e === 13 && this.#n % 6 === 0) this.#waves.push({ at: [this.#n % 12 ? 0 : ROWS - 1, 6], r: 0 });
    if (e === 5) this.#drops.push([0, Math.floor(Math.random() * COLS)]);
    for (const d of this.#drops) this.#hit(d[0]++, d[1]);
    this.#drops = this.#drops.filter((d) => d[0] < ROWS);
    for (const w of this.#waves) {
      const [r0, c0] = w.at;
      if (e === 4) { this.#hit(r0, c0 - w.r); this.#hit(r0, c0 + w.r); } else for (let r = 0; r < ROWS; r++) { const d = w.r - Math.abs(r - r0); if (d >= 0) { this.#hit(r, c0 - d); this.#hit(r, c0 + d); } }
      w.r++;
    }
    this.#waves = this.#waves.filter((w) => w.r < 22);
    if (e === 8) for (let t = 0; t < 2; t++) { const i = Math.floor(Math.random() * KEYS.length); if (!this.#level[i]) { this.#ink[i] = this.multi ? hsv(Math.random()) : this.color; this.#rise[i] = 1; } }
    if (e === 10) { const all = ROWS * COLS, s = this.#snake++ % (all * 2), n = s < all ? s : all * 2 - 1 - s, r = Math.floor(n / COLS), c = n % COLS; this.#hit(r, r % 2 ? COLS - 1 - c : c); }
  }
}
