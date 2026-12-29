import { Scene } from './scene.js';
import { KEYS, KNOB, keyOf, byCode, GROUPS, FACTORY, EFFECTS, STRIP_MODES, STRIP_COLORS, MODS, basicKeys, usageOf, usageName, ACTIONS, macroCode, actionTitle, MOUSE_BUTTONS, MOUSE_ACTIONS, mouseTitle, EQ_FREQ, EQ_PRESETS, MOUSE_LOOKS, HEAD_LOOKS } from './data.js';
import { rgb } from './models.js';

// ── Зв'язок із програмою ──
const host = window.chrome?.webview, waiting = new Map();
let nextId = 1;
function call(cmd, args) {
  if (!host) return Promise.reject(new Error('Сторінку відкрито поза програмою'));
  return new Promise((ok, fail) => { const id = nextId++; waiting.set(id, [ok, fail]); host.postMessage({ id, cmd, args }); });
}
host?.addEventListener('message', ({ data: m }) => {
  if (m.event === 'charge') { if (S.kb && m.data.battery != null) { Object.assign(S.kb, m.data); apply(); if (!busyHands()) render(); } return; }
  if (m.event) { S[m.event] = m.data; S.err[m.event] = null; apply(); if (!busyHands()) render(); return; }
  const w = waiting.get(m.id);
  if (!w) return;
  waiting.delete(m.id);
  if ('error' in m) w[1](Object.assign(new Error(m.error), { asleep: m.asleep })); else w[0](m.ok);
});

// ── Стан ──
const S = {
  page: 'overview', info: null, cfg: { theme: 'day', mouseLook: 'black', headLook: 'black', notify: true, lowBattery: 20, rules: [], eq: null },
  mouse: null, mem: null, memDraft: null, head: null, kb: null, err: { mouse: null, head: null, kb: null }, busy: null,
  tab: 'light', layer: 0, selected: null, brush: '#ff9d3c', paint: null, keysDraft: [{}, {}], macros: null, macro: 0, recording: null, eq: EQ_FREQ.map(() => 0), sure: null,
};
Object.assign(window, { S, call, go: (p) => go(p), openTab: (t) => openTab(t), apply: () => apply(), render: () => render() }); // для знімків --steps
const scene = window.scene = new Scene(document.getElementById('scene'));
const page = document.getElementById('page'), top = document.getElementById('top'), leaders = document.getElementById('leaders'), toastBox = document.getElementById('toast');
const copy = (x) => JSON.parse(JSON.stringify(x)), same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const busyHands = () => S.recording || page.querySelector('input:active, select:focus, input[type=text]:focus');

let toastTimer;
function toast(text, bad) {
  toastBox.textContent = text; toastBox.className = bad ? 'on bad' : 'on';
  clearTimeout(toastTimer); toastTimer = setTimeout(() => { toastBox.className = ''; }, bad ? 7000 : 2600);
}
/** Виконує команду, показує помилку, перемальовує. */
async function run(what, cmd, args, then) {
  S.busy = what; render();
  try { const r = await call(cmd, args); then?.(r); return true; }
  catch (e) { toast(e.message, true); return false; }
  finally { S.busy = null; apply(); render(); }
}
async function load(dev, cmd, then) {
  try { then(await call(cmd)); S.err[dev] = null; } catch (e) { S.err[dev] = e.message; }
  apply(); if (!busyHands()) render();
}
const loadMouse = () => load('mouse', 'mouse.state', (r) => { S.mouse = r; }).then(() => S.mouse && load('mouse', 'mouse.memory', (r) => { const clean = !S.memDraft || same(S.memDraft, S.mem); S.mem = r; if (clean) S.memDraft = copy(r); }));
const loadHead = () => load('head', 'head.state', (r) => { S.head = r; });
const loadKb = () => load('kb', 'kb.state', takeKb);
function takeKb(r) { const clean = !dirtyMacros(); S.kb = r; if (clean) S.macros = copy(r.macros); }
const dirtyMacros = () => S.kb?.macros && S.macros && !same(S.macros, S.kb.macros);
/** Програма питає перед тим, як звільнити сховане вікно. */
window.hasDrafts = () => !!(S.busy || S.recording || S.paint || S.keysDraft.some((d) => Object.keys(d).length) || S.memDraft && !same(S.memDraft, S.mem) || dirtyMacros());
const refresh = () => Promise.all([loadMouse(), loadHead(), loadKb()]);
const saveCfg = () => call('app.config', S.cfg).catch((e) => toast(e.message, true));

/** Переносить стан у сцену. */
function apply() {
  document.documentElement.dataset.theme = S.cfg.theme; scene.theme = S.cfg.theme;
  scene.looks(S.cfg.mouseLook, S.cfg.headLook);
  scene.asleep = { k: !S.kb || !!S.err.kb, m: !S.mouse || !!S.err.mouse, h: !S.head || !!S.err.head };
  scene.wired = !S.kb || S.kb.link === 'usb';
  if (S.kb) {
    scene.light = S.paint ? { ...S.kb.light, effect: 21, brightness: S.kb.light.effect === 21 ? S.kb.light.brightness : 9 } : S.kb.light;
    scene.colors = new Map(Object.entries(S.paint ?? S.kb.colors).map(([k, v]) => [+k, rgb(v)]));
  }
  scene.selected = S.page === 'keyboard' && S.tab === 'keys' ? S.selected : S.page === 'mouse' ? S.selected : null;
  scene.pickable = S.tab === 'keys' || S.tab === 'paint';
  scene.tints = null;
  if (S.page === 'keyboard' && S.tab === 'keys' && S.kb) {
    const now = codes(), base = S.layer ? S.kb.fn : S.kb.base;
    scene.tints = new Map(KEYS.filter((k) => now[k.id] !== base[k.id]).map((k) => [k.id, rgb('#eda45c')]));
  }
  scene.go(S.page === 'auto' ? 'rules' : S.page);
  scene.stage = { overview: [0.05, 0.12, 0.95, 0.84], keyboard: [0.09, 0.11, 0.91, 0.54], mouse: [0.2, 0.17, 0.52, 0.86], headset: [0.06, 0.16, 0.5, 0.9], auto: [0.03, 0.2, 0.5, 0.85] }[S.page];
  scene.dirty = true;
}

// ── DOM ──
function h(tag, attrs = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'value' || k === 'checked' || k === 'disabled' || k === 'selected') e[k] = v;
    else if (k === 'style') e.style.cssText = v;
    else if (v !== false && v != null) e.setAttribute(k, v === true ? '' : v);
  }
  e.append(...kids.flat(9).filter((x) => x != null && x !== false));
  return e;
}
const button = (text, click, o = {}) => h('button', { type: 'button', 'data-k': o.k ?? text, onclick: click, ...o }, text);
const field = (label, control, note) => h('label', { class: 'field' }, h('span', {}, label), control, note && h('small', {}, note));
/** Повзунок: preview під час руху, commit на відпусканні. */
function slider(label, { min, max, step = 1, value, show = String, preview, commit, k = label, disabled }) {
  const out = h('output', {}, show(value));
  const fill = (el) => el.style.setProperty('--f', ((el.value - min) / (max - min)) * 100 + '%');
  const el = h('input', { type: 'range', min, max, step, value, disabled, 'data-k': k, 'aria-label': label, oninput: (e) => { out.textContent = show(+e.target.value); fill(e.target); preview?.(+e.target.value); }, onchange: (e) => commit(+e.target.value) });
  el.value = value; fill(el);
  return h('label', { class: 'field slide' }, h('span', {}, label), out, el);
}
const segments = (label, list, now, pick) => h('div', { class: 'field' }, h('span', {}, label), h('div', { class: 'seg', role: 'group', 'aria-label': label }, list.map(([v, t]) => button(t, () => pick(v), { k: label + v, 'aria-pressed': String(v === now) }))));
const toggle = (label, on, set, note) => h('label', { class: 'toggle' }, h('input', { type: 'checkbox', role: 'switch', checked: !!on, 'data-k': label, onchange: (e) => set(e.target.checked) }), h('i'), h('span', {}, label, note && h('small', {}, note)));
/** Незворотна дія: перше натискання питає, друге виконує. */
const careful = (text, sure, act) => button(S.sure === text ? sure : text, () => { if (S.sure === text) { S.sure = null; act(); } else { S.sure = text; render(); setTimeout(() => { if (S.sure === text) { S.sure = null; render(); } }, 4000); } }, { k: text, class: S.sure === text ? 'danger' : 'plain' });
const choose = (groups, now, pick, title) => h('div', { class: 'choices' }, groups.map(([name, list]) => [h('h4', {}, name), h('div', { class: 'chips' }, list.map(([v, t]) => button(t, () => pick(v), { k: name + v, 'aria-pressed': String(v === now) })))]), title);

function chip(dev, name, target) {
  const st = S[dev], err = S.err[dev], b = st?.battery;
  const text = err && !st ? 'немає зв\'язку' : !st ? '…' : b != null ? b + '%' : st.link === 'usb' ? 'кабель' : '?';
  const low = b != null && b <= S.cfg.lowBattery && !st.charging;
  return h('button', { type: 'button', class: 'battery' + (low ? ' low' : '') + (err ? ' off' : ''), 'data-k': 'b' + dev, title: err ?? (dev === 'kb' && b == null ? 'Заряд F75 видно лише через 2.4 ГГц або Bluetooth' : name), onclick: () => go(target) },
    h('b', {}, name), h('span', { class: 'cell' }, h('i', { style: `width:${b ?? 0}%` })), h('span', {}, text + (st?.charging ? ' ⚡' : '')));
}
function renderTop() {
  const tabs = [['overview', 'Огляд'], ['keyboard', 'Клавіатура'], ['mouse', 'Мишка'], ['headset', 'Навушники'], ['auto', 'Автоматика']];
  top.replaceChildren(h('nav', {}, tabs.map(([id, t]) => button(t, () => go(id), { 'aria-current': S.page === id ? 'page' : false }))), h('div', { class: 'batteries' }, chip('kb', 'F75', 'keyboard'), chip('mouse', 'G305', 'mouse'), chip('head', 'G325', 'headset')));
}
function go(p) {
  if (S.page === p) return;
  S.page = p; S.selected = null; S.sure = null; stopRecording(); history.replaceState(null, '', '#' + p);
  apply(); render();
}
function render() {
  const f = document.activeElement?.dataset?.k, scroll = [...page.querySelectorAll('[data-scroll]')].map((e) => [e.dataset.scroll, e.scrollTop]);
  renderTop();
  page.className = S.page;
  page.replaceChildren(...[PAGES[S.page]()].flat().filter(Boolean));
  for (const [k, y] of scroll) { const e = page.querySelector(`[data-scroll="${k}"]`); if (e) e.scrollTop = y; }
  if (f) document.querySelector(`[data-k="${CSS.escape(f)}"]`)?.focus({ preventScroll: true });
  leaders.replaceChildren(); placeLabels();
}
const missing = (dev, text, retry) => h('section', { class: 'panel miss' }, h('h2', {}, text), h('p', {}, S.err[dev] ?? 'Читаю пристрій…'), S.err[dev] && button('Спробувати ще раз', retry, { class: 'main' }));

// ── Огляд ──
function overview() {
  const card = (dev, p, name, lines) => h('button', { type: 'button', class: 'card', 'data-k': 'card' + dev, onclick: () => go(p) }, h('b', {}, name), S[dev] ? lines().filter(Boolean).map((l) => h('span', {}, l)) : h('span', {}, S.err[dev] ?? 'Читаю…'));
  return h('div', { class: 'cards' },
    card('kb', 'keyboard', 'AULA F75', () => [EFFECTS.find((e) => e.id === S.kb.light.effect)?.name, { usb: 'Кабель', 2.4: '2.4 ГГц', bt: 'Bluetooth' }[S.kb.link] + (S.kb.battery != null ? `, ${S.kb.battery}%` : '')]),
    card('mouse', 'mouse', 'Logitech G305', () => [`${S.mouse.dpi} DPI, ${S.mouse.rate} Гц`, S.mouse.battery != null && `Батарейка ${S.mouse.battery}%`]),
    card('head', 'headset', 'Logitech G325', () => [S.head.battery != null && `Заряд ${S.head.battery}%${S.head.charging ? ', заряджаються' : ''}`, S.head.sidetone != null && (S.head.sidetone ? `Чутність себе ${S.head.sidetone}` : 'Себе не чути')]));
}

// ── Клавіатура ──
const setLight = (patch) => { S.kb.light = { ...S.kb.light, ...patch }; apply(); return run('light', 'kb.setLight', S.kb.light, (l) => { S.kb.light = l; S.kb.effects[l.effect] = { brightness: l.brightness, speed: l.speed, slot: l.slot, reverse: l.reverse }; if (l.slot < 7 && S.kb.palette[l.effect]) S.kb.palette[l.effect][l.slot] = l.color; }); };
const previewLight = (patch) => { scene.light = { ...scene.light, ...patch }; scene.dirty = true; };
const codes = () => ({ ...(S.layer ? S.kb.fn : S.kb.base), ...S.keysDraft[S.layer] });

function lightTab() {
  const l = S.kb.light, e = EFFECTS.find((x) => x.id === l.effect) ?? { name: 'Ефект ' + l.effect, color: 1, speed: 1 };
  const pick = (id) => { const p = S.kb.effects[id]; setLight({ effect: id, ...(p ?? { brightness: l.brightness || 9 }), ...(p && p.slot < 7 ? { color: S.kb.palette[id][p.slot] } : {}) }); };
  const pal = S.kb.palette[l.effect] ?? [];
  return h('div', { class: 'cols' },
    h('div', { class: 'wide' }, h('h3', {}, 'Ефект'), h('div', { class: 'chips' }, EFFECTS.map((x) => button(x.name, () => pick(x.id), { 'aria-pressed': String(x.id === l.effect) }))), e.tap && h('p', { class: 'note' }, 'Реагує на натискання. Натисни щось: сцена покаже те саме.')),
    h('div', {}, h('h3', {}, e.name),
      e.id !== 0 && slider('Яскравість', { min: 0, max: 9, value: l.brightness, preview: (v) => previewLight({ brightness: v }), commit: (v) => setLight({ brightness: v }) }),
      e.speed && slider('Швидкість', { min: 0, max: 4, value: l.speed, show: (v) => v + 1, preview: (v) => previewLight({ speed: v }), commit: (v) => setLight({ speed: v }) }),
      e.color && h('div', { class: 'field' }, h('span', {}, 'Колір'), h('div', { class: 'swatches' }, pal.map((c, i) => h('button', { type: 'button', style: `background:${c}`, 'data-k': 'slot' + i, 'aria-label': 'Колір ' + (i + 1), 'aria-pressed': String(l.slot === i), onclick: () => setLight({ slot: i, color: c }) })), h('button', { type: 'button', class: 'rainbow', 'data-k': 'slot7', 'aria-label': 'Різнобарвний', 'aria-pressed': String(l.slot === 7), onclick: () => setLight({ slot: 7 }) }),
        l.slot < 7 && h('input', { type: 'color', value: l.color, 'data-k': 'slotcolor', 'aria-label': 'Змінити вибраний колір', oninput: (ev) => previewLight({ color: ev.target.value }), onchange: (ev) => setLight({ color: ev.target.value }) }))),
      e.reverse && toggle('Навпаки', l.reverse, (v) => setLight({ reverse: v })),
      e.id === 21 && button('Розфарбувати клавіші', () => openTab('paint'), { class: 'main' })),
    h('div', {}, h('h3', {}, 'Світлова смуга'),
      segments('Режим', STRIP_MODES.map((t, i) => [i, t]), l.strip.mode, (v) => setLight({ strip: { ...l.strip, mode: v } })),
      l.strip.mode > 0 && slider('Яскравість смуги', { min: 0, max: 4, value: l.strip.brightness, preview: (v) => previewLight({ strip: { ...l.strip, brightness: v } }), commit: (v) => setLight({ strip: { ...l.strip, brightness: v } }) }),
      [1, 2, 4].includes(l.strip.mode) && slider('Швидкість смуги', { min: 0, max: 2, value: l.strip.speed, show: (v) => v + 1, commit: (v) => setLight({ strip: { ...l.strip, speed: v } }) }),
      l.strip.mode > 2 && h('div', { class: 'field' }, h('span', {}, 'Колір смуги'), h('div', { class: 'swatches' }, STRIP_COLORS.map((c, i) => h('button', { type: 'button', style: `background:${c}`, 'data-k': 'strip' + i, 'aria-label': 'Колір смуги ' + (i + 1), 'aria-pressed': String(l.strip.color === i), onclick: () => setLight({ strip: { ...l.strip, color: i } }) }))))));
}
function paintKey(id) {
  if (!keyOf.has(id) || S.paint?.[id] === S.brush) return;
  S.paint = { ...(S.paint ?? S.kb.colors), [id]: S.brush }; apply();
}
function paintTab() {
  const fill = (ids) => { S.paint = { ...(S.paint ?? S.kb.colors), ...Object.fromEntries(ids.map((i) => [i, S.brush])) }; apply(); render(); };
  const inks = ['#ffffff', '#ff9d3c', '#ff4d4d', '#ff6fb5', '#9b6bff', '#3f7bff', '#35d0ff', '#3ddc84', '#ffe14d', '#000000'];
  return h('div', { class: 'cols' },
    h('div', {}, h('h3', {}, 'Пензель'), h('div', { class: 'swatches big' }, inks.map((c) => h('button', { type: 'button', style: `background:${c}`, 'data-k': 'ink' + c, 'aria-label': c === '#000000' ? 'Без світла' : c, 'aria-pressed': String(S.brush === c), onclick: () => { S.brush = c; render(); } })), h('input', { type: 'color', value: S.brush, 'data-k': 'inkpick', 'aria-label': 'Свій колір', onchange: (e) => { S.brush = e.target.value; render(); } })), h('p', { class: 'note' }, 'Клацай або веди по клавішах. Правою кнопкою обертай сцену.')),
    h('div', {}, h('h3', {}, 'Залити групу'), h('div', { class: 'chips' }, GROUPS.map(([n, ids]) => button(n, () => fill(ids))))),
    h('div', { class: 'end' }, h('h3', {}, 'Запис'), S.paint ? h('div', { class: 'row' }, button('Записати кольори', () => run('paint', 'kb.colors', S.paint, (r) => { takeKb(r); S.paint = null; toast('Кольори в клавіатурі'); }), { class: 'main' }), button('Скасувати', () => { S.paint = null; apply(); render(); }, { class: 'plain' })) : h('p', { class: 'note' }, 'Змін немає. Після запису ввімкнеться ефект «Свої кольори».')));
}
const setKey = (code) => {
  const base = (S.layer ? S.kb.fn : S.kb.base)[S.selected], d = { ...S.keysDraft[S.layer] };
  if (code === base) delete d[S.selected]; else d[S.selected] = code;
  S.keysDraft[S.layer] = d; apply(); render();
};
function keysTab() {
  const now = codes(), id = S.selected, k = keyOf.get(id), code = now[id], n = Object.keys(S.keysDraft[0]).length + Object.keys(S.keysDraft[1]).length;
  const plain = code != null && code >>> 24 === 0, mods = plain ? code >> 16 & 255 : 0, usage = plain ? code >> 8 & 255 || code & 255 : 0;
  const compose = (m, u) => setKey((m << 16 | u) >>> 0);
  const saved = S.kb.macros ?? [];
  return h('div', { class: 'cols' },
    h('div', {}, segments('Шар', [[0, 'Звичайний'], [1, 'Разом із Fn']], S.layer, (v) => { S.layer = v; apply(); render(); }),
      k ? h('div', { class: 'picked' }, h('b', {}, k.legend.replace('\n', ' ')), h('span', {}, actionTitle(code, saved)), h('div', { class: 'row' }, code !== (FACTORY[S.layer][id] ?? 0) && button('Як із заводу', () => setKey(FACTORY[S.layer][id] ?? 0), { class: 'plain' }), code !== 0 && button('Вимкнути', () => setKey(0), { class: 'plain' }))) : h('p', { class: 'note' }, 'Вибери клавішу на сцені.'),
      n > 0 && h('div', { class: 'row' }, button(`Записати (${n})`, saveKeys, { class: 'main', k: 'savekeys' }), button('Скасувати', () => { S.keysDraft = [{}, {}]; apply(); render(); }, { class: 'plain' }))),
    k && h('div', {}, h('h3', {}, 'Клавіша або сполучення'), h('div', { class: 'chips' }, MODS.map((m, i) => button(m, () => compose(mods ^ (1 << i), usage), { 'aria-pressed': String(!!(mods & (1 << i))) }))),
      field('Клавіша', h('select', { 'data-k': 'usage', onchange: (e) => { const v = +e.target.value; e.target.blur(); compose(mods, v); } }, h('option', { value: 0, selected: !usage }, 'без клавіші'), basicKeys.map(([u, t]) => h('option', { value: u, selected: u === usage }, t)))),
      saved.length > 0 && choose([['Макроси, один раз', saved.map((m, i) => [macroCode(i, 1, 1), m.name || 'Макрос ' + (i + 1)])], ['Поки тримаю', saved.map((m, i) => [macroCode(i, 2, 1), m.name || 'Макрос ' + (i + 1)])]], code, setKey)),
    k && h('div', { class: 'wide scroll', 'data-scroll': 'act' }, choose(ACTIONS, code, setKey)));
}
function saveKeys() {
  const layers = Object.fromEntries(S.keysDraft.map((d, i) => [i, d]).filter(([, d]) => Object.keys(d).length));
  run('keys', 'kb.keys', layers, (r) => { takeKb(r); S.keysDraft = [{}, {}]; toast('Призначення в клавіатурі'); });
}
function stopRecording() { if (!S.recording) return; S.recording = null; }
function macroTab() {
  if (!S.kb.macros) return h('p', { class: 'note' }, 'У клавіатурі макроси, яких цей редактор не розуміє. Щоб їх не зіпсувати, редагування вимкнено.');
  const m = S.macros[S.macro];
  const used = (i) => [...S.kb.base, ...S.kb.fn].some((c) => c >>> 24 === 3 && (c & 255) === i);
  const lastUsed = used(S.macros.length - 1);
  return h('div', { class: 'cols' },
    h('div', {}, h('h3', {}, 'Макроси'), h('div', { class: 'chips' }, S.macros.map((x, i) => button(x.name || 'Макрос ' + (i + 1), () => { stopRecording(); S.macro = i; render(); }, { k: 'macro' + i, 'aria-pressed': String(i === S.macro) })), button('Новий', () => { S.macros.push({ name: 'Макрос ' + (S.macros.length + 1), steps: [] }); S.macro = S.macros.length - 1; render(); }, { class: 'plain' })),
      // Призначення посилаються на номер макросу, тож видаляємо лише останній.
      S.macros.length > 0 && h('div', { class: 'row' }, button('Видалити останній', () => { stopRecording(); S.macros.pop(); S.macro = Math.max(0, S.macros.length - 1); render(); }, { class: 'plain', disabled: lastUsed, title: lastUsed ? 'Він призначений на клавішу' : false })),
      dirtyMacros() && h('div', { class: 'row' }, button('Записати макроси', () => { stopRecording(); run('macros', 'kb.macros', S.macros, (r) => { S.kb = r; S.macros = copy(r.macros); toast('Макроси в клавіатурі'); }); }, { class: 'main' }), button('Скасувати', () => { stopRecording(); S.macros = copy(S.kb.macros); S.macro = 0; render(); }, { class: 'plain' })), h('p', { class: 'note' }, 'На клавішу макрос ставиться у вкладці «Призначення».')),
    m && h('div', { class: 'wide' }, field('Назва', h('input', { type: 'text', maxlength: 15, value: m.name, 'data-k': 'mname', onchange: (e) => { m.name = e.target.value; render(); } })),
      h('div', { class: 'row' }, button(S.recording ? 'Зупинити запис' : 'Записати натискання', () => { if (S.recording) stopRecording(); else { m.steps = []; S.recording = { at: 0, held: new Set() }; } render(); document.activeElement?.blur(); }, { k: 'rec', class: S.recording ? 'danger' : 'main' }), m.steps.length > 0 && button('Паузи по 20 мс', () => { m.steps.forEach((s) => { s.delay = 20; }); render(); }, { class: 'plain' })),
      h('div', { class: 'steps scroll', 'data-scroll': 'steps' }, m.steps.length ? m.steps.map((s) => h('span', { class: s.down ? 'down' : 'up' }, (s.down ? '↓ ' : '↑ ') + usageName(s.key), h('small', {}, s.delay + ' мс'))) : h('p', { class: 'note' }, S.recording ? 'Натискай клавіші, я слухаю.' : 'Порожньо.'))));
}
function moreTab() {
  const l = S.kb.light;
  return h('div', { class: 'cols' },
    h('div', {}, h('h3', {}, 'Сон і відгук'), slider('Засинати через', { min: 0, max: 1800, step: 30, value: Math.min(l.sleep, 1800), show: (v) => (v ? (v < 60 ? v + ' с' : +(v / 60).toFixed(1) + ' хв') : 'ніколи'), commit: (v) => setLight({ sleep: v }) }),
      slider('Антидеренчання', { min: 1, max: 5, value: l.debounce, show: (v) => v + ' мс', commit: (v) => setLight({ debounce: v }) }), h('p', { class: 'note' }, 'Менше — швидший відгук. Якщо клавіша спрацьовує двічі, додай 1–2 мс.')),
    h('div', {}, h('h3', {}, 'Резервна копія'), h('p', {}, S.info?.backup ? 'Стан до першої зміни збережено на цьому ПК.' : 'Копія створиться сама перед першою зміною.'), S.info?.backup && careful('Повернути все, як було', 'Точно повернути?', () => run('restore', 'kb.restore', null, (r) => { S.paint = null; S.keysDraft = [{}, {}]; S.kb = r; S.macros = copy(r.macros); toast('Клавіатуру повернуто'); }))));
}
const TABS = { light: ['Підсвітка', lightTab], paint: ['Свої кольори', paintTab], keys: ['Призначення', keysTab], macros: ['Макроси', macroTab], more: ['Інше', moreTab] };
function openTab(t) { stopRecording(); S.tab = t; S.selected = null; S.sure = null; apply(); render(); if (t === 'more') call('app.info').then((i) => { S.info = i; render(); }); }
function keyboardPage() {
  if (!S.kb) return missing('kb', 'AULA F75', loadKb);
  return h('section', { class: 'panel dock', 'aria-busy': String(!!S.busy) }, h('div', { class: 'tabs' }, Object.entries(TABS).map(([id, [t]]) => button(t, () => openTab(id), { k: 'tab' + id, 'aria-pressed': String(S.tab === id) })), S.busy && h('em', {}, S.kb.link === 'usb' ? 'Записую…' : 'Записую… Якщо клавіатура спить, натисни на ній клавішу'), S.err.kb && h('em', { class: 'bad' }, S.err.kb)), h('div', { class: 'body', 'data-scroll': 'dock' }, TABS[S.tab][1]()));
}

// ── Мишка ──
function mousePage() {
  if (!S.mouse) return missing('mouse', 'Logitech G305', loadMouse);
  const s = S.mouse, d = S.memDraft, dirty = d && !same(d, S.mem), sel = typeof S.selected === 'string' ? +S.selected[1] : null;
  const edit = (f) => { f(d); render(); };
  const label = (i) => h('button', { type: 'button', class: 'callout c' + i, 'data-i': i, 'data-k': 'call' + i, 'aria-pressed': String(sel === i), onclick: () => { S.selected = sel === i ? null : 'm' + i; apply(); render(); } }, h('small', {}, MOUSE_BUTTONS[i]), h('b', {}, mouseTitle(d.buttons[i])));
  // Логарифмічна шкала: різниця 400/800 відчувається як 1600/3200.
  const pos = (v) => Math.round(Math.log(v / 200) / Math.log(60) * 1000), dpi = (p) => Math.round(200 * 60 ** (p / 1000) / 50) * 50;
  return [d && h('div', { class: 'callouts' }, [0, 4, 3, 2, 1, 5].map(label)),
    h('section', { class: 'panel side', 'aria-busy': String(!!S.busy), 'data-scroll': 'side' },
      S.info?.ghub && h('p', { class: 'warn' }, 'Працює G HUB. Він може повертати свої DPI, тож закрий його, якщо зміни не тримаються.'),
      sel != null && d ? [h('header', {}, h('h2', {}, MOUSE_BUTTONS[sel]), button('Готово', () => { S.selected = null; apply(); render(); }, { class: 'plain' })), choose(MOUSE_ACTIONS, d.buttons[sel], (v) => edit((x) => { x.buttons[sel] = v; }))]
        : [h('h2', {}, 'Чутливість'), slider('Зараз', { min: 0, max: 1000, value: pos(s.dpi), show: (p) => dpi(p) + ' DPI', commit: (p) => run('dpi', 'mouse.dpi', dpi(p), (r) => { S.mouse = r; }) }), h('p', { class: 'note' }, 'Діє, доки мишка не засне або не перемкнеться рівень.'),
          d && [h('h3', {}, 'Рівні в пам\'яті мишки'), d.levels.map((v, i) => h('div', { class: 'level' }, slider(`Рівень ${i + 1}`, { min: 0, max: 1000, value: pos(v), show: (p) => dpi(p), commit: (p) => edit((x) => { x.levels[i] = dpi(p); }) }), h('div', { class: 'row' }, button('стартовий', () => edit((x) => { x.default = i; }), { k: 'def' + i, 'aria-pressed': String(d.default === i) }), button('поки тримаю', () => edit((x) => { x.shift = i; }), { k: 'shift' + i, 'aria-pressed': String(d.shift === i) }), d.levels.length > 1 && button('прибрати', () => edit((x) => { x.levels.splice(i, 1); const fix = (n) => Math.min(n > i ? n - 1 : n, x.levels.length - 1); x.default = fix(x.default); x.shift = fix(x.shift); }), { k: 'del' + i })))),
            d.levels.length < 5 && button('Додати рівень', () => edit((x) => x.levels.push(Math.min(12000, x.levels.at(-1) * 2))), { class: 'plain' }),
            segments('Опитування', [125, 250, 500, 1000].map((r) => [r, r + ' Гц']), d.rate, (v) => edit((x) => { x.rate = v; })), h('p', { class: 'note' }, '1000 Гц точніше, 250 Гц довше тримає батарейку.')]],
      h('footer', {}, dirty ? [button(S.busy ? 'Записую…' : 'Записати в мишку', () => run('mem', 'mouse.setMemory', d, (r) => { S.mem = r; S.memDraft = copy(r); toast('Записано в мишку й перевірено'); if (S.info) S.info.mouseBackup = true; }), { k: 'savemem', class: 'main', disabled: !!S.busy }), button('Скасувати', () => { S.memDraft = copy(S.mem); render(); }, { class: 'plain' })] : S.mem && !S.mem.factory && [S.info?.mouseBackup && careful('Повернути, як було', 'Точно повернути?', () => run('mrestore', 'mouse.restore', null, (r) => { S.mem = r; S.memDraft = copy(r); toast('Пам\'ять мишки повернуто'); })), careful('Заводський профіль', 'Точно повернути?', () => run('factory', 'mouse.factory', null, (r) => { S.mem = r; S.memDraft = copy(r); toast('Діє заводський профіль'); }))], S.err.mouse && h('p', { class: 'note bad' }, S.err.mouse)))];
}
/** Підписи кнопок мишки: лінія від картки до самої кнопки. */
function placeLabels() {
  if (S.page !== 'mouse') return;
  const list = [...page.querySelectorAll('.callout')];
  if (leaders.childElementCount !== list.length * 2) leaders.replaceChildren(...list.flatMap(() => ['path', 'circle'].map((t) => document.createElementNS('http://www.w3.org/2000/svg', t))));
  list.forEach((el, n) => {
    const [x, y] = scene.vp ? scene.buttonPoint(+el.dataset.i) : [0, 0], r = el.getBoundingClientRect(), left = r.left + r.width / 2 < x, ex = left ? r.right : r.left, ey = r.top + r.height / 2;
    leaders.children[n * 2].setAttribute('d', `M${ex} ${ey} H${ex + (left ? 18 : -18)} L${x} ${y}`);
    const c = leaders.children[n * 2 + 1]; c.setAttribute('cx', x); c.setAttribute('cy', y); c.setAttribute('r', 4);
  });
}

// ── Навушники ──
function headsetPage() {
  if (!S.head) return missing('head', 'Logitech G325', loadHead);
  const s = S.head, set = (cmd, v) => run(cmd, 'head.' + cmd, v, (r) => { S.head = r; });
  const sendEq = () => run('eq', 'head.eq', S.eq.map((g, i) => ({ freq: EQ_FREQ[i], gain: g, q: 0.688 })), () => { S.cfg.eq = S.eq.map((g, i) => ({ freq: EQ_FREQ[i], gain: g, q: 0.688 })); });
  const hz = (f) => (f < 1000 ? f : f / 1000 + 'k');
  return h('section', { class: 'panel side big', 'aria-busy': String(!!S.busy), 'data-scroll': 'side' },
    h('h2', {}, s.battery != null ? `Заряд ${s.battery}%` : 'Навушники', s.charging && h('small', {}, ' заряджаються')), S.err.head && h('p', { class: 'note bad' }, S.err.head),
    h('h3', {}, 'Еквалайзер'), h('div', { class: 'chips' }, EQ_PRESETS.map(([n, g]) => button(n, () => { S.eq = [...g]; sendEq(); }, { 'aria-pressed': String(same(g, S.eq)) }))),
    h('div', { class: 'eq' }, S.eq.map((g, i) => { const out = h('output', {}, g > 0 ? '+' + g : g); return h('label', {}, out, h('input', { type: 'range', min: -6, max: 6, step: 0.5, value: g, 'data-k': 'eq' + i, 'aria-label': hz(EQ_FREQ[i]) + ' Гц', oninput: (e) => { out.textContent = (e.target.value > 0 ? '+' : '') + e.target.value; }, onchange: (e) => { S.eq[i] = +e.target.value; sendEq(); } }), h('span', {}, hz(EQ_FREQ[i]))); })),
    h('p', { class: 'note' }, S.cfg.eq ? 'Показано останнє, що надіслала ця програма.' : 'Навушники не повідомляють поточний еквалайзер. Він зміниться, щойно посунеш смугу чи вибереш пресет.'),
    h('h3', {}, 'Мікрофон'),
    s.sidetone != null && slider('Чути себе', { min: 0, max: 9, value: s.sidetone, show: (v) => v || 'вимкнено', commit: (v) => set('sidetone', v) }),
    s.noiseReduction != null && toggle('Приглушувати шум', s.noiseReduction, (v) => set('noise', v), 'Для мікрофона'),
    h('h3', {}, 'Інше'),
    s.limiter != null && toggle('Обмежувач гучності', s.limiter, (v) => set('limiter', v)),
    s.sleep != null && segments('Вимикатися самі', [...new Set([0, 5, 15, 30, 60, s.sleep])].sort((a, b) => a - b).map((v) => [v, v ? v + ' хв' : 'ніколи']), s.sleep, (v) => set('sleep', v)));
}

// ── Автоматика ──
function autoPage() {
  const c = S.cfg, set = (p) => { Object.assign(c, p); saveCfg(); apply(); render(); };
  const rule = (i, p) => set({ rules: c.rules.map((r, n) => (n === i ? { ...r, ...p } : r)) });
  const look = (label, all, now, key) => h('div', { class: 'field' }, h('span', {}, label), h('div', { class: 'swatches' }, Object.entries(all).map(([id, [t, col]]) => h('button', { type: 'button', style: `background:${col}`, title: t, 'aria-label': t, 'data-k': key + id, 'aria-pressed': String(now === id), onclick: () => set({ [key]: id }) }))));
  return h('section', { class: 'panel side big', 'data-scroll': 'side' },
    h('h2', {}, 'DPI для програм'), h('p', { class: 'note' }, 'Поки програма на передньому плані, мишка має свій DPI. Потім повертається попередній.'),
    c.rules.map((r, i) => h('div', { class: 'rule' }, h('input', { type: 'text', value: r.exe, placeholder: 'game.exe', 'aria-label': 'Файл програми', 'data-k': 'exe' + i, onchange: (e) => { let v = e.target.value.trim().split(/[\\/]/).pop(); if (v && !/\.exe$/i.test(v)) v += '.exe'; rule(i, { exe: v }); } }), h('input', { type: 'number', min: 200, max: 12000, step: 50, value: r.dpi, 'aria-label': 'DPI', 'data-k': 'rdpi' + i, onchange: (e) => rule(i, { dpi: Math.min(12000, Math.max(200, Math.round(e.target.value / 50) * 50 || 800)) }) }), button('Прибрати', () => set({ rules: c.rules.filter((_, n) => n !== i) }), { k: 'rdel' + i, class: 'plain' }))),
    button('Додати програму', () => set({ rules: [...c.rules, { exe: '', dpi: 800 }] }), { class: 'plain' }),
    h('h2', {}, 'Заряд'), toggle('Нагадувати, коли сідає', c.notify, (v) => set({ notify: v })), c.notify && slider('Поріг', { min: 5, max: 50, step: 5, value: c.lowBattery, show: (v) => v + '%', commit: (v) => set({ lowBattery: v }) }),
    h('h2', {}, 'Програма'), toggle('Запускати з Windows', S.info?.autostart, (v) => call('app.autostart', v).then((r) => { S.info.autostart = r; render(); }, (e) => toast(e.message, true)), 'Тихо, у треї'),
    segments('Сцена', [['day', 'День'], ['night', 'Ніч']], c.theme, (v) => set({ theme: v })), look('Моя G305', MOUSE_LOOKS, c.mouseLook, 'mouseLook'), look('Мої G325', HEAD_LOOKS, c.headLook, 'headLook'));
}
const PAGES = { overview, keyboard: keyboardPage, mouse: mousePage, headset: headsetPage, auto: autoPage };

// ── Клавіатура й курсор ──
addEventListener('keydown', (e) => {
  const u = usageOf(e.code), k = byCode.get(e.code);
  if (S.recording) {
    e.preventDefault();
    if (e.repeat || u === undefined) return;
    step(u, true); return;
  }
  if (e.repeat) return;
  if (k) scene.press(k.id);
  if (/^(F\d+|Alt.*|Tab)$/.test(e.code) && e.code !== 'Tab') e.preventDefault();
});
addEventListener('keyup', (e) => {
  const k = byCode.get(e.code), u = usageOf(e.code);
  if (k) scene.release(k.id);
  if (S.recording && u !== undefined) { e.preventDefault(); if (S.recording.held.has(u)) step(u, false); }
});
function step(key, down) {
  const r = S.recording, now = performance.now(), m = S.macros[S.macro];
  // Пауза належить кроку, після якого вона триває.
  if (m.steps.length) m.steps.at(-1).delay = Math.min(60000, Math.round(now - r.at));
  m.steps.push({ key, down, delay: 10 }); r.at = now; down ? r.held.add(key) : r.held.delete(key);
  render();
}
addEventListener('blur', () => { for (const k of KEYS) if (scene.down.get(k.id)) scene.release(k.id); });

const canvas = scene.canvas;
let grab = null;
canvas.addEventListener('pointerdown', (e) => {
  const hit = scene.pick(e.clientX, e.clientY), painting = S.page === 'keyboard' && S.tab === 'paint' && e.button === 0 && typeof hit === 'number';
  document.activeElement?.blur(); canvas.setPointerCapture(e.pointerId);
  grab = { x: e.clientX, y: e.clientY, moved: 0, hit, painting, button: e.button };
  if (painting) paintKey(hit);
});
canvas.addEventListener('pointermove', (e) => {
  if (grab) {
    const [dx, dy] = [e.clientX - grab.x, e.clientY - grab.y];
    [grab.x, grab.y] = [e.clientX, e.clientY]; grab.moved += Math.abs(dx) + Math.abs(dy);
    if (grab.painting) { const p = scene.pick(e.clientX, e.clientY); if (typeof p === 'number') paintKey(p); } else if (grab.moved > 4) scene.rotate(dx, dy);
    return;
  }
  const hit = scene.pick(e.clientX, e.clientY);
  if (hit !== scene.hover) { scene.hover = hit; scene.dirty = true; }
  canvas.style.cursor = hit != null && (S.page !== 'keyboard' || (scene.pickable && hit !== KNOB)) ? 'pointer' : 'grab';
});
canvas.addEventListener('pointerup', () => {
  const g = grab; grab = null;
  if (!g) return;
  if (g.painting) return render();
  if (g.moved > 4 || g.button !== 0 || g.hit == null) return;
  if ('kmh'.includes(g.hit)) return go({ k: 'keyboard', m: 'mouse', h: 'headset' }[g.hit]);
  if (S.page === 'keyboard' && S.tab === 'keys' && keyOf.has(g.hit)) S.selected = S.selected === g.hit ? null : g.hit;
  else if (S.page === 'mouse' && S.memDraft) S.selected = S.selected === g.hit ? null : g.hit;
  else return;
  apply(); render();
});
canvas.addEventListener('pointercancel', () => { grab = null; });
canvas.addEventListener('dblclick', () => { if (S.tab !== 'paint' || S.page !== 'keyboard') scene.straighten(); });
addEventListener('contextmenu', (e) => e.preventDefault());

// ── Запуск ──
let last = performance.now(), live = true;
function loop(now) {
  requestAnimationFrame(loop);
  if (now - last < (document.hasFocus() ? 14 : 31) || !(live || scene.dirty)) return;
  live = scene.frame(Math.min(0.1, (now - last) / 1000)); last = now;
  placeLabels();
}
addEventListener('resize', () => { scene.dirty = true; });
let read = 0;
addEventListener('focus', () => { if (Date.now() - read > 15000 && !S.busy) { read = Date.now(); refresh(); } });
if (PAGES[location.hash.slice(1)]) S.page = location.hash.slice(1);
apply(); render(); requestAnimationFrame(loop);
call('app.info').then((i) => { S.info = i; S.cfg = { ...S.cfg, ...i.config }; if (S.cfg.eq) S.eq = S.cfg.eq.map((b) => b.gain); apply(); render(); }).catch((e) => toast(e.message, true));
read = Date.now(); refresh();
