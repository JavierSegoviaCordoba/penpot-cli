// Invents many cases of tokens, always the same ones for a seed: node random.mjs <cases.json> [how many] [seed]
import fs from 'node:fs';

const [file, count = '2000', seed = '1'] = process.argv.slice(2);
let state = Number(seed) >>> 0;
const random = () => { state = (state + 0x6d2b79f5) >>> 0; let t = state; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32; };
const whole = (n) => Math.floor(random() * n), one = (...l) => l[whole(l.length)], some = (n, f) => Array.from({ length: n }, f), maybe = (p, x) => (random() < p ? x() : '');

const number = () => one(String(whole(200)), String(whole(20)), (random() * 50).toFixed(1 + whole(6)), `.${whole(99)}`, `${whole(9)}.`, '0', '1', `${whole(64)}/32`, `1e${whole(4)}`, `0x${whole(255).toString(16)}`);
const unit = () => one('', '', '', '', 'px', 'px', 'rem', 'em', '%', 'deg', 'vw');
const space = () => one('', ' ', ' ', ' ', '  ');
const sign = () => one('+', '-', '*', '/', '+', '-', '*', '/', '%', '^', ',', '>', '==');
const call = () => one('round', 'floor', 'ceil', 'min', 'max', 'abs', 'sqrt', 'pow', 'calc', 'roundTo', 'sin', 'hypot', 'sign', 'nothing');
const maths = (names, depth = 0) => {
  const term = () => one(() => number() + unit(), () => number() + unit(), () => reference(names), () => `-${number()}`, () => (depth < 2 ? `(${space()}${maths(names, depth + 1)}${space()})` : number()),
    () => (depth < 2 ? `${call()}(${some(1 + whole(2), () => maths(names, depth + 1)).join(one(',', ', '))})` : number()))();
  return some(1 + whole(3), term).reduce((a, b) => a + space() + sign() + space() + b) + maybe(0.05, () => one(')', '(', ' px', ' 3', '!', '/* a */', '"', ';', '[1]', ' ? 1 : 2', '; 3', " || '2'", ' * sum([1, 2])', ' + length("ab")', ' + 2.5!', ' == 1 or 2'));
};
const reference = (names) => one(`{${one(...names)}}`, `{${one(...names)}}`, `{${one(...names)}}`, `{${one(...names)}}`, `{ ${one(...names)} }`, '{missing}');
const hex = () => `#${some(one(3, 6, 6, 8, 4, 5), () => whole(16).toString(16)).join('')}`;
const part = () => one(String(whole(300)), String(whole(100)), `${whole(120)}%`, (random() * 2).toFixed(2), '1.0', '1', '0', `-${whole(9)}`, `${(random() * 100).toFixed(1)}%`);
const colour = (names) => one(hex, hex, hex, () => one('red', 'Gold', 'rebeccapurple', 'transparent', 'nocolour', 'darkslategray'),
  () => { const name = one('rgb', 'hsl', 'hsv'), by = one(', ', ',', ' ', ' , '); return `${one(`${name}(${some(3, part).join(by)})`, `${name}a(${some(4, part).join(by)})`, `${name}a(${some(3, part).join(by)}${by}${random().toFixed(whole(5))})`, `${name}(${some(4, part).join(by)})`)}`; },
  () => `rgba(${one(hex(), reference(names))}, ${one(random().toFixed(2), `${whole(100)}%`, reference(names))})`, () => reference(names))();
const weight = () => `${one('bold', 'Regular', '400', '600', 'Extra Bold', 'thin', '350', 'Black', 'kräftig')}${one('', '', ' italic', 'Italic', ' ', ' oblique')}`;
const words = { 'text-case': () => one('none', 'Uppercase', ' lowercase', 'title', 'capitalize '), 'text-decoration': () => one('none', 'underline', 'Strike-Through', 'overline'), 'font-weight': weight };
const family = (names) => one(() => some(1 + whole(3), () => one('Inter', 'Open Sans', 'Source Sans 3', 'serif', reference(names))), () => reference(names))();
const typography = (names) => one(() => reference(names), () => Object.fromEntries([['font-family', family(names)], ['font-size', maths(names)], ['font-weight', weight()], ['line-height', maths(names)], ['letter-spacing', maths(names)],
  ['text-case', words['text-case']()], ['text-decoration', words['text-decoration']()]].filter(() => random() < 0.7)))();
const shadow = (names) => one(() => reference(names), () => some(1 + whole(2), () => Object.fromEntries([['offset-x', maths(names)], ['offset-y', number()], ['blur', maths(names)], ['spread', number() + unit()], ['color', colour(names)], ['inset', random() < 0.5]].filter(() => random() < 0.95))))();
const plain = ['number', 'dimensions', 'sizing', 'spacing', 'border-radius', 'rotation', 'opacity', 'stroke-width', 'font-size', 'letter-spacing'];
const value = (type, names) => (type === 'color' ? colour(names) : type === 'typography' ? typography(names) : type === 'shadow' ? shadow(names) : type === 'font-family' ? family(names) : words[type] ? one(words[type], words[type], () => reference(names))() : maths(names));

const cases = {};
for (let i = 0; i < Number(count); i++) {
  const names = some(3 + whole(8), (_, n) => one(`a${n}`, `a${n}`, `group.b${n}`, `group.sub.c${n}`, `a${whole(3)}.d${n}`)), like = one(null, 'color', 'dimensions', 'shadow', 'typography', 'opacity');
  cases[`case ${i}`] = Object.fromEntries(names.map((name, n) => { const type = like && random() < 0.6 ? like : one(...plain, 'color', 'typography', 'shadow', 'font-family', ...Object.keys(words)); return [name, [type, value(type, n > 0 && random() < 0.97 ? names.slice(0, n) : names)]]; }));
}
fs.writeFileSync(file, JSON.stringify(cases, null, 1));
