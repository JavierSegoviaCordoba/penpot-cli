// `update` with the programs in Rust alone: what is asked to each one, in what order, and how it ends. Nothing here is real.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import { writeOutcome } from '../../cli/format/write.mjs';
import { behind } from '../../cli/take/plan.mjs';
import { missing } from '../../cli/take/fonts.mjs';
import { bench, idOf, numberOf } from './take-bench.mjs';

const guard = { refused: 'refused: it would move "Label"', kind: 'guard', problems: [{ kind: 'layers', name: 'Label', what: 'it goes' }] };
const ends = r => Object.fromEntries(r.pieces.map(x => [x.name, x.state]));

test('every file that is behind is saved as one thing, and it can be run again and undone', async t => {
  const b = bench(t, { uses: { 2: [1], 3: [1] } }), r = await b.run();
  assert.equal(r.state, 'SAVED');
  assert.equal(b.asked.jobs.length, 1, 'the files that take the same are one job');
  assert.deepEqual(b.asked.jobs[0].numbers, [2, 3]);
  const [save] = b.asked.saves;
  assert.deepEqual(save.files.map(x => x.id), [idOf(2), idOf(3)]);
  assert.deepEqual(save.taken, [2, 3].map(n => ({ file: idOf(n), library: idOf(1) })));
  assert.deepEqual(b.asked.downloads[0].free, { [idOf(2)]: 'File 2', [idOf(3)]: 'File 3' });
  assert.deepEqual([save.record.id, save.record.job, save.record.pieces.length], [r.job, true, 2]);
  assert.deepEqual(b.history(`${r.job}.job`).pieces.map(x => x.file), [idOf(2), idOf(3)]);
});

test('a dry run leaves no trace, and nobody has to have the files closed', async t => {
  const b = bench(t, { uses: { 2: [1] } }), r = await b.run({ dry: true });
  assert.equal(r.state, 'DRY RUN');
  assert.deepEqual(b.asked.downloads[0].free, {});
  assert.equal(fs.existsSync(`${b.home}/history`), false);
});

test('a file with nothing to take only gets the values of its tokens', async t => {
  const b = bench(t, { uses: { 2: [1] }, isNew: false, ends: { 2: { changes: 0 } } }), r = await b.run({ file: idOf(2) });
  assert.equal(r.state, 'NOTHING TO CHANGE');
  assert.deepEqual([b.asked.jobs[0].sync, b.asked.jobs[0].libraries.length, b.asked.jobs[0].others.length], [false, 0, 1]);
  assert.deepEqual(r.pieces[0].did, { changes: 0, libraries: 0 });
});

test('what the guard stops writes nothing, and the job stays to be run again', async t => {
  const b = bench(t, { uses: { 2: [1], 3: [1] }, ends: { 3: guard } }), r = await b.run();
  assert.equal(r.state, 'NOTHING WRITTEN');
  assert.match(r.error, /^1 of 2 pieces cannot be done: Shop\/File 3 0003$/);
  assert.equal(r.pieces[1].why, 'it would move "Label"');
  assert.equal(r.lacks, undefined);
  assert.equal(b.asked.saves.length, 0);
  assert.equal(b.history(`${r.job}.json`).state, 'NOTHING WRITTEN');
});

test('with --independent the others are saved', async t => {
  const b = bench(t, { uses: { 2: [1], 3: [1] }, ends: { 3: guard } }), r = await b.run({ independent: true });
  assert.equal(r.state, 'SAVED');
  assert.deepEqual(b.asked.saves[0].files.map(x => x.id), [idOf(2)]);
  assert.match(r['left-out'], /File 3/);
});

test('what Rust has to learn is never left out', async t => {
  const b = bench(t, { uses: { 2: [1], 3: [1] }, ends: { 3: { refused: 'a grid', kind: 'unsupported' } } }), r = await b.run({ independent: true });
  assert.deepEqual([r.state, r.lacks, b.asked.saves.length], ['NOTHING WRITTEN', 'learn', 0]);
});

test('a library goes before its files, that take it as it would be', async t => {
  const b = bench(t, { uses: { 2: [1], 3: [2] } }), r = await b.run({ file: idOf(2) });
  assert.deepEqual(b.asked.jobs.map(x => x.numbers), [[2], [3]]);
  const [{ library, libraryBefore }] = b.asked.jobs[1].libraries;
  assert.match(library, /after/);
  assert.equal(numberOf(libraryBefore), 2);
  assert.deepEqual(b.asked.saves[0].files.map(x => x.id), [idOf(2), idOf(3)]);
  assert.deepEqual(r.pieces.map(x => Boolean(x.own)), [false, true]);
});

test('a library that does not change leaves its files alone', async t => {
  const b = bench(t, { uses: { 2: [1], 3: [2] }, ends: { 2: { changes: 0 } } });
  await b.run({ file: idOf(2) });
  assert.deepEqual(b.asked.jobs.map(x => x.numbers), [[2]]);
});

test('a library that fails takes its files with it, and so does a file that nobody asked for', async t => {
  const first = await bench(t, { uses: { 2: [1], 3: [2], 4: [1] }, ends: { 2: guard } }).run({ independent: true });
  assert.deepEqual(ends(first), { 'File 2': 'bad', 'File 3': 'waits', 'File 4': 'good' });
  const other = await bench(t, { uses: { 2: [1], 3: [2] }, ends: { 3: guard } }).run({ file: idOf(2) });
  assert.equal(other.state, 'NOTHING WRITTEN');
});

test('two libraries that use each other are said, and it ends', async t => {
  const r = await bench(t, { uses: { 2: [3], 3: [2] } }).run();
  assert.match(r.pieces[0].why, /change each other without end/);
});

test('a library that is not linked any more is brought, and one that is not there is only asked for once', async t => {
  const needs = job => ({ fonts: [], libraries: [7, 8].filter(n => !job.others.some(x => numberOf(x) === n)).map(idOf) });
  const b = bench(t, { uses: { 2: [1] }, missing: [8], needs });
  assert.equal((await b.run()).state, 'SAVED');
  assert.deepEqual(b.asked.jobs[0].others.map(numberOf), [7]);
  assert.equal(b.asked.downloads.length, 2);
});

test('a font that a token gives is brought, and only that file is asked again', async t => {
  let times = 0;
  const lost = () => ((times += 1) === 1 ? { refused: 'there is no file for the font abc-1', kind: 'missing' } : {});
  const b = bench(t, { uses: { 2: [1], 3: [1] }, ends: { 3: lost }, needs: () => ({ fonts: [{ of: 'google', address: 'https://fonts.gstatic.com/s/one/v1/a.ttf' }], libraries: [] }) });
  assert.equal((await b.run()).state, 'SAVED');
  assert.deepEqual(b.asked.fonts, ['/internal/gfonts/font/one/v1/a.ttf', '/assets/by-id/abc-1']);
  assert.deepEqual(b.asked.jobs.map(x => x.numbers), [[2, 3], [3]]);
  assert.deepEqual(missing('there is no file for the font a.ttf'), { of: 'penpot', address: 'a.ttf' });
  assert.equal(missing('there is no grid'), undefined);
});

test('somebody has a file open: nothing was done', async t => {
  const b = bench(t, { uses: { 2: [1] }, download: () => ({ state: 'NOTHING WRITTEN', why: '"File 2" is open in a page; nothing written' }) }), r = await b.run();
  assert.deepEqual([r.state, r.error, b.asked.jobs.length], ['NOTHING WRITTEN', '"File 2" is open in a page; nothing written', 0]);
});

test('a save that ends without an answer is put back, and the history says how it ended', async t => {
  const die = state => (command, job, { history }) => {
    if (command === 'finish') return {};
    if (state) { fs.mkdirSync(history, { recursive: true }); fs.writeFileSync(`${history}/${job.record.id}.json`, JSON.stringify({ ...job.record, state, why: 'it died', at: 'now', files: [{ id: idOf(2), name: 'File 2', now: 3 }] })); }
    return { ended: 'killed' };
  };
  const run = state => bench(t, { uses: { 2: [1] }, save: die(state) }).run();
  const back = await run('ROLLED BACK'), saved = await run('SAVED'), nothing = await run();
  assert.deepEqual([back.state, back.error], ['ROLLED BACK', 'the program ended in the middle: it died']);
  assert.deepEqual([saved.state, saved.crash, saved.written[0].revn], ['SAVED', true, 3]);
  assert.deepEqual([nothing.state, nothing.error], ['NOTHING WRITTEN', 'the program ended before it wrote anything: killed']);
});

test('one file that could not be written says that nothing was, and not that it was only tried', async t => {
  const type = async (more, request) => writeOutcome(await bench(t, { uses: { 2: [1] }, ...more }).run({ file: idOf(2), ...request })).type;
  const save = () => ({ state: 'NOTHING WRITTEN', why: 'the server did not take it' });
  assert.equal(await type({ save }), 'nothing-written');
  assert.equal(await type({ ends: { 2: guard } }), 'nothing-written');
  assert.equal(await type({ ends: { 2: guard } }, { dry: true }), 'would-be-refused');
});

test('a save that broke, and so did what puts it back, says what is left and how it goes back', async t => {
  const save = (command, job, { history }) => {
    if (command === 'finish') return { ended: 'it broke too' };
    fs.mkdirSync(history, { recursive: true });
    fs.writeFileSync(`${history}/${job.record.id}.json`, JSON.stringify({ ...job.record, state: 'WRITING', at: 'now', files: [['File 2', 'sent'], ['File 3', 'not yet']].map(([name, state]) => ({ name, state })) }));
    return { ended: 'it broke' };
  };
  const r = await bench(t, { uses: { 2: [1], 3: [1] }, save }).run();
  assert.equal(r.state, 'ROLLBACK FAILED');
  assert.equal(r.error, `the program ended in the middle: it broke. It did not go back either: it broke too. What may have changed: "File 2". \`penpot-cli undo ${r.job}\` puts it back`);
});

test('what an undo put back is to take again, whatever the date of the server says', () => {
  const link = { id: 'l', syncedAt: '2030-01-02T00:00:00Z', modifiedAt: '2030-01-01T00:00:00Z' }, undo = { state: 'SAVED', undoes: 'a', at: '2030-01-03T00:00:00Z', files: [{ id: 'f' }] };
  assert.deepEqual(behind('f', [link], []), []);
  assert.deepEqual(behind('f', [link], [undo]), ['l']);
  assert.deepEqual(behind('g', [link], [undo]), []);
  assert.deepEqual(behind('f', [link], [{ ...undo, state: 'ROLLED BACK' }]), []);
  assert.deepEqual(behind('f', [{ ...link, syncedAt: null }], []), ['l']);
  assert.deepEqual(behind('f', [{ ...link, syncedAt: null, isIndirect: true }], []), []);
});
