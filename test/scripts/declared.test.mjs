// What is declared by hand is true: our functions and the ones of Penpot that it names are there. It reads what the build brought.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { report } from '../../scripts/changes/report.mjs';
import { tree } from '../../scripts/changes/tree.mjs';
import { adapted } from '../../scripts/penpot/adapted.mjs';
import { source } from '../../scripts/penpot/pins.mjs';
import { vendor } from '../../scripts/vendor.mjs';

const here = tree(path.join(import.meta.dirname, '..', '..')), penpot = tree(path.join(vendor, 'source'));
const brought = file => source.paths.some(at => `/${file}`.startsWith(at));

test('every function of ours in adapted.mjs is in its file', () => {
  for (const { file, names = [] } of adapted) {
    assert.ok(here.read(file), file);
    for (const name of names) assert.ok(here.named(file).has(name), `${file} ${name}`);
  }
});

test('every form of Penpot in adapted.mjs is in its file', () => {
  for (const [file, names = []] of adapted.flatMap(({ from }) => from).filter(([file]) => brought(file))) {
    assert.ok(fs.existsSync(path.join(vendor, 'source', file)), file);
    for (const name of names) assert.ok(penpot.named(file).has(name), `${file} ${name}`);
  }
});

test('the report says what to do, where, and that nothing was changed', () => {
  const pinned = { version: '1.0.0', commit: 'a' }, todo = 'read it', found = [{ kind: 'changed', name: 'paint', file: 'x.cljs', ours: 'src/a.cljs' }];
  const sections = [{ title: 'One', todo, found }, { title: 'Two', todo, found: [] }];
  const text = report({ pinned, target: { version: '1.1.0', commit: 'b' }, moved: null, sections, taken: [{ path: 'src/', files: 3, changed: ['x'], added: [], gone: [] }] });
  for (const part of ['Penpot 1.1.0 (b); here 1.0.0 (a).', 'One: 1. Read it.', 'changed  paint  x.cljs', 'here: src/a.cljs', 'src/  1 changed, 0 new, 0 gone, of 3', 'Nothing to do in: two.', 'Nothing was changed here.']) assert.ok(text.includes(part), `${part}\n${text}`);
  assert.match(report({ pinned, target: pinned, moved: null, sections: [], taken: [] }), /no newer release/);
});
