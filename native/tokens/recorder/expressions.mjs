// Invents expressions and writes the number that the library of Penpot gives for each one: node expressions.mjs <answers.json> [how many] [seed]
import fs from 'node:fs';
import { Parser } from 'expr-eval-fork';

const [file, count = '400', seed = '1'] = process.argv.slice(2);
let state = Number(seed) >>> 0;
const random = () => { state = (state + 0x6d2b79f5) >>> 0; let t = state; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32; };
const whole = (n) => Math.floor(random() * n), one = (...l) => l[whole(l.length)], some = (n, f) => Array.from({ length: n }, f);

const objects = ['toString', 'valueOf', 'hasOwnProperty', 'isPrototypeOf', '__defineGetter__', 'constructor', '__proto__', 'prototype'];
const unary = ['sin', 'cos', 'tan', 'asin', 'atan', 'sinh', 'tanh', 'asinh', 'acosh', 'sqrt', 'cbrt', 'log', 'log2', 'ln', 'lg', 'log10', 'expm1', 'log1p', 'abs', 'ceil', 'floor', 'round', 'trunc', 'exp', 'sign'];
const names = ['a', 'b', 'x', 'f', 'g', '_c', 'min', 'E', 'PI'];
const text = () => one('a', 'abc', '', '12', ' 3 ', '0x1f', '1e3', 'b,c', 'é', '😀', '\\n4', '\\u0031', '\\"', "\\'", '\\x', '\\', 'Infinity');
const quoted = () => { const quote = one('"', "'"); return quote + text() + quote; };
const number = () => one(String(whole(12)), String(whole(200)), (random() * 30).toFixed(1 + whole(4)), '0', '1', '-1', '.5', '1e3', '0x1F', '1e21', '1e-7');
const sign = () => one('+', '+', '-', '*', '/', '%', '^', '||', '||', '==', '!=', '<', '>', '<=', '>=', ' in ', ' and ', ' or ');
const thing = (depth) => {
  if (depth > 3) return one(number, quoted, () => one(...names))();
  const next = () => thing(depth + 1), list = (n = whole(4)) => `[${some(n, next).join(', ')}]`, f = () => one(one(...names), one(...unary), 'not', 'length', 'max', 'pow', 'roundTo', 'if', 'sum', 'hypot', 'g', 'f');
  return one(number, number, number, quoted, quoted, () => one(...names), () => one(...names), () => one('true', 'false'), () => list(), () => list(),
    () => `(${next()} ${sign()} ${next()})`, () => `(${next()} ${sign()} ${next()})`, () => `(${next()} ${sign()} ${next()})`, () => `${one(...unary)}(${next()})`, () => `${one(...unary)} ${next()}`, () => `${one('-', '+', 'not ', 'length ')}${next()}`,
    () => `length(${next()})`, () => `(${next()})!`, () => `fac(${next()})`, () => `gamma(${next()})`, () => `(${next()} ? ${next()} : ${next()})`, () => `if(${some(1 + whole(4), next).join(',')})`,
    () => `${one('min', 'max', 'hypot', 'pow', 'atan2', 'roundTo', 'pyt')}(${some(whole(4), next).join(', ')})`, () => `${one('min', 'max', 'sum')}(${list()})`, () => `sum(${one('map', 'filter')}(${f()}, ${list()}))`, () => `${one('map', 'filter')}(${f()}, ${next()})`,
    () => `fold(${f()}, ${next()}, ${list()})`, () => `indexOf(${next()}, ${one(next, list, quoted)()})`, () => `length(join(${one(quoted, next)()}, ${list()}))`, () => `${one(next, list, quoted)()}[${one(String(whole(3)), next())}]`,
    () => `${one(...names)}(${some(whole(3), next).join(', ')})`, () => `(${f()})(${next()})`, () => `(${sentences(depth + 1)})`, () => `${next()}.${one('a', 'type', 'value', 'push', 'name', 'b')}`, () => `${one(...objects)}${one(' ', '(', '')}${next()}${one('', ')')}`)();
};
const sentence = (depth) => one(() => thing(depth), () => `${one(...names)} = ${thing(depth)}`, () => `${one(...names)} = ${thing(depth)}`,
  () => `${one('f', 'g')}(${some(whole(3), () => one('a', 'x', 'b')).join(', ')}) = ${thing(depth)}`, () => `f(x) = ${thing(depth)}; f(${thing(depth + 1)})`, () => `f(a, b) = ${thing(depth)}; fold(f, ${thing(depth + 1)}, [1, 2, 3])`)();
const sentences = (depth) => some(1 + whole(3), () => sentence(depth)).join(one('; ', ';')) + one('', '', '', '', ';');
/** A sign less or more, as somebody who writes it badly. */
const spoiled = (expression) => { const at = whole(expression.length); return expression.slice(0, at) + one('', '(', ')', ';', ',', '"', "'", '[', ']', ' ', '=', '!', '/* a */') + expression.slice(at + whole(2)); };

const answer = (expression) => {
  try {
    const value = new Parser().evaluate(expression);
    return typeof value === 'number' ? String(value) : null;
  } catch { return null; }
};
const answers = new Map();
while (answers.size < Number(count)) {
  const expression = random() < 0.1 ? spoiled(sentences(0)) : sentences(0);
  // half of a character cannot be written
  if (!expression.isWellFormed()) continue;
  const number = answer(expression);
  // most of them are not a number, and fewer of those are enough
  if (number !== null && number !== 'NaN' || random() < 0.2) answers.set(expression, number);
}
fs.writeFileSync(file, `[\n${[...answers].map((entry) => JSON.stringify(entry)).join(',\n')}\n]\n`);
