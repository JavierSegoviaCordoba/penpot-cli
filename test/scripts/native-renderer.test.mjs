// The renderer for Rust: made once, and again when the one of Penpot changes. The invented one throws and catches, in the old form.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { prepare } from '../../scripts/native-renderer.mjs';

const TRY = 0x06, TRY_TABLE = 0x1f;
const code = number => `(module (tag $e (param i32)) (func (export "f") (result i32) try (result i32) i32.const ${number} throw $e catch $e end))`;

test('the exceptions are in the final form, and it is only made when something changed', () => {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-native-')), from = path.join(home, 'from'), to = path.join(home, 'to'), fonts = path.join(home, 'fonts.json');
  const write = number => {
    fs.writeFileSync(path.join(home, 'a.wat'), code(number));
    execFileSync(process.execPath, [path.join(import.meta.dirname, '..', '..', 'node_modules', 'binaryen', 'bin', 'wasm-as'), path.join(home, 'a.wat'), '--enable-exception-handling', '--enable-reference-types', '-o', path.join(from, 'render-wasm.wasm')]);
  };
  try {
    fs.mkdirSync(from);
    fs.writeFileSync(path.join(from, 'render-wasm.js'), '// names');
    fs.writeFileSync(fonts, '{"items":[]}');
    write(7);
    assert.ok(fs.readFileSync(path.join(from, 'render-wasm.wasm')).includes(TRY));
    assert.equal(prepare(from, to, fonts), true);
    assert.ok(fs.readFileSync(path.join(to, 'render-wasm.wasm')).includes(TRY_TABLE));
    assert.deepEqual(['render-wasm.js', 'google-fonts.json'].filter(name => !fs.existsSync(path.join(to, name))), []);
    assert.equal(prepare(from, to, fonts), false);
    write(8);
    assert.equal(prepare(from, to, fonts), true);
  } finally { fs.rmSync(home, { recursive: true, force: true }); }
});
