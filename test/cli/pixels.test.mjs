// Two pictures are compared by their pixels, however each one was written.
import assert from 'node:assert/strict';
import test from 'node:test';
import { compare, outside, pixels } from '../../src/penpot_cli/pixels.js';
import { painted } from './painting.mjs';

const photo = (x, y) => [(x * 37 + y * 11) & 255, (x * 5 + y * 91) & 255, (x * y * 13) & 255, 255 - ((x + y) & 63)];

test('every way of writing a line gives the same pixels', () => {
  const plain = painted(9, 7, photo);
  assert.deepEqual([...pixels(plain).data.subarray(4, 8)], photo(1, 0));
  for (const filters of [[1], [2], [3], [4], [4, 3, 2, 1, 0]]) {
    const other = painted(9, 7, photo, { filters });
    assert.ok(!plain.equals(other));
    assert.equal(compare(plain, other), null, `written as ${filters}`);
  }
});

test('gray and colour, with and without alpha', () => {
  const colour = painted(3, 2, () => [80, 80, 80, 255]);
  for (const [type, value] of [[0, [80]], [2, [80, 80, 80]], [4, [80, 255]]]) assert.equal(compare(colour, painted(3, 2, () => value, { type, filters: [4] })), null);
});

test('it says how many pixels, how much and where', () => {
  const before = painted(10, 10, () => [10, 20, 30, 255]), after = painted(10, 10, (x, y) => (x >= 2 && x < 5 && y === 4 ? [10, 27, 30, 255] : [10, 20, 30, 255]));
  assert.deepEqual(compare(before, after), { pixels: 3, share: 0.03, most: 7, box: [2, 4, 3, 1], before: [10, 10], after: [10, 10] });
});

test('what only the bigger one has is different, and the colour of what cannot be seen is not', () => {
  const small = painted(4, 4, () => [1, 1, 1, 255]), big = painted(4, 6, () => [1, 1, 1, 255]);
  assert.deepEqual(compare(small, big), { pixels: 8, share: 8 / 24, most: 255, box: [0, 4, 4, 2], before: [4, 4], after: [4, 6] });
  assert.equal(compare(painted(2, 2, () => [9, 9, 9, 0]), painted(2, 2, () => [200, 0, 0, 0])), null);
});

test('what it cannot read is an error, never a picture that is the same', () => {
  assert.throws(() => pixels(Buffer.from('a text that is no picture')), /not a PNG/);
  assert.throws(() => pixels(painted(2, 2, () => [1], { type: 3 })), /another kind/);
  assert.throws(() => pixels(painted(2, 2, () => [1, 1, 1, 1], { bits: 16 })), /another kind/);
});

test('the different pixels out of the areas where it may be different, with each picture at its corner', () => {
  const plain = painted(10, 10, () => [9, 9, 9, 255]), dot = painted(10, 10, (x, y) => (x === 7 && y === 2 ? [200, 0, 0, 255] : [9, 9, 9, 255]));
  const at = { beforeAt: [0, 0], afterAt: [0, 0] };
  assert.equal(outside(plain, dot, { ...at, areas: [[6, 1, 3, 3]] }), null);
  assert.deepEqual(outside(plain, dot, { ...at, areas: [[0, 0, 5, 5]] }), { pixels: 1, box: [7, 2, 1, 1] });
  // a picture that begins two pixels before, for a shadow, is the same board
  const shadowed = painted(12, 12, (x, y) => (x < 2 || y < 2 ? [0, 0, 0, 40] : [9, 9, 9, 255]));
  assert.deepEqual(outside(plain, shadowed, { beforeAt: [0, 0], afterAt: [-2, -2], areas: [] }), { pixels: 44, box: [-2, -2, 12, 12] });
});
