// The commands as a person or a script writes them, without a server.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { commands } from '../../cli/commands.mjs';
import { names } from '../../cli/names.mjs';
import { looks, state } from '../../cli/print.mjs';
import { guardedFix } from '../../cli/extensions/data.mjs';
import { checkAction, checkRemove, ignored, using } from '../../src/penpot_cli/ops.js';

const home = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-test-'));
test.after(() => fs.rmSync(home, { recursive: true, force: true }));
const run = (...args) => spawnSync(process.execPath, [path.join(import.meta.dirname, '..', '..', 'cli', 'main.mjs'), ...args], { encoding: 'utf8', env: { ...process.env, PENPOT_CLI_HOME: home, PENPOT_CLI_SERVER: '', PENPOT_CLI_TOKEN: '', PENPOT_CLI_SESSION: '' } });
const said = t => { const lines = []; t.mock.method(console, 'log', text => lines.push(text)); return lines; };

test('every command has its help', () => {
  const all = run('--help');
  assert.equal(all.status, 0);
  for (const name of Object.keys(commands)) assert.match(all.stdout, new RegExp(`^  ${name}\\b`, 'm'));
  assert.match(run('reset', '--help').stdout, /--keep <kinds>/);
  assert.match(run('fix', '--help').stdout, /--only <ids>[^\n]*ASK/);
  assert.match(run('fix', '--help').stdout, /--design <folder>/);
  assert.match(run('fixes', '--help').stdout, /--out <folder>/);
  assert.match(run('diff', '--help').stdout, /--from <version>/);
  for (const name of ['files', 'find', 'tree', 'layer', 'components', 'tokens', 'check', 'picture', 'fixes', 'fix', 'tag']) assert.match(run(name, '--help').stdout, /--design <folder>/, `${name} has no --design`);
});

test('what is not clear is refused with exit code 1', () => {
  for (const [args, why] of [[['paint'], /there is no command "paint"/], [['text', 'File'], /it is `penpot-cli text <file> <layer> <words>`/], [['files', '--loud'], /--help/], [['files'], /penpot-cli login/]]) {
    const { status, stderr } = run(...args);
    assert.equal(status, 1);
    assert.match(stderr, why);
  }
});

test('`diff` says what looks different, file by file, and its exit code', async t => {
  await assert.rejects(commands.diff.run({}, ['Shop/Screens']), /--from "name of a version"/);
  const lines = said(t), errors = [];
  t.mock.method(console, 'error', text => errors.push(text));
  const since = { id: 'v1', label: 'before', at: '2027-01-01T10:00:00.000Z' }, asked = [];
  const board = { is: 'changed', page: 'Page 1', name: 'Checkout', id: 'b1', pixels: 12, share: 0.0123, most: 40, box: [1, 2, 3, 4], before: 'before.png', after: 'after.png', layers: [{ id: 'l1', name: 'Total', what: ['content'] }] };
  const answer = (...changed) => ({ files: [{ file: 'Screens', since, boards: 3, changed }], boards: 3, painted: 2, changed: changed.length, equal: 3 - changed.length, seconds: 1 });
  const diff = (r, more) => commands.diff.run({ from: 'before', ask: async request => { asked.push(request); return r; }, names: { files: async list => list.map(name => `id of ${name}`) }, ...more }, ['Shop/Screens']);
  assert.equal(await diff(answer()), 0);
  assert.match(lines.splice(0).join('\n'), /0 of 3 boards look different since "before"[^]*0 different, 3 equal \(1 of them not painted/);
  assert.equal(await diff(answer(board)), 5);
  assert.match(lines.splice(0).join('\n'), /changed Page 1 > Checkout \(b1\): 12 pixels, 1\.2 %, by 40 of 255 at most, in 3x4 at 1,2\n +Total \(l1\): content\n +before\.png\n +after\.png/);
  assert.equal(await diff({ ...answer(board), failed: [{ file: 'id of Shop/Screens', why: 'no memory' }] }), 6);
  assert.match(errors.join('\n'), /Shop\/Screens: no memory/);
  let outcome;
  assert.equal(await diff(answer(board), { json: true, answer: x => { outcome = x; } }), 5);
  assert.equal(outcome.surprises[0].most, 40);
  assert.deepEqual([asked[0].cmd, asked[0].files, asked[0].from, asked[0].names], ['diff', ['id of Shop/Screens'], 'before', { 'id of Shop/Screens': 'Shop/Screens' }]);
});

test('`diff --expect` fails only for what nobody said, and says what it did not compare', async t => {
  const lines = said(t), asked = [];
  const since = { id: 'v1', label: 'before', at: '2027-01-01T10:00:00.000Z' };
  const of = (name, expected, more) => ({ is: 'changed', page: 'Page 1', name, id: name, expected, surprises: [], why: [], layers: [{ id: 'l1', name: 'Photo', what: ['fills'] }], ...more });
  const good = of('Home', true), bad = of('Checkout', false, { surprises: [{ id: 'l2', name: 'Total', what: ['place and size'] }], why: ['it looks different and no layer says why'] });
  const answer = (changed, more) => ({ files: [{ file: 'Screens', since, boards: 3, changed }], boards: 3, painted: 2, changed: changed.length, equal: 3 - changed.length, surprises: changed.filter(b => !b.expected).length, expect: [{ rule: 'images', layers: 2 }, { rule: 'layer:Nothing', layers: 0 }], hidden: 1, seconds: 1, ...more });
  const diff = r => commands.diff.run({ from: 'before', expect: 'images, layer:Nothing', ask: async request => { asked.push(request); return r; }, names: { files: async list => list } }, ['Screens']);
  assert.equal(await diff(answer([good])), 0);
  assert.match(lines.splice(0).join('\n'), /expected changed Page 1 > Home[^]*1 different: 0 surprises, 1 as expected[^]*--expect images: 2 layers\n +--expect layer:Nothing: NO LAYER[^]*Not compared: 1 hidden boards/);
  assert.equal(await diff(answer([good, bad])), 5);
  assert.match(lines.splice(0).join('\n'), /SURPRISE changed Page 1 > Checkout[^]*no layer says why\n +Total \(l2\): place and size[^]*expected changed Page 1 > Home/);
  assert.deepEqual(asked[0].expect, ['images', 'layer:Nothing']);
  const library = { components: [{ name: 'button / primary', library: 'Library' }], unknown: ['the library "Lost" could not be read: no answer'] };
  assert.equal(await diff(answer([good], { library, others: 4 })), 0);
  assert.match(lines.splice(0).join('\n'), /changed in the libraries since then: button \/ primary \(Library\)\n +Could not be worked out, so it is not expected: the library "Lost"[^\n]*\nNot compared: 4 boards that --board does not name/);
});

test('files and layers by name', async () => {
  const id = '11111111-2222-3333-4444-555555555555', files = [{ id, team: 'Default', project: 'Shop', name: 'Screens' }];
  const asked = [], ask = async request => { asked.push(request); return request.cmd === 'files' ? { files } : { layers: [{ id, path: 'A > Label' }, { id, path: 'B > Label' }] }; };
  const { file, layer } = names(ask);
  assert.equal(await file('Shop/Screens'), id);
  assert.equal(await file('Shop/Screens'), id);
  assert.equal(asked.length, 1, 'a name is asked once');
  assert.equal(await file(`https://design.example.com/#/workspace?file-id=${id}`), id);
  await assert.rejects(layer(id, 'Label'), error => /can be 2 layers/.test(error.message) && error.lines.length === 2);
  files.length = 0;
  await assert.rejects(names(ask).file('Nothing'), /there is no file "Nothing"/);
});

test('the exit code says how a write ended', t => {
  said(t);
  for (const [answer, code] of [[{ state: 'SAVED', written: [] }, 0], [{ state: 'NOTHING WRITTEN', error: 'no' }, 2], [{ state: 'ROLLED BACK', error: 'no' }, 3], [{ state: 'ROLLBACK FAILED', error: 'no' }, 4], [{ state: 'NOT KNOWN', error: 'no' }, 4], [{ state: 'DRY RUN' }, 0], [{ state: 'DRY RUN', problems: [{ kind: 'texts', name: 'Label', id: 'x', what: 'a -> b' }] }, 2]]) assert.equal(state(answer), code);
});

test('a save in parts is told part by part', t => {
  const lines = said(t);
  state({ state: 'SAVED', job: 'j', written: [{ name: 'Screens', mb: 12.04, version: 'v', parts: [{ mb: 8, seconds: 2, hears: 0.1 }, { mb: 4.04, seconds: 1, hears: 0.1 }] }] });
  assert.match(lines[0], /12\.0 MB sent in 2 parts/);
  assert.match(lines[2], /part 2: 4\.0 MB, saved in 1\.0 s/);
});

test('a job that is saved and not right says so in its last line', t => {
  const lines = said(t), wrong = { state: 'NOT RIGHT', file: 'Screens', faults: { count: 2, first: [] }, moved: 0, resized: 1 }, right = { state: 'RIGHT', file: 'Library', faults: { count: 0, first: [] }, moved: 0, resized: 0 };
  looks([right, wrong], 'SAVED');
  assert.match(lines.at(-1), /^SAVED BUT NOT RIGHT: Screens\./);
  assert.match(lines.at(-1), /"verify": "must"/);
  lines.length = 0;
  looks([right], 'SAVED');
  looks([wrong], 'NOTHING WRITTEN');
  assert.ok(lines.every(line => !/BUT NOT RIGHT/.test(line)), 'only a saved job is told that');
});

// A design in a folder needs the program that `npm run build` makes, but no account and no server.
const built = fs.existsSync(path.join(import.meta.dirname, '..', '..', 'build', 'program', 'program.js'));
test('a design in a folder: read with no account, faults with their fixes, and what is missing is said', { skip: built ? false : 'run `npm run build` first' }, () => {
  const design = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-design-'));
  fs.cpSync(path.join(import.meta.dirname, '..', 'fixtures', 'design'), design, { recursive: true });
  try {
    assert.match(run('files', '--design', design).stdout, /Design/);
    const tree = run('tree', 'Design', '--design', design);
    assert.equal(tree.status, 0, tree.stderr);
    for (const name of ['Panel', 'Brand dot', 'Round dot', 'Hello Jane Doe']) assert.match(tree.stdout, new RegExp(name));
    assert.match(run('find', 'Design', 'Jane', '--design', design).stdout, /Hello Jane Doe/);

    const fixes = run('fixes', '--design', design, '--json');
    assert.equal(fixes.status, 5, 'faults are an answer, not an error');
    const { faults } = JSON.parse(fixes.stdout).outcome, by = name => faults.filter(f => f.layer.path.endsWith(name));
    // two layers with the same name: the id takes the end of their ids
    const round = by('Round dot').filter(f => /corners/.test(f.id));
    assert.equal(round.length, 2);
    assert.ok(round.every(f => /^panel-round-dot-corners-[0-9a-f]{6}$/.test(f.id) && f.repair.type === 'sure' && f.repair.fix === 'Use radius.md'));
    // a colour that is only by chance the one of a token: a fix, but a person must choose it
    assert.deepEqual(by('Brand dot').map(f => [f.id, f.repair.fix, f.repair.type]), [['panel-brand-dot-color', 'Use color.brand', 'proposed']]);
    // what a program reads, so that it does not look for words in the text
    assert.deepEqual([by('Brand dot')[0].kind, round[0].kind], [{ type: 'without-token', property: 'color' }, { type: 'token-value', property: 'corners' }]);
    // two tokens with that colour: no fix
    assert.ok(by('Green dot').every(f => f.repair.type === 'by-hand' && /color\.one, color\.two/.test(f.problem)));
    assert.match(run('fixes', '--design', design).stdout, /ASK +panel-brand-dot-color[\s\S]*FIX +panel-round-dot-corners-/);

    // a file that is written again is read again
    const where = path.join(design, 'design.json');
    fs.writeFileSync(where, fs.readFileSync(where, 'utf8').replaceAll('Hello Jane Doe', 'Hello John Doe'));
    assert.match(run('find', 'Design', 'John', '--design', design).stdout, /Hello John Doe/);

    // what is not there is said
    assert.match(run('tree', 'Design', '--design', path.join(design, 'nothing')).stderr, /files\.json/);
    fs.rmSync(path.join(design, 'files.json'));
    assert.match(run('files', '--design', design).stderr, /files\.json/);
  } finally {
    run('stop', '--design', design);
    fs.rmSync(design, { recursive: true, force: true });
  }
});

test('a link says an action that Penpot knows, and where it goes', () => {
  for (const right of [{ type: 'navigate-to', destination: '1' }, { type: 'previous-screen' }, { type: 'close-overlay' }, { type: 'open-url', url: 'https://example.com' }]) assert.equal(checkAction(right), right);
  assert.throws(() => checkAction({ 'action-type': 'navigate', destination: '1' }), /has a type: navigate-to/);
  assert.throws(() => checkAction(undefined), /has a type/);
  assert.throws(() => checkAction({ type: 'navigate-to' }), /needs destination/);
  assert.throws(() => checkAction({ type: 'navigate-to', destination: '1', url: 'x' }), /does not take url/);
});

test('a hidden layer of a copy is not removed in silence', () => {
  const copy = { name: 'chip', isComponentCopyInstance: () => true }, board = { name: 'board', isComponentCopyInstance: () => false };
  assert.throws(() => checkRemove({ name: 'icon', hidden: true, parent: { name: 'row', parent: copy } }), /icon is inside a copy \(chip\) and already hidden/);
  for (const right of [{ name: 'icon', hidden: false, parent: copy }, { name: 'icon', hidden: true, parent: board }]) assert.equal(checkRemove(right), right);
});

test('a value that Penpot does not take is said, also beside a token with a name alike', () => {
  using({}, { ignored: () => [] });
  const layer = { id: 'a', width: 100, height: 50, opacity: 1 };
  assert.deepEqual(ignored(layer, { width: 200, tokens: { 'line.md': ['stroke-width'] } }), ['width is 100 and not 200']);
  assert.deepEqual(ignored(layer, { width: 200, tokens: { 'size.md': ['width'] } }), []);
  assert.deepEqual(ignored({ ...layer, x: 5 }, { x: 9, tokens: { 'size.md': ['layout-item-max-w'] } }), ['x is 5 and not 9']);
});

test('`swap` writes on the new copy, also when Penpot leaves it in another place', async () => {
  // A copy in the page with swapped pieces ends behind other layers. Where it was there is now the main of its new component.
  const wide = { id: 'wide' }, page = { children: [] }, written = [];
  const layer = (id, component, more) => new Proxy({ id, parent: page, interactions: [], component: () => component, ...more }, {
    set: (one, key, value) => { written.push(`${id}.${String(key)}`); one[key] = value; return true },
  });
  const main = layer('main', wide, { name: 'bar', x: 0, y: 0, width: 460, height: 60 }), others = [layer('one'), layer('two')];
  const old = { id: 'copy', name: 'mine', parent: page, interactions: [], x: 1000, y: 1300, width: 400, height: 60, component: () => ({ id: 'narrow' }) };
  const copy = layer('copy', wide, { name: 'bar', x: 1000, y: 1290, width: 400, height: 60 }), helped = [];
  page.children = [...others, main, old];
  old.swapComponent = () => { page.children = [others[0], copy, others[1], main] };
  const help = Object.fromEntries(['giveSize', 'givePlaceTokens', 'giveCorners', 'thinInside'].map(name => [name, id => { helped.push(id) }]));
  const ctx = {
    ...help, shape: async id => page.children.find(one => one.id === id), component: () => wide, givenName: () => 'mine', placeTokens: () => ({}), placeCorners: () => ({}),
    givenSize: () => ({}), said: () => ({}), settle: async () => {}, giveBack: async (_, id) => { helped.push(id) },
  };
  await using({}, ctx).swap({ id: 'copy', component: 'wide' });
  assert.deepEqual([copy.name, copy.x, copy.y, written], ['mine', 1000, 1300, ['copy.x', 'copy.y', 'copy.name']]);
  assert.deepEqual([...new Set(helped)], ['copy']);
  assert.deepEqual(page.children.map(one => one.id), ['one', 'copy', 'two', 'main'], 'it stays where Penpot leaves it');
});

test('`resume --fix` looks at the data of a plugin as `run` does', () => {
  const notes = { name: 'notes', data: { namespace: 'notes', check: ({ value }) => (value === 'bad' ? 'it is not right' : null) } }, op = value => ({ op: 'plugin-data', namespace: 'notes', key: 'k', value });
  for (const ops of [{ 2: op('bad') }, [op('bad')]]) assert.throws(() => guardedFix([notes], { ops }), /does not take this/);
  assert.deepEqual(guardedFix([notes], { ops: { 1: null, 2: op('good') } }).ops, { 1: null, 2: op('good') });
});
