// Who takes the libraries: how it is asked for, and how it is said.
import assert from 'node:assert/strict';
import path from 'node:path';
import test from 'node:test';
import { commands } from '../../cli/commands.mjs';
import { advice, advised, byPage, engineOf } from '../../cli/engine.mjs';
import { piecesOf } from '../../cli/format/shapes.mjs';
import { pieces } from '../../cli/print.mjs';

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
  assert.ok(commands.status.options.engine);
});

test('a piece says that it was in Rust', t => {
  const rust = [piece('Screens', { name: 'rust' }), piece('Shop')];
  assert.deepEqual(lines(t, () => pieces(rust)).map(x => x.endsWith(', in Rust')), [true, false]);
  assert.deepEqual(piecesOf(rust).map(x => x.engine), [{ type: 'rust' }, undefined]);
});

test('a file that is already as its libraries says so, and not how long it took', t => {
  const nothing = { ...piece('Shop'), did: { libraries: 0 } }, one = { ...piece('Shop'), did: { libraries: 1 } };
  const [first, second] = lines(t, () => pieces([nothing, one]));
  assert.match(first, /it has nothing to take from its libraries$/);
  assert.match(second, / s$/);
});

test('what Rust should know ends with who mends it and the same command for a page', () => {
  assert.deepEqual(advice({ lacks: 'learn' }, ['update', 'Shop']), [
    'The Rust engine has to learn this. Report it: https://github.com/JavierSegoviaCordoba/penpot-cli/issues',
    'Meanwhile, the slow way does it: penpot-cli update Shop --engine page',
  ]);
  assert.match(advice({ lacks: 'build' }, ['status', '--all'])[0], /npm run build:native/);
  assert.deepEqual(advice({ error: 'somebody has it open' }, ['update', 'Shop']), []);
  assert.deepEqual(advised({ error: 'somebody has it open' }), { error: 'somebody has it open' });
  assert.match(advised({ error: 'no', lacks: 'learn' }).error, /^no\nThe Rust engine .*\nMeanwhile, .* --engine page$/);
});

test('the command can be copied as it is', () => {
  assert.equal(byPage(['update', 'Shop/My screens', '--engine', 'rust', '--dry']), 'penpot-cli update "Shop/My screens" --dry --engine page');
  assert.equal(byPage(['update', '--engine=rust', '--all', '--project', 'Shop & co']), 'penpot-cli update --all --project "Shop & co" --engine page');
});
