// AULA F75: розташування, заводські таблиці й дії. Номер клавіші = рядок + 6 × стовпець матриці, він же номер світлодіода.

const CREAM = 'cream', BLUE = 'blue', GREEN = 'green', ART = 'art';
export const FN_KEY = 53, KNOB = 84;
const Y = 1.33;

const row = (r, x, y, list) => list.flatMap(([id, legend, code, usage, w = 1, tone = CREAM, extra = {}]) => {
  const k = id == null ? [] : [{ id, legend, code, usage, w, tone, row: r, x, y, ...extra }];
  x += w;
  return k;
});
const letters = (s, first, art = '') => [...s].map((c, i) => [first + i * 6, c, 'Key' + c, 4 + c.charCodeAt(0) - 65, 1, art.includes(c) ? ART : CREAM]);
const sym = (id, low, up, code, usage, w = 1) => [id, up + '\n' + low, code, usage, w];
const fRow = [...Array(12)].flatMap((_, i) => [...(i && i % 4 === 0 ? [[null, '', '', 0, 0.31]] : []), [12 + i * 6, 'F' + (i + 1), 'F' + (i + 1), 0x3a + i, 1, i >> 2 === 1 ? BLUE : CREAM]]);

/** Кольори ковпачків — як на фото клавіатури. */
export const KEYS = [
  ...row(0, 0, 0, [[0, 'Esc', 'Escape', 0x29, 1, ART], [null, '', '', 0, 1], ...fRow]),
  ...row(1, 0, Y, [sym(1, '`', '~', 'Backquote', 0x35), ...[...'!@#$%^&*()'].map((u, i) => sym(7 + i * 6, String((i + 1) % 10), u, 'Digit' + (i + 1) % 10, 0x1e + i)),
    sym(67, '-', '—', 'Minus', 0x2d), sym(73, '=', '+', 'Equal', 0x2e), [79, 'Backspace', 'Backspace', 0x2a, 2, ART], [85, 'Delete', 'Delete', 0x4c, 1, BLUE]]),
  ...row(2, 0, Y + 1, [[2, 'Tab', 'Tab', 0x2b, 1.5, BLUE], ...letters('QWERTYUIOP', 8, 'W'), sym(68, '[', '{', 'BracketLeft', 0x2f), sym(74, ']', '}', 'BracketRight', 0x30),
    sym(80, '\\', '|', 'Backslash', 0x31, 1.5), [86, 'PgUp', 'PageUp', 0x4b, 1, BLUE]]),
  ...row(3, 0, Y + 2, [[3, 'Caps Lock', 'CapsLock', 0x39, 1.75, BLUE], ...letters('ASDFGHJKL', 9, 'ASD'), sym(63, ';', ':', 'Semicolon', 0x33), sym(69, "'", '"', 'Quote', 0x34),
    [81, 'Enter', 'Enter', 0x28, 2.25, GREEN], [87, 'PgDn', 'PageDown', 0x4e, 1, BLUE]]),
  ...row(4, 0, Y + 3, [[4, 'Shift', 'ShiftLeft', 0x020000, 2.25, ART], ...letters('ZXCVBNM', 10), sym(52, ',', '<', 'Comma', 0x36), sym(58, '.', '>', 'Period', 0x37), sym(64, '/', '?', 'Slash', 0x38),
    [70, 'Shift', 'ShiftRight', 0x200000, 1.75, BLUE], [82, '↑', 'ArrowUp', 0x52, 1, GREEN], [88, 'End', 'End', 0x4d, 1, BLUE]]),
  ...row(5, 0, Y + 4, [[5, 'Ctrl', 'ControlLeft', 0x010000, 1.25, BLUE], [11, 'Win', 'MetaLeft', 0x080000, 1.25, BLUE], [17, 'Alt', 'AltLeft', 0x040000, 1.25, BLUE], [35, 'Пробіл', 'Space', 0x2c, 6.25, ART],
    [53, 'Fn', 'Fn', 0x0d000000, 1.25, BLUE], [59, 'Ctrl', 'ControlRight', 0x100000, 1.25, BLUE], [null, '', '', 0, 0.5],
    [77, '←', 'ArrowLeft', 0x50, 1, GREEN], [83, '↓', 'ArrowDown', 0x51, 1, GREEN], [89, '→', 'ArrowRight', 0x4f, 1, GREEN]]),
];
export const keyOf = new Map(KEYS.map((k) => [k.id, k]));
export const byCode = new Map(KEYS.map((k) => [k.code, k]));
export const W = 16, H = Y + 5;
/** Середина ручки й щілини світлової смуги, в кроках клавіш. */
export const KNOB_AT = [15.52, 0.46], SLOT = [1.49, 0.49, 0.89];

export const GROUPS = [
  ['Усі', KEYS.map((k) => k.id)],
  ['WASD', [14, 9, 15, 21]],
  ['Літери', KEYS.filter((k) => /^Key/.test(k.code)).map((k) => k.id)],
  ['Цифри', KEYS.filter((k) => /^Digit/.test(k.code)).map((k) => k.id)],
  ['F-ряд', KEYS.filter((k) => k.row === 0).map((k) => k.id)],
  ['Стрілки', [77, 82, 83, 89]],
  ['Модифікатори', [2, 3, 4, 5, 11, 17, 53, 59, 70, 79, 81]],
];

/** Те, що справжня F75 віддала з шару Fn до будь-яких змін. */
export const FACTORY = [
  { ...Object.fromEntries(KEYS.map((k) => [k.id, k.usage])), [KNOB]: 0x0700001d },
  { 0: 0x07000004, 1: 0x07000008, 2: 0x08020000, 4: 0x08000001, 7: 0x07000005, 8: 0x07000019, 11: 0x07000001, 12: 0x02000223, 13: 0x07000006, 14: 0x07000018, 18: 0x0200018a, 19: 0x07000007, 20: 0x0700001a,
    24: 0x0004002b, 30: 0x00080008, 33: 0x0700000a, 34: 0x07000011, 36: 0x08030200, 42: 0x08030100, 44: 0x46, 48: 0x020000b6, 50: 0x47, 54: 0x020000cd, 56: 0x48, 60: 0x020000b5, 66: 0x020000e2, 72: 0x020000ea,
    77: 0x08040200, 78: 0x020000e9, 80: 0x08000000, 82: 0x08030100, 83: 0x08030200, 85: 0x49, 88: 0x4a, 89: 0x08040100 },
];

export const EFFECTS = [
  { id: 1, name: 'Постійне', color: 1 }, { id: 2, name: 'Дихання', color: 1, speed: 1 }, { id: 3, name: 'Веселка', speed: 1 },
  { id: 4, name: 'Спалах', color: 1, speed: 1, tap: 1 }, { id: 5, name: 'Краплі', color: 1, speed: 1 }, { id: 7, name: 'Брижі', color: 1, speed: 1, tap: 1 },
  { id: 8, name: 'Зорі', color: 1, speed: 1 }, { id: 10, name: 'Змійка', color: 1, speed: 1 }, { id: 11, name: 'Неоновий потік', color: 1, speed: 1, reverse: 1 },
  { id: 12, name: 'Реакція', color: 1, speed: 1, tap: 1 }, { id: 13, name: 'Синусоїда', color: 1, speed: 1 }, { id: 15, name: 'Вітряк', speed: 1, reverse: 1 },
  { id: 16, name: 'Водоспад', speed: 1, reverse: 1 }, { id: 17, name: 'Розквіт', speed: 1 }, { id: 21, name: 'Свої кольори' }, { id: 0, name: 'Вимкнено' },
];
export const STRIP_MODES = ['Вимкнено', 'Хвиля', 'Цикл', 'Постійне', 'Дихання'];
export const STRIP_COLORS = ['#ff0000', '#00ff00', '#0000ff', '#ffff00', '#ff00ff', '#00ffff', '#ffffff'];

const NAMES = { 0x28: 'Enter', 0x29: 'Esc', 0x2a: 'Backspace', 0x2b: 'Tab', 0x2c: 'Пробіл', 0x2d: '-', 0x2e: '=', 0x2f: '[', 0x30: ']', 0x31: '\\', 0x33: ';', 0x34: "'", 0x35: '`', 0x36: ',', 0x37: '.', 0x38: '/', 0x39: 'Caps Lock',
  0x46: 'PrtSc', 0x47: 'Scroll Lock', 0x48: 'Pause', 0x49: 'Insert', 0x4a: 'Home', 0x4b: 'PgUp', 0x4c: 'Delete', 0x4d: 'End', 0x4e: 'PgDn', 0x4f: '→', 0x50: '←', 0x51: '↓', 0x52: '↑', 0x65: 'Menu' };
for (let i = 0; i < 26; i++) NAMES[4 + i] = String.fromCharCode(65 + i);
for (let i = 0; i < 10; i++) NAMES[0x1e + i] = String((i + 1) % 10);
for (let i = 0; i < 12; i++) { NAMES[0x3a + i] = 'F' + (i + 1); NAMES[0x68 + i] = 'F' + (i + 13); }
export const MODS = ['Ctrl', 'Shift', 'Alt', 'Win', 'R Ctrl', 'R Shift', 'R Alt', 'R Win'];
export const usageName = (u) => u >= 0xe0 && u <= 0xe7 ? MODS[u - 0xe0] : NAMES[u] ?? 'код ' + u;
export const basicKeys = Object.entries(NAMES).map(([u, n]) => [+u, n]);

/** Код HID для KeyboardEvent.code. */
const USAGE = new Map([...KEYS.filter((k) => k.usage < 0x100).map((k) => [k.code, k.usage]), ['ControlLeft', 0xe0], ['ShiftLeft', 0xe1], ['AltLeft', 0xe2], ['MetaLeft', 0xe3], ['ControlRight', 0xe4], ['ShiftRight', 0xe5], ['AltRight', 0xe6], ['MetaRight', 0xe7],
  ['PrintScreen', 0x46], ['ScrollLock', 0x47], ['Pause', 0x48], ['Insert', 0x49], ['Home', 0x4a], ['ContextMenu', 0x65]]);
export const usageOf = (code) => USAGE.get(code);

export const ACTIONS = [
  ['Медіа', [[0x020000cd, 'Пауза / грати'], [0x020000b5, 'Наступний трек'], [0x020000b6, 'Попередній трек'], [0x020000b7, 'Стоп'], [0x020000e2, 'Без звуку'], [0x020000e9, 'Гучніше'], [0x020000ea, 'Тихіше']]],
  ['Програми', [[0x02000192, 'Калькулятор'], [0x02000194, 'Провідник'], [0x02000223, 'Браузер'], [0x0200018a, 'Пошта'], [0x02000221, 'Пошук'], [0x02000224, 'Назад'], [0x02000225, 'Вперед'], [0x02000227, 'Оновити']]],
  ['Сполучення', [[0x010006, 'Копіювати'], [0x010019, 'Вставити'], [0x01001b, 'Вирізати'], [0x01001d, 'Скасувати'], [0x010016, 'Зберегти'], [0x04002b, 'Alt+Tab'], [0x04003d, 'Закрити вікно'], [0x080007, 'Стільниця'], [0x08000f, 'Заблокувати ПК'], [0x0a0016, 'Знімок ділянки']]],
  ['Миша', [[0x01010100, 'Лівий клац'], [0x01020100, 'Правий клац'], [0x01030100, 'Середній клац'], [0x01050100, 'Миша: назад'], [0x01040100, 'Миша: вперед'], [0x01080000, 'Коліщатко вгору'], [0x01090000, 'Коліщатко вниз']]],
  ['Підсвітка', [[0x08000000, 'Інший ефект'], [0x08020000, 'Інший колір'], [0x08030100, 'Яскравіше'], [0x08030200, 'Темніше'], [0x08040100, 'Швидше'], [0x08040200, 'Повільніше'], [0x08000001, 'Смуга: режим']]],
  ['Клавіатура', [[0x07000008, '2.4 ГГц'], [0x07000005, 'Bluetooth 1'], [0x07000006, 'Bluetooth 2'], [0x07000007, 'Bluetooth 3'], [0x07000011, 'Показати заряд'], [0x07000001, 'Замок Win'], [0x07000018, 'Режим Windows'], [0x0700001a, 'Режим Mac'], [0x07000019, 'Режим Android']]],
];
const TITLES = new Map([...ACTIONS.flatMap((g) => g[1]), [0, 'Нічого'], [0x0d000000, 'Fn'], [0x07000004, 'Скидання (тримати)'], [0x0700001d, 'Дія ручки'], [0x0700000a, 'Недокументована']]);
export const macroCode = (i, mode, count) => ((3 << 24) | (mode << 16) | (count << 8) | i) >>> 0;
export function actionTitle(code, macros = []) {
  if (TITLES.has(code)) return TITLES.get(code);
  if (code >>> 24 === 3) return 'Макрос: ' + (macros[code & 255]?.name ?? '?');
  if (code >>> 24) return 'Інше ' + code.toString(16);
  return [...MODS.filter((_, i) => code >> 16 & (1 << i)), ...[code & 255, code >> 8 & 255].filter(Boolean).map(usageName)].join('+');
}

/** Дія кнопки мишки, як її зберігає G305 (4 байти hex). */
export const MOUSE_BUTTONS = ['Ліва', 'Права', 'Коліщатко', 'Бічна задня', 'Бічна передня', 'Кнопка DPI'];
export const MOUSE_ACTIONS = [
  ['Кнопки', [['80010001', 'Лівий клац'], ['80010002', 'Правий клац'], ['80010004', 'Середній клац'], ['80010008', 'Назад'], ['80010010', 'Вперед']]],
  ['DPI', [['90050000', 'Наступний рівень'], ['90030000', 'Вище'], ['90040000', 'Нижче'], ['90060000', 'Стартовий'], ['90070000', 'Інший, поки тримаю']]],
  ['Медіа', [['800300cd', 'Пауза / грати'], ['800300b5', 'Наступний трек'], ['800300b6', 'Попередній трек'], ['800300e9', 'Гучніше'], ['800300ea', 'Тихіше'], ['800300e2', 'Без звуку']]],
  ['Сполучення', [['80020106', 'Копіювати'], ['80020119', 'Вставити'], ['8002011d', 'Скасувати'], ['8002011a', 'Закрити вкладку'], ['ffffffff', 'Нічого']]],
];
export function mouseTitle(a) {
  const known = MOUSE_ACTIONS.flatMap((g) => g[1]).find((x) => x[0] === a);
  if (known) return known[1];
  if (a.startsWith('8002')) return [...MODS.filter((_, i) => parseInt(a.slice(4, 6), 16) & (1 << i)), usageName(parseInt(a.slice(6), 16))].join('+');
  return 'Інше ' + a;
}

export const EQ_FREQ = [20, 50, 125, 250, 500, 1000, 2500, 5000, 10000, 20000];
/** Власні пресети цієї програми, не з G HUB. */
export const EQ_PRESETS = [['Рівний', [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]], ['Глибокий бас', [4, 4.5, 3, 1, 0, 0, 0, 0.5, 1, 1]], ['Кроки у грі', [-4, -3, -1.5, 0, 0.5, 1.5, 3.5, 4, 2, 0]], ['Голос', [-4, -2, 0, 1, 2, 3, 2.5, 1, 0, -1]], ['Музика', [2, 2.5, 1, 0, -0.5, 0, 1, 1.5, 2, 2]], ['Ніч', [-5, -4, -2, 0, 0, 0, -0.5, -1.5, -2, -3]]];
export const MOUSE_LOOKS = { black: ['Чорна', '#1b1c1f'], white: ['Біла', '#e6e7ea'], blue: ['Синя', '#2f62c9'], lilac: ['Бузкова', '#c3b1e4'], mint: ["М'ятна", '#a9dccb'] };
export const HEAD_LOOKS = { black: ['Чорні', '#202125', '#2b2c31', '#3a3c42'], white: ['Білі', '#e4e2df', '#c4c0bb', '#22b8a6'], lilac: ['Бузкові', '#c3b5e2', '#aa9bcd', '#7ad0e0'] };
