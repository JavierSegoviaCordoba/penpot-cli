// Who takes the libraries: how it is asked for, and how it is said.
import assert from 'node:assert/strict';
import path from 'node:path';
import test from 'node:test';
import { commands } from '../../cli/commands.mjs';
import { engineOf } from '../../cli/engine.mjs';
import { piecesOf } from '../../cli/format/shapes.mjs';
import { pieces, takenBy } from '../../cli/print.mjs';

const lines = (t, print) => { const all = []; t.mock.method(console, 'log', text => all.push(text)); print(); return all; };
const piece = (name, engine) => ({ piece: name, name, do: 'update', state: 'good', seconds: 1, ...(engine && { engine }) });

test('Rust when nothing is said, and a page when the option or the setting asks for it', () => {
  assert.equal(engineOf(undefined, undefined), 'rust');
  assert.equal(engineOf(undefined, ''), 'rust');
  assert.equal(engineOf(undefined, 'page'), 'page');
  assert.equal(engineOf('page', 'rust'), 'page');
  assert.equal(engineOf('rust', 'page'), 'rust');
  assert.equal(engineOf(undefined, 'other/program'), path.resolve('other/program'));
  assert.throws(() => engineOf('java', undefined), /rust or page, not "java"/);
  for (const name of ['update', 'run', 'resume']) assert.ok(commands[name].options.engine, name);
});

test('each file that Rust did not take has one line with its reason', t => {
  const list = [piece('Screens', { name: 'rust' }), piece('Icons', { name: 'page', why: 'it has `keep`' }), piece('Shop')];
  assert.deepEqual(lines(t, () => takenBy(list)), ['  NOT IN RUST Icons: it has `keep`']);
  assert.deepEqual(piecesOf(list).map(x => x.engine), [{ type: 'rust' }, { type: 'page', why: 'it has `keep`' }, undefined]);
});

test('a piece says that it was in Rust', t => {
  assert.match(lines(t, () => pieces([piece('Screens', { name: 'rust' })]))[0], /1\.0 s, in Rust$/);
});

test('without the program there is one line for all the files', t => {
  const engine = { name: 'page', missing: true, why: 'the program is not there' };
  assert.deepEqual(lines(t, () => takenBy([piece('Screens', engine), piece('Icons', engine)])), ['NOTE: the program is not there, so a page of Penpot took the libraries, slower']);
});
