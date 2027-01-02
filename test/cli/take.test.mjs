// `update` with the programs in Rust alone: what is asked to each one, in what order, and how it ends. Nothing here is real.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import { writeOutcome } from '../../cli/format/write.mjs';
import { spawn } from 'node:child_process';
import { history as historyIn } from '../../cli/take/history.mjs';
import { programs as inRust } from '../../cli/take/programs.mjs';
import { behind, halfChanged } from '../../cli/take/plan.mjs';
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
  assert.deepEqual(save.taken, [2, 3].map(n => ({ file: idOf(n), library: idOf(1), revn: 7, project: 'p' })));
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
  const back = { state: 'ROLLED BACK', marked: true, back: undo.at, at: '2030-01-01T00:00:00Z', files: [{ id: 'f', state: 'as before' }, { id: 'g', state: 'not yet' }] };
  assert.deepEqual([behind('f', [link], [back]), behind('g', [link], [back])], [['l'], []], 'a write that went back after its marks');
  assert.deepEqual(behind('f', [link], [{ ...undo, state: 'ROLLED BACK' }]), []);
  assert.deepEqual(behind('f', [{ ...link, syncedAt: null }], []), ['l']);
  assert.deepEqual(behind('f', [{ ...link, syncedAt: null, isIndirect: true }], []), []);
});

test('a file that a write left half changed is not updated until it is put back', async t => {
  const left = { id: 'a', state: 'ROLLBACK FAILED', at: '2030-01-03T00:00:00Z', files: [{ n: 1, id: idOf(2), name: 'File 2', state: 'not back' }, { n: 2, id: idOf(3), name: 'File 3', state: 'as before' }] };
  const write = (b, records, n = 1) => { const all = `${b.home}/history`; fs.mkdirSync(all, { recursive: true }); for (const x of records) fs.writeFileSync(`${all}/${x.id}.json`, JSON.stringify(x)); fs.writeFileSync(`${all}/a.${n}.delta`, ''); };
  const run = async (file, records, n) => { const b = bench(t, { uses: { 2: [1], 3: [1] } }); write(b, records, n); return b.run({ file: idOf(file) }); };
  const r = await run(2, [left]);
  assert.deepEqual([r.state, r.error], ['NOTHING WRITTEN', '"File 2" was left half changed by "a", that could not go back: `penpot-cli undo a` first, or `restore` one of its versions']);
  assert.equal((await run(3, [left])).state, 'SAVED', 'another file');
  assert.equal((await run(2, [{ ...left, undone: 'b' }])).state, 'SAVED', 'it was undone');
  assert.equal((await run(2, [{ ...left, settled: true }])).state, 'SAVED', 'there was nothing left to undo');
  assert.equal((await run(2, [left, { id: 'r', state: 'SAVED', restored: true, at: '2030-01-04T00:00:00Z', files: [{ id: idOf(2) }] }])).state, 'SAVED', 'a version was put back after');
  assert.equal((await run(2, [left], 9)).state, 'SAVED', 'nothing is kept to undo it');
  assert.equal(halfChanged([idOf(2)], [left], () => true).job, 'a');
});

test('many that start at the same moment have a job each', async t => {
  const { home } = bench(t, { uses: {} }), folder = `${home}/history`, file = JSON.stringify(new URL('../../cli/take/history.mjs', import.meta.url).href);
  const code = `const { history } = await import(${file}); const h = history(process.argv[1]); process.stdout.write('ready\\n'); process.stdin.once('data', () => { const ids = Array.from({ length: 25 }, () => h.newId('update all', new Date(0))); console.log(ids.join()); process.exit(); });`;
  const all = Array.from({ length: 8 }, () => spawn(process.execPath, ['--input-type=module', '-e', code, folder], { stdio: ['pipe', 'pipe', 'inherit'] }));
  const said = all.map(x => { let text = ''; x.stdout.on('data', chunk => { text += chunk; }); return { ready: new Promise(ok => { x.stdout.once('data', ok); }), end: new Promise(ok => { x.on('close', () => ok(text.trim().split('\n')[1].split(','))); }) }; });
  await Promise.all(said.map(x => x.ready));
  for (const x of all) x.stdin.write('go');
  const ids = (await Promise.all(said.map(x => x.end))).flat();
  assert.deepEqual([ids.length, new Set(ids).size], [200, 200]);
  assert.deepEqual(historyIn(folder).records(), [], 'a name that is kept is no write');
});

test('out of memory is said, and it is nothing that Rust has to learn', async t => {
  const text = 'memory allocation of 1073741824 bytes failed', one = await bench(t, { uses: { 2: [1] }, ends: { 2: { refused: 'Not enough memory resources are available to process this command. (os error 8)', kind: 'unsupported' } } }).run();
  assert.deepEqual([one.lacks, one.pieces[0].why], [undefined, 'there is not enough memory free in this computer: close other programs and run it again']);
  // A program that dies as one without memory: this same Node, that knows none of its arguments.
  const { home } = bench(t, { uses: {} }), script = `${home}/dies.cjs`, before = process.env.NODE_OPTIONS;
  fs.writeFileSync(script, `if (process.argv.length > 1 && !process.env.PENPOT_CLI_TAKE) { console.error(${JSON.stringify(text)}); process.exit(134); }`);
  process.env.NODE_OPTIONS = `--require ${JSON.stringify(script.replaceAll('\\', '/'))}`;
  t.after(() => { if (before === undefined) delete process.env.NODE_OPTIONS; else process.env.NODE_OPTIONS = before; });
  const programs = inRust({ account: { slug: 'nobody', url: 'http://localhost' }, engine: process.execPath, say: () => {} });
  await assert.rejects(programs.update('a-job.json'), error => /not enough memory/.test(error.message) && error.lacks === undefined);
});
