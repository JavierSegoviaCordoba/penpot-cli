// How the program in Rust gets to its place, and what the build says without it. Nothing is compiled here.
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

test('without Rust, or when it cannot be built, the build goes on and says how to have it', () => {
  assert.equal(cargo('there-is-no-such-command'), undefined);
  assert.match(makeIfPossible({ version: () => undefined }), /there is no Rust here.*npm run build:native/);
  assert.match(makeIfPossible({ version: () => 'cargo 1', build() { throw new Error('it is too old\nand more'); } }), /it is too old: /);
  assert.equal(makeIfPossible({ version: () => 'cargo 1', build() {} }), undefined);
});
