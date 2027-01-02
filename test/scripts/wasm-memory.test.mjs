// A module that starts with less memory, and is the same in all the rest.
import assert from 'node:assert/strict';
import test from 'node:test';
import { startingWith } from '../../scripts/wasm-memory.mjs';

/** A module with one exported memory: `pages`, in LEB128. */
const module = pages => Buffer.from([0, 97, 115, 109, 1, 0, 0, 0, 5, 2 + pages.length, 1, 0, ...pages, 7, 5, 1, 1, 109, 2, 0]);
const pagesOf = bytes => new WebAssembly.Instance(new WebAssembly.Module(bytes)).exports.m.buffer.byteLength / 65536;

test('it starts with what is said, and only that number changes', () => {
  const big = module([0x80, 0x20]), less = startingWith(16, big); // 4096 pages
  assert.equal(pagesOf(big), 4096);
  assert.equal(pagesOf(less), 245);
  assert.equal(less.length, big.length);
  assert.equal(pagesOf(startingWith(1, big)), 16);
});

test('one that asks for less stays as it is', () => {
  const small = module([3]);
  assert.deepEqual(startingWith(16, small), small);
  assert.deepEqual(startingWith(16, small.subarray(0, 8)), small.subarray(0, 8));
});
