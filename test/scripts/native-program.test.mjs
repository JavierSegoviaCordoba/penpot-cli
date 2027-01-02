// How the programs in Rust get to their place, and what the build says without them. Nothing is compiled here.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { cargo, makeIfPossible, replace } from '../../scripts/native-program.mjs';

test('the new program takes the place of the one of before, and nothing else is left', t => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-native-'));
  t.after(() => fs.rmSync(folder, { recursive: true, force: true }));
  const from = path.join(folder, 'made'), to = path.join(folder, 'there', 'program');
  for (const text of ['one', 'two']) {
    fs.writeFileSync(from, text);
    replace(from, to);
    assert.equal(fs.readFileSync(to, 'utf8'), text);
  }
  assert.deepEqual(fs.readdirSync(path.dirname(to)), ['program']);
});

test('without Rust, or when it cannot be built, the build goes on, says how to have it and leaves no old program', t => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-native-')), at = path.join(folder, 'program');
  t.after(() => fs.rmSync(folder, { recursive: true, force: true }));
  for (const [how, said] of [
    [{ version: () => undefined }, /there is no Rust here.*npm run build:native/],
    [{ version: () => 'cargo 1', build() { throw new Error('it is too old\nand more'); } }, /it is too old: /],
  ]) {
    fs.writeFileSync(at, 'of another build');
    assert.match(makeIfPossible({ ...how, at: [at] }), said);
    assert.deepEqual(fs.readdirSync(folder), []);
  }
  assert.equal(makeIfPossible({ version: () => 'cargo 1', build() {}, at: [at] }), undefined);
});
