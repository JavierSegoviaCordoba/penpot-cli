// What a program reads with `--json`: docs/json.md. A change here that takes something away or changes it makes `format` go up.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { checkOutcome, diffOutcome, statusOutcome } from '../../cli/format/checks.mjs';
import { format } from '../../cli/format/envelope.mjs';
import { faultsOutcome } from '../../cli/format/faults.mjs';
import { picturesOutcome } from '../../cli/format/pictures.mjs';
import { historyOutcome, tokensOutcome, treeOutcome } from '../../cli/format/reading.mjs';
import { reasoned, restoredOutcome, serverOutcome, writeOutcome } from '../../cli/format/write.mjs';

const root = path.join(import.meta.dirname, '..', '..');
/** A null, or a field without a value, that JSON would leave out: neither can be in an answer. */
function whole(value, way = '') {
  assert.ok(value !== null && value !== undefined, `${way} has no value`);
  if (typeof value === 'object') for (const [key, x] of Object.entries(value)) whole(x, `${way}/${key}`);
  return value;
}
const good = { piece: 'one', do: 'ops', state: 'good' }, bad = { piece: 'two', do: 'edit', state: 'bad', why: 'no such layer', problems: [{ kind: 'texts', page: 'Page 1', name: 'Label', id: 'x', what: 'a -> b' }] };
const waits = { piece: 'three', do: 'update', own: true, state: 'waits', why: 'not tried: it needs "two"' };

test('a write says how it ended, with only what there is then', () => {
  const written = [{ id: 'f1', name: 'Screens', revn: 42, version: 'v1', parts: [{}, {}], note: 'it went whole' }, { id: 'f2', name: 'More', revn: 3 }];
  const saved = whole(writeOutcome({ state: 'SAVED', job: 'job-1', written, fixed: [{ id: 'a' }], left: [{ id: 'b' }], names: { $a: 'x' }, returned: 7 }));
  assert.deepEqual(saved, {
    type: 'saved', job: 'job-1',
    files: [{ id: 'f1', name: 'Screens', revision: 42, version: { type: 'kept', id: 'v1' }, parts: 2 }, { id: 'f2', name: 'More', revision: 3, version: { type: 'earlier' }, parts: 1 }],
    fixed: ['a'], left: ['b'], pieces: [], checks: [], names: { $a: 'x' }, returned: [7], notes: ['it went whole'],
  });
  const part = whole(writeOutcome({ state: 'SAVED', job: 'job-1', written, pieces: [good, bad, waits], 'left-out': '1 of 3 pieces cannot be done' }));
  assert.deepEqual([part.type, part.leftOut.map(x => x.piece)], ['partly-saved', ['two', 'three']]);
  assert.deepEqual(part.pieces.map(x => [x.end.type, x.automatic]), [['good', false], ['bad', false], ['not-tried', true]]);
  assert.deepEqual(part.pieces[1].end.problems, ['texts Page 1 > Label (x): a -> b']);
  for (const [answer, type] of [
    [{ state: 'DRY RUN', sends: [{ id: 'f1', name: 'Screens' }] }, 'dry-run'], [{ state: 'DRY RUN', problems: bad.problems }, 'would-be-refused'], [{ state: 'NOTHING TO CHANGE', written: [] }, 'nothing-to-change'],
    [{ state: 'NOTHING WRITTEN', error: 'no' }, 'nothing-written'], [{ state: 'NOTHING WRITTEN', error: 'no', job: 'job-1', pieces: [bad] }, 'job-not-written'], [{ state: 'NOTHING WRITTEN', error: 'no', pieces: [bad] }, 'would-be-refused'],
    [{ state: 'ROLLED BACK', error: 'no', job: 'job-1' }, 'rolled-back'], [{ state: 'ROLLBACK FAILED', error: 'no', job: 'job-1' }, 'rollback-failed'], [{ state: 'NOT KNOWN', error: 'no' }, 'not-known'],
  ]) assert.equal(whole(writeOutcome(answer)).type, type);
  assert.equal(whole(restoredOutcome({ state: 'SAVED', id: 'f1', file: 'Screens', revn: 4, version: 'v0', job: 'job-2' })).files[0].version.id, 'v0');
  assert.equal(whole(restoredOutcome({ state: 'SAVED', id: 'f1', file: 'Screens', revn: 4, version: 'v0' })).type, 'nothing-to-change');
  assert.equal(whole(serverOutcome({ state: 'ROLLED BACK', error: 'no' })).type, 'rolled-back');
});

test('each fault says what can be done with it', () => {
  const fault = more => ({ id: 'a', file: 'Library', 'file-id': 'f1', page: 'Page 1', layer: 'Button > label', 'layer-id': 'l1', kind: { type: 'own-value', property: 'color' }, problem: 'two are the same', ...more });
  const pictures = [{ themes: [{ group: 'Mode', name: 'Dark' }], before: 'b.png', after: 'a.png' }];
  const { type, faults } = whole(faultsOutcome({ faults: [
    fault({ fix: 'Use one', pictures }), fault({ fix: 'Use one', ask: true }), fault({ proposals: [{ id: 'a:1', fix: 'the first' }, { id: 'a:2', fix: 'the second', why: 'it is of a copy' }] }), fault({ why: 'it is of a copy', tried: 'Use one' }), fault({ from: 'notes' }),
  ] }, {}, 1));
  assert.equal(type, 'complete');
  assert.deepEqual(faults.map(x => x.repair), [
    { type: 'sure', fix: 'Use one', pictures: [{ combination: { type: 'chosen', themes: [{ group: 'Mode', name: 'Dark' }] }, before: 'b.png', after: 'a.png' }] },
    { type: 'proposed', fix: 'Use one', pictures: [] },
    { type: 'choice', options: [{ id: 'a:1', fix: 'the first', pictures: [] }], discarded: [{ id: 'a:2', fix: 'the second', why: 'it is of a copy' }] },
    { type: 'impossible', fix: 'Use one', why: 'it is of a copy' }, { type: 'by-hand' },
  ]);
  assert.deepEqual(faults[0].kind, { type: 'own-value', property: 'color' });
  assert.deepEqual([faults[0].file, faults[0].layer, faults[0].from, faults[4].from], [{ id: 'f1', name: 'Library' }, { id: 'l1', path: 'Button > label' }, 'penpot-cli', 'notes']);
});

test('what was not looked at is never an answer without faults', () => {
  const failed = [{ file: 'f1', why: 'no memory' }];
  assert.deepEqual(whole(faultsOutcome({ faults: [], failed }, { f1: 'Library' }, 2)), { type: 'partial', faults: [], notLooked: [{ file: { id: 'f1', name: 'Library' }, why: 'no memory' }] });
  assert.equal(whole(faultsOutcome({ faults: [], failed }, {}, 1)).type, 'failed');
  const themeless = { kind: 'value', attr: 'theme', id: 'f1', page: '', name: 'Shop', what: 'no theme is on' };
  const check = whole(checkOutcome({ file: 'Shop', 'out-of-place': [{ id: 'l2', page: 'Page 1', path: 'A > B', pos: 1.005, size: 0 }], faults: [themeless, { kind: 'own', attr: 'fills', id: 'l1', page: 'Page 1', board: 'Card', copy: 'Card', name: 'label', what: 'another colour' }] }, 'f1'));
  assert.deepEqual([check.type, check.notLooked.length, check.faults.map(x => [x.type, x.layer.path])], ['partial', 1, [['own-value', 'Card > label'], ['out-of-place', 'A > B']]]);
  const status = whole(statusOutcome({ files: [{ id: 'f1', name: 'A', libraries: [{ id: 'l', name: 'Library' }], layers: [] }, { id: 'f2', name: 'B', libraries: [], layers: [], 'no-theme': true }, { id: 'f3', name: 'C', libraries: [], layers: [] }] }));
  assert.deepEqual([status.type, status.files.map(x => x.file.name), status.notLooked.map(x => x.file.name)], ['partial', ['A'], ['B']]);
});

test('the pictures say their board, all their themes and what is missing in them', () => {
  const themes = [{ group: 'Brand', name: 'Blue + White' }, { group: '', name: 'Winter' }];
  const picture = { id: 'b1', name: 'Home', path: 'home.png', themes, layers: [{ id: 'l1', name: 'Title', type: 'text', x: 1, y: 2, w: 3, h: 4, text: 'Hi' }] };
  const right = whole(picturesOutcome({ pictures: [picture, { id: 'b2', name: 'Other', path: 'other.png' }] }));
  assert.equal(right.type, 'complete');
  assert.deepEqual(right.pictures.map(x => x.combination), [{ type: 'chosen', themes }, { type: 'as-saved' }]);
  assert.deepEqual(right.pictures[0].layers, [{ id: 'l1', name: 'Title', type: 'text', x: 1, y: 2, width: 3, height: 4, text: 'Hi', stroke: 0 }]);
  const part = whole(picturesOutcome({ pictures: [{ ...picture, incomplete: true }], unknown: [{ themes, token: 'color.gone', why: 'not in the active sets' }] }));
  assert.deepEqual([part.type, part.problems.map(x => x.type)], ['partial', ['token-without-value', 'not-painted']]);
});

test('a comparison has apart what was expected, and a board of only one of both has one picture', () => {
  const since = { id: 'v1', label: 'before', at: '2027-01-01T10:00:00.000Z' };
  const changed = [{ is: 'changed', id: 'b1', page: 'Page 1', name: 'Home', pixels: 12, share: 0.1, most: 40, box: [1, 2, 3, 4], before: 'b.png', after: 'a.png', layers: [{ id: 'l1', name: 'Total', what: ['content'] }] }, { is: 'new', id: 'b2', page: 'Page 1', name: 'More', after: 'more.png' }, { is: 'gone', id: 'b3', page: 'Page 1', name: 'Less', before: 'less.png', expected: true }];
  const r = whole(diffOutcome({ files: [{ id: 'f1', file: 'Shop', since, boards: 3, equal: 0, changed }], boards: 3, painted: 1, equal: 0 }, {}));
  assert.deepEqual([r.surprises.map(x => x.type), r.expected.map(x => [x.type, x.picture])], [['changed', 'added'], [['removed', 'less.png']]]);
  assert.deepEqual([r.surprises[0].box, r.surprises[0].unexpected[0].changes], [{ x: 1, y: 2, width: 3, height: 4 }, ['content']]);
});

test('what only reads says each thing without a hole', () => {
  const tree = whole(treeOutcome({ layers: [{ page: 'Page 1', id: 'a', name: 'Card', type: 'frame', main: 'Card', inside: [{ id: 'b', name: 'Row', type: 'frame', 'copy-of': 'Row', library: 'Library', inside: 3 }] }] })).layers[0].layer;
  assert.deepEqual([tree.component.type, tree.inside.layers[0].component, tree.inside.layers[0].inside], ['main', { type: 'copy', name: 'Row', variant: {}, library: 'Library' }, { type: 'not-shown', count: 3 }]);
  const { tokens } = whole(tokensOutcome({ tokens: [{ set: 'core', name: 'a', type: 'spacing', value: '{b} * 2', now: 16 }, { set: 'core', name: 'c', type: 'color', value: '{gone}', why: 'no such token' }], themes: [] }));
  assert.deepEqual(tokens.map(x => x.value), [{ type: 'resolved', written: '{b} * 2', now: '16' }, { type: 'unresolved', written: '{gone}', why: 'no such token' }]);
  const { jobs } = whole(historyOutcome([{ id: 'j1', name: 'fix', at: 'now', state: 'SAVED', undone: 'j2', files: [{ id: 'f1', name: 'Shop', layers: 2 }] }, { id: 'j2', name: 'undo', at: 'now', state: 'NOTHING WRITTEN', why: 'no' }]));
  assert.deepEqual(jobs.map(x => x.end), [{ type: 'undone', by: 'j2' }, { type: 'nothing-written', why: 'no' }]);
});

test('with `--json` there is one answer and nothing else, also when it fails', () => {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-format-'));
  try {
    const run = (...args) => spawnSync(process.execPath, [path.join(root, 'cli', 'main.mjs'), ...args, '--json'], { encoding: 'utf8', env: { ...process.env, PENPOT_CLI_HOME: home, PENPOT_CLI_SERVER: '', PENPOT_CLI_TOKEN: '', PENPOT_CLI_SESSION: '' } });
    for (const [args, type, outcome] of [[['text', 'File'], 'text', 'nothing-written'], [['files'], 'files', 'failed'], [['files', '--loud'], 'files', 'failed'], [['picture', 'File'], 'picture', 'failed'], [['create', 'Shop', 'File'], 'create', 'nothing-written']]) {
      const { status, stdout, stderr } = run(...args), answer = whole(JSON.parse(stdout));
      assert.deepEqual([status, stderr, answer.format, answer.command, answer.outcome.type], [1, '', format, { type }, outcome]);
      assert.ok(answer.outcome.error.message);
    }
    assert.deepEqual(JSON.parse(run('extension').stdout).outcome, { type: 'complete', extensions: [] });
    const { outcome } = JSON.parse(run('stop', '--design', home).stdout);
    assert.deepEqual([outcome.type, outcome.said], ['done', ['it was not running']]);
  } finally { fs.rmSync(home, { recursive: true, force: true }); }
});

test('`version` says the format with no account nor server, so a program looks at it before a write', { skip: fs.existsSync(path.join(root, 'build', 'program', 'penpot.json')) ? false : 'run `npm run build` first' }, () => {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-version-'));
  try {
    const env = { ...process.env, PENPOT_CLI_HOME: home, PENPOT_CLI_SERVER: '', PENPOT_CLI_TOKEN: '', PENPOT_CLI_SESSION: '' };
    const r = spawnSync(process.execPath, [path.join(root, 'cli', 'main.mjs'), 'version', '--json'], { encoding: 'utf8', env });
    const { version } = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8')), { version: penpot } = JSON.parse(fs.readFileSync(path.join(root, 'build', 'program', 'penpot.json'), 'utf8'));
    assert.deepEqual([r.status, JSON.parse(r.stdout)], [0, { format, command: { type: 'version' }, outcome: { type: 'complete', version, penpot } }]);
  } finally { fs.rmSync(home, { recursive: true, force: true }); }
});

test('an error says why the first pieces failed, as some only read that', () => {
  const failed = n => ({ piece: `piece ${n}`, state: 'bad', why: `reason ${n}` }), error = 'some pieces cannot be done';
  assert.equal(reasoned({ error, pieces: [good, failed(1), waits] }).error, `${error}\npiece 1: reason 1`);
  assert.equal(reasoned({ error, pieces: [1, 2, 3, 4, 5].map(failed) }).error, `${error}\npiece 1: reason 1\npiece 2: reason 2\npiece 3: reason 3\n... and 2 more`);
  for (const same of [{ state: 'SAVED', pieces: [good] }, { error }, { error: 'it was reason 1', pieces: [failed(1)] }]) assert.equal(reasoned(same), same);
});
