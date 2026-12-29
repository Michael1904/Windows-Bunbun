// Обличчя ковпачків: написи й малюнки набору, перемальовані вектором із фото.
// Система координат — слід ковпачка згори: 100 одиниць на крок клавіші, y донизу, до користувача.
// Малюнок заходить і на бічні грані, як на справжніх: верхня площина займає x 16…w−16, y 9…77.

const COLORS = { cream: '#ebe4d6', blue: '#8f9cc2', green: '#5d8a6d', art: '#a9d6de' };
const INK = '#2b2f38', PRINT = { cream: '#7f8cb2', blue: '#f3efe6', green: '#f3efe6' };
const SKY = '#a9d6de', SEA = '#5b97cf', SAND = '#ebe4d6', CLOUD = '#f7f5ee', LEAF = '#7db592', POT = '#b8655a', VAN = '#eda45c';

const path = (g, d, fill, stroke = INK, w = 1.6) => {
  const p = new Path2D(d);
  if (fill) { g.fillStyle = fill; g.fill(p); }
  if (stroke) { g.strokeStyle = stroke; g.lineWidth = w; g.stroke(p); }
};
const oval = (g, x, y, rx, ry, fill, stroke = INK, w = 1.6, rot = 0) => {
  g.beginPath(); g.ellipse(x, y, rx, ry, rot, 0, 7);
  if (fill) { g.fillStyle = fill; g.fill(); }
  if (stroke) { g.strokeStyle = stroke; g.lineWidth = w; g.stroke(); }
};
const dot = (g, x, y, r = 1.3) => oval(g, x, y, r, r * 1.2, INK, null);
const bird = (g, x, y, s = 1, flip = 1) => {
  g.save(); g.translate(x, y); g.scale(s * flip, s);
  path(g, 'M-9 2 Q-4 0 -1 1 Q3 -4 9 -7 Q6 0 3 3 Q-2 6 -9 2Z', CLOUD, INK, 1.2 / s);
  g.restore();
};

function space(g) {
  g.fillStyle = SKY; g.fillRect(0, 0, 625, 100);
  path(g, 'M0 31 Q90 27 200 31 T420 32 T625 31 V56 H0Z', SEA, null);
  path(g, 'M0 38 Q100 35 230 39 T470 39 T625 38 V44 Q500 41 330 45 T0 43Z', '#6ba6da', null);
  g.fillStyle = SAND; g.fillRect(0, 52, 625, 50);
  g.fillStyle = '#8b7a73'; g.fillRect(0, 77, 625, 25);
  path(g, 'M0 52 H625', null, INK, 1.4);
  for (const y of [34, 39, 44]) path(g, `M14 ${y} H500`, null, INK, 0.9);
  for (const x of [17, 98, 206]) path(g, `M${x - 3} 30 H${x + 3} V53 H${x - 3}Z`, CLOUD, INK, 1.2);
  bird(g, 73, 17, 1.05); bird(g, 140, 23, 1); bird(g, 184, 20, 1.05); bird(g, 268, 23, 1.05);
  for (const x of [62, 85, 107]) path(g, `M${x} 60 h9 l-4 20 h-9Z`, CLOUD, INK, 1);
  // Кущ
  path(g, 'M545 79 Q538 66 545 57 Q537 46 548 40 Q549 29 561 31 Q567 20 580 25 Q592 20 598 32 Q611 34 608 47 Q617 57 610 68 Q612 80 602 82 Z', LEAF);
  for (const d of ['M556 50 l8 5 l-3 -9', 'M578 42 l7 7 l0 -10', 'M590 62 l8 4 l-1 -9', 'M566 68 l8 4 l-2 -9']) path(g, d, null, '#5c9474', 1.8);
  // Садовий стілець
  path(g, 'M503 51 L545 54 V79 H503Z M524 53 V79 M503 65 H545 M506 79 V88 M541 79 V88', null, INK, 5);
  path(g, 'M503 51 L545 54 V79 H503Z M524 53 V79 M503 65 H545 M506 79 V88 M541 79 V88', null, CLOUD, 2.8);
  // Дзеркало на стовпчику
  path(g, 'M483 52 h6 V93 h-6Z', '#7d5a4c', INK, 1.2);
  path(g, 'M467 36 Q464 14 484 13 Q505 13 503 36 Q498 28 486 29 Q474 29 467 36Z', '#7d5147');
  oval(g, 485, 38, 14, 16, '#e3c3a4');
  path(g, 'M477 42 L487 29 M483 46 L493 33', null, '#f6e2cb', 2);
  // Авто
  path(g, 'M222 78 Q219 66 226 58 Q250 53 274 52 L304 22 Q312 16 340 16 L428 17 Q444 18 449 30 L463 60 Q470 70 465 82 L455 86 H232 Q222 86 222 78Z', VAN, INK, 2);
  path(g, 'M222 74 H467', null, '#c97e3d', 1.6);
  path(g, 'M280 52 L307 24 Q311 21 318 21 L376 22 V53Z', SKY, INK, 1.8);
  path(g, 'M280 52 L292 40 H376 V53Z', SEA, null);
  path(g, 'M388 23 L420 23 Q431 24 433 34 L434 53 H388Z', SKY, INK, 1.8);
  path(g, 'M388 40 H433 V53 H388Z', SEA, null);
  path(g, 'M441 26 Q450 34 456 53 L446 53Z', SEA, INK, 1.3);
  // Кролики
  const bunny = (x, y, s, face) => {
    g.save(); g.translate(x, y); g.scale(s, s);
    path(g, face ? 'M-9 -8 Q-13 -21 -7 -22 Q-2 -21 -3 -10 L3 -10 Q3 -21 8 -22 Q13 -20 9 -7 Q15 2 10 10 H-10 Q-15 1 -9 -8Z' : 'M-15 2 Q-16 -9 -4 -9 Q-1 -22 6 -24 Q11 -22 5 -10 Q14 -23 19 -20 Q21 -13 11 -6 Q17 3 11 11 H-7 Q-15 11 -15 2Z', CLOUD, INK, 1.5 / s);
    if (face) { dot(g, -5, -1); dot(g, 5, -1); oval(g, 0, 4, 2.2, 1.8, '#d98d88', INK, 1); } else { dot(g, -6, -1, 1.6); oval(g, -4, 5, 2.6, 1.6, '#f0c2bd', null); }
    g.restore();
  };
  bunny(347, 43, 1.05, false); bunny(411, 43, 0.95, true);
  path(g, 'M311 53 V31', null, '#a86a34', 3);
  oval(g, 288, 56, 11, 7, VAN, INK, 1.6);
  path(g, 'M376 60 h9 v4 h-9Z', '#f6cf9f', INK, 1.1);
  path(g, 'M448 60 q8 2 9 12 l-8 1Z', '#d8623d', INK, 1.3);
  path(g, 'M224 66 q9 -2 11 5 l-12 1Z', CLOUD, INK, 1.1);
  for (const x of [266, 424]) { oval(g, x, 86, 15, 11, '#3e3b40', INK, 1.6); oval(g, x, 86, 7, 5, '#9b979a', INK, 1); }
}

function lshift(g) {
  g.fillStyle = SKY; g.fillRect(0, 0, 225, 100);
  path(g, 'M124 100 V72 Q131 62 141 67 Q145 78 158 80 Q168 80 172 72 Q184 60 197 70 Q212 80 225 88 V104 H124Z', CLOUD, INK, 2);
  path(g, 'M0 58 Q6 47 17 52 Q29 46 36 57 Q42 62 40 68 Q50 47 63 44 Q66 32 81 35 Q90 20 104 28 Q119 27 121 41 Q134 48 128 62 Q133 72 126 80 V104 H0Z', CLOUD, INK, 2);
  path(g, 'M36 57 Q42 62 40 68 Q50 66 53 78 M92 47 l5 -5 M80 97 q8 -6 14 -1 M160 95 q5 -6 1 -11', null, INK, 1.8);
  bird(g, 39, 31, 0.95); bird(g, 142, 45, 0.55, -1); bird(g, 151, 58, 0.55, -1);
}

function backspace(g) {
  g.fillStyle = SAND; g.fillRect(0, 0, 200, 100);
  g.fillStyle = SKY; g.fillRect(84, 0, 116, 100);
  path(g, 'M53 0 H80 Q84 30 86 60 Q84 80 72 100 H50 Q58 60 53 0Z', SEA, null);
  path(g, 'M78 0 Q88 4 84 16 Q92 24 87 38 Q95 52 88 64 Q88 80 72 100 H88 L110 60 L100 0Z', LEAF, INK, 1.6);
  path(g, 'M86 0 Q83 8 87 16 Q91 26 89 38 Q98 54 90 68 Q90 86 80 104 H122 Q132 92 142 76 Q156 84 172 77 Q186 78 188 62 Q198 48 182 41 Q178 30 166 31 Q170 16 157 15 Q150 0 138 0Z', CLOUD, INK, 2);
  path(g, 'M112 14 l-7 8 l8 6 q4 5 2 12 M144 9 q-9 -1 -9 9 q-1 5 -8 4 M100 62 q14 6 17 14 q0 8 -6 16', null, INK, 1.7);
  path(g, 'M55 0 Q60 50 50 100 M66 0 Q71 50 60 100', null, INK, 1.3);
  for (const y of [19, 52, 86]) path(g, `M54 ${y - 3} H74 V${y + 2} H54Z`, CLOUD, INK, 1.1);
  path(g, 'M42 8 q8 -5 13 2 l8 -1 q1 4 -6 4 l6 3 q-1 4 -8 2 q-6 7 -13 1 q-4 -6 0 -11Z', CLOUD, INK, 1.4);
}

function esc(g) {
  g.fillStyle = SKY; g.fillRect(0, 0, 100, 100);
  path(g, 'M50 13 Q68 20 60 35 Q52 44 39 39 Q53 37 54 27 Q55 19 50 13Z', CLOUD, INK, 1.8);
  for (const [x, y, s] of [[24, 34, 4.5], [70, 42, 3.8], [27, 17, 3]]) path(g, `M${x} ${y - s} Q${x} ${y} ${x + s} ${y} Q${x} ${y} ${x} ${y + s} Q${x} ${y} ${x - s} ${y} Q${x} ${y} ${x} ${y - s}Z`, CLOUD, INK, 1);
  path(g, 'M0 62 Q8 48 19 52 Q30 45 37 56 Q44 57 45 67 Q48 58 57 59 Q64 49 74 56 Q86 52 90 62 L100 66 V104 H0Z', CLOUD, INK, 2);
}

const small = (draw) => (g) => { g.fillStyle = SKY; g.fillRect(0, 0, 100, 100); draw(g); };
const sign = small((g) => {
  path(g, 'M33 19 L44 17 L40 66 L25 65Z', '#c99258', INK, 1.8);
  path(g, 'M37 17 Q38 14 42 14 L70 14 Q74 14 74 18 L77 66 H69 L67 56 H50 L48 68 H39Z', '#e8bd84', INK, 1.8);
  path(g, 'M53 26 H66 M55 36 H68 M54 46 H66', null, INK, 1.7);
  path(g, 'M44 33 l2 2 l3 -2 v7 h-5Z', CLOUD, INK, 1.1);
});
const plant = small((g) => {
  path(g, 'M50 52 Q50 36 53 22 M50 44 L41 38 M51 38 L62 33', null, '#4d7d5e', 2.4);
  oval(g, 53, 20, 6.5, 9, LEAF, INK, 1.7, 0.2); oval(g, 39, 34, 6, 8.5, LEAF, INK, 1.7, -0.8); oval(g, 64, 29, 6, 8.5, LEAF, INK, 1.7, 0.9); oval(g, 58, 39, 5, 7, LEAF, INK, 1.7, 1);
  path(g, 'M36 49 H65 L64 56 H62 L59 73 H42 L39 56 H37Z', POT, INK, 1.8);
  path(g, 'M39 56 H62 M46 64 H54', null, INK, 1.4);
});
const rabbit = small((g) => {
  path(g, 'M67 58 L77 31', null, '#4d7d5e', 2.2);
  path(g, 'M71 48 q8 -4 9 -1 q-3 6 -9 4Z', LEAF, INK, 1.2);
  for (let i = 0; i < 5; i++) oval(g, 78 + Math.cos(i * 1.257) * 5, 26 + Math.sin(i * 1.257) * 5, 4, 4, '#d9727d', INK, 1.1);
  oval(g, 78, 26, 2.6, 2.6, '#f3d27a', INK, 1);
  path(g, 'M37 27 Q29 13 35 10 Q42 11 44 24 L53 24 Q54 10 61 10 Q67 14 60 28 Q68 37 61 46 Q67 58 58 67 Q62 72 56 73 Q51 73 51 69 H45 Q45 73 40 73 Q35 72 39 67 Q30 58 37 46 Q30 36 37 27Z', CLOUD, INK, 1.8);
  path(g, 'M42 34 q2 -3 4 0 M52 34 q2 -3 4 0', null, INK, 1.6);
  oval(g, 49, 39, 2.2, 2, '#c96a63', INK, 1); oval(g, 40, 39.5, 3, 2, '#f0b7b1', null); oval(g, 58, 39.5, 3, 2, '#f0b7b1', null);
  path(g, 'M58 52 Q64 55 68 51 M39 52 Q34 57 29 55', null, INK, 1.8);
  path(g, 'M18 52 L31 50 L30 61 Q24 65 19 61Z M20 52 Q23 43 29 51', '#e0b06f', INK, 1.4);
});
const aloe = small((g) => {
  for (const d of ['M45 48 Q29 42 20 48 Q26 34 46 42Z', 'M56 48 Q72 42 81 48 Q75 34 54 42Z', 'M44 46 Q31 34 25 22 Q42 25 50 44Z', 'M56 46 Q69 34 76 22 Q58 25 50 44Z', 'M45 47 Q42 26 51 13 Q60 26 56 47Z']) path(g, d, LEAF, INK, 1.7);
  path(g, 'M32 46 H69 L68 55 H66 L62 74 H39 L35 55 H33Z', POT, INK, 1.8);
  path(g, 'M46 61 H55', null, INK, 1.6);
});
const ARTS = { 0: esc, 4: lshift, 9: plant, 14: sign, 15: rabbit, 21: aloe, 35: space, 79: backspace };

const arrow = (g, x, y, dx, dy, s, color) => {
  g.strokeStyle = color; g.lineWidth = 3.4; g.beginPath();
  g.moveTo(x - dx * s, y - dy * s); g.lineTo(x + dx * s, y + dy * s);
  const [hx, hy] = [x + dx * s, y + dy * s];
  g.moveTo(hx - dx * 7 - dy * 6, hy - dy * 7 - dx * 6); g.lineTo(hx, hy); g.lineTo(hx - dx * 7 + dy * 6, hy - dy * 7 + dx * 6);
  g.stroke();
};

/** Малює ковпачок клавіші k; повертає canvas, 100 одиниць = scale × 100 пікселів. */
export function drawCap(k, scale) {
  const c = document.createElement('canvas');
  c.width = Math.round(k.w * 100 * scale); c.height = Math.round(100 * scale);
  const g = c.getContext('2d');
  g.scale(c.width / (k.w * 100), c.height / 100);
  g.lineJoin = g.lineCap = 'round';
  g.fillStyle = COLORS[k.tone]; g.fillRect(0, 0, k.w * 100, 100);
  if (ARTS[k.id]) { ARTS[k.id](g); return c; }
  const ink = PRINT[k.tone], W = k.w * 100;
  g.fillStyle = g.strokeStyle = ink;
  const text = (s, x, y, size, weight = 700, align = 'left') => { g.font = `${weight} ${size}px Arial, sans-serif`; g.textAlign = align; g.fillText(s, x, y); };
  const dirs = { '↑': [0, -1], '↓': [0, 1], '←': [-1, 0], '→': [1, 0] };
  if (dirs[k.legend]) arrow(g, 50, 42, ...dirs[k.legend], 13, ink);
  else if (k.id === 81) { arrow(g, 62, 45, -1, 0, 16, ink); g.beginPath(); g.moveTo(78, 45); g.lineTo(78, 36); g.stroke(); text('Enter', 90, 52, 21); }
  else if (k.id === 2) { arrow(g, 40, 22, -1, 0, 14, ink); arrow(g, 40, 64, 1, 0, 14, ink); g.beginPath(); g.moveTo(24, 15); g.lineTo(24, 29); g.moveTo(56, 57); g.lineTo(56, 71); g.stroke(); text('Tab', 23, 50, 20); }
  else if (k.id === 70) { path(g, 'M37 24 L52 41 H44 V58 H30 V41 H22Z', null, ink, 3); text('Shift', 62, 50, 20); }
  else if (k.legend.includes('\n')) {
    const [up, low] = k.legend.split('\n');
    text(up, 24, 34, 24); text(low, 24, 68, 24);
  } else if (/^Key/.test(k.code)) text(k.legend, 23, 40, 31);
  else if (/^F\d/.test(k.legend)) text(k.legend, 24, 46, k.legend.length > 2 ? 21 : 22);
  else if (['Delete', 'PgUp', 'PgDn', 'End'].includes(k.legend)) text(k.legend, 80, 46, k.legend === 'Delete' ? 19 : 21, 700, 'right');
  else text(k.legend, 23, 48, 20);
  if (k.id === 27 || k.id === 45) { g.fillStyle = '#cfc7b6'; g.beginPath(); g.roundRect(40, 68, 20, 4, 2); g.fill(); }
  return c;
}
