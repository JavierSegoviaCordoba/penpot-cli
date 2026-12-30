// The extensions, with an invented one: a plugin of notes. No server is asked.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { guarded, guardedPiece, marksOfAll } from '../../cli/extensions/data.mjs';
import { faultsOf } from '../../cli/extensions/rules.mjs';
import { checked } from '../../cli/extensions/shape.mjs';

const home = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-extensions-'));
test.after(() => fs.rmSync(home, { recursive: true, force: true }));

const notes = (version = '1.0.0', more = '') => `export default {
  api: 1, name: 'notes', version: '${version}', summary: 'Notes in the layers',
  data: { namespace: 'notes' },
  commands: { hello: { args: '<who>', summary: 'says hello', options: { loud: ['', 'in capitals'] }, alone: true, run(c, [who]) { c.say(c.options.loud ? who.toUpperCase() : who); return 0; } } },
  ${more}
};`;
/** Not the one that waits: a server of this same process has to be able to answer. */
const run = (...args) => new Promise(resolve => {
  const child = spawn(process.execPath, [path.join(import.meta.dirname, '..', '..', 'cli', 'main.mjs'), ...args], { env: { ...process.env, PENPOT_CLI_HOME: home, PENPOT_CLI_SERVER: '', PENPOT_CLI_TOKEN: '', PENPOT_CLI_SESSION: '' } });
  let stdout = '', stderr = '';
  child.stdout.on('data', x => { stdout += x; });
  child.stderr.on('data', x => { stderr += x; });
  child.on('close', status => resolve({ status, stdout, stderr }));
});
const folder = (name, text) => { const at = path.join(home, name); fs.mkdirSync(at, { recursive: true }); fs.writeFileSync(path.join(at, 'penpot-cli.js'), text); return at; };

test('it is added from a folder, used, updated and removed', async () => {
  const at = folder('plugin', notes());
  assert.match((await run('extension')).stdout, /no extensions/);
  const added = await run('extension', 'add', at);
  assert.equal(added.status, 0, added.stderr);
  assert.match(added.stdout, /added: notes 1\.0\.0[^]*commands: hello/);
  assert.match((await run('--help')).stdout, /^Extensions\n {2}notes <command>/m);
  assert.match((await run('notes')).stdout, /hello <who>/);
  assert.match((await run('notes', 'hello', '--help')).stdout, /--loud/);
  assert.equal((await run('notes', 'hello', 'Jane', '--loud')).stdout, 'JANE\n');
  assert.match((await run('notes', 'bye')).stderr, /"notes" has no command "bye"/);
  assert.match((await run('notes', 'hello')).stderr, /it is `penpot-cli notes hello <who>`/);

  fs.writeFileSync(path.join(at, 'penpot-cli.js'), notes('1.1.0'));
  assert.match((await run('extension')).stdout, /1\.0\.0/, 'it does not change by itself');
  assert.match((await run('extension', 'update')).stdout, /notes: 1\.0\.0 -> 1\.1\.0/);
  assert.match((await run('extension', 'update', 'notes')).stdout, /there is nothing new/);
  assert.equal((await run('extension', 'remove', 'notes')).status, 0);
  assert.match((await run('notes', 'hello', 'Jane')).stderr, /there is no command "notes"/);
});

test('it is added with the address that Penpot asks for', async t => {
  const server = http.createServer(({ url }, answer) => { if (url === '/app/penpot-cli.js') answer.end(notes()); else answer.end('<!doctype html>'); });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  t.after(() => server.close());
  const at = `http://127.0.0.1:${server.address().port}`;
  assert.match((await run('extension', 'add', `${at}/other/manifest.json`)).stderr, /has nothing for penpot-cli/);
  const { status, stderr } = await run('extension', 'add', `${at}/app/manifest.json`);
  assert.equal(status, 0, stderr);
  assert.match((await run('extension', 'add', folder('same-name', notes()))).stderr, /there is an extension "notes" already/);
  await run('extension', 'remove', 'notes');
  assert.match((await run('extension', 'add', 'http://design.example.com/manifest.json')).stderr, /https/);
});

test('one that does not work is refused, and one that was changed by hand does not run', async () => {
  assert.match((await run('extension', 'add', folder('broken', 'export default {'))).stderr, /it does not start/);
  assert.match((await run('extension', 'add', folder('command', notes().replace("name: 'notes'", "name: 'fixes'")))).stderr, /"fixes" is a command of penpot-cli/);
  assert.equal((await run('extension', 'add', folder('right', notes()))).status, 0);
  assert.match((await run('extension')).stdout, /notes/);
  const there = path.join(home, 'extensions', 'notes'), file = path.join(there, fs.readdirSync(there).find(x => x.endsWith('.mjs')));
  fs.appendFileSync(file, '\n// changed');
  assert.match((await run('notes', 'hello', 'Jane')).stderr, /is not the file that was added/);
  await run('extension', 'remove', 'notes');
});

test('one that fails says which one it is', async () => {
  const bad = notes('1.0.0').replace("c.say(c.options.loud ? who.toUpperCase() : who); return 0;", "return who.nothing.there;");
  assert.equal((await run('extension', 'add', folder('fails', bad))).status, 0);
  const { status, stderr } = await run('notes', 'hello', 'Jane');
  assert.equal(status, 1);
  assert.match(stderr, /^the extension "notes" failed: Cannot read[^\n]*\n\s+at \S*run/);
  await run('extension', 'remove', 'notes');
});

const extension = checked({
  api: 1, name: 'notes', version: '1.0.0', summary: 'Notes', read: async ({ page }) => page('return 1'),
  data: { namespace: 'notes', check: ({ in: place, value }) => (value === 'bad' ? `not in a ${place}` : null), marks: () => ({ revision: String(Math.random()) }) },
  rules: [{ id: 'empty', summary: 'A note without words', find: read => read.faults }],
});
const op = (value, more = {}) => ({ op: 'plugin-data', namespace: 'notes', key: 'note', value, ...more });

test('the data of its plugin is looked at before it is sent, and its marks go with it', () => {
  const other = { op: 'set', id: 'a', name: 'Title' };
  assert.deepEqual(guarded([extension], [other]), [other], 'what is not of the plugin is not touched');
  const [first, second, mark, ...rest] = guarded([extension], [op('Hello', { id: 'a' }), other]);
  assert.deepEqual([first, second, rest.length], [op('Hello', { id: 'a' }), other, 0]);
  assert.deepEqual([mark.key, mark.id], ['revision', undefined]);
  assert.equal(marksOfAll([extension]).notes.revision, mark.value, 'one command has the same marks in all of its files');
  assert.throws(() => guarded([extension], [op('bad', { id: 'a' })]), error => /"notes" does not take this/.test(error.message) && /not in a layer/.test(error.lines[0]));
  assert.throws(() => guardedPiece([extension], { pieces: [{ ops: [op('bad')] }] }), /does not take/);
  assert.equal(guarded([extension], [op(null)]).length, 2, 'what is taken away is not looked at');
});

test('its rules give faults with an auto fix, with proposals or for a person', async () => {
  const layer = { id: '3f1c', name: 'Pay now', path: 'Payment > Pay now', page: 'App' };
  const faults = [{ layer, problem: 'Empty', autoFix: { label: 'Take it away', ops: [op(null, { id: '3f1c' })] } }, { about: 'Título uno', problem: 'Twice', proposals: [{ label: 'Keep a', ops: [op('a')] }, { label: 'Keep b', ops: [op('b')] }] }, { layer, problem: 'Nobody knows' }];
  const c = { ask: async request => { assert.equal(request.dry, true, 'reading never writes'); return { returned: request.file === 'other' ? null : { faults } }; } };
  const [auto, ask, person, ...rest] = await faultsOf(c, [extension], ['file', 'other']);
  assert.equal(rest.length, 0, 'a file without anything of the plugin is not looked at');
  assert.deepEqual([auto.base, auto.fix, auto['layer-id'], auto.piece.file, auto.piece.ops.length], ['notes-empty-pay-now', 'Take it away', '3f1c', 'file', 2]);
  assert.deepEqual([ask.base, ask.fix, ask.proposals.map(x => x.fix)], ['notes-empty-titulo-uno', undefined, ['Keep a', 'Keep b']]);
  assert.deepEqual(person.kind, { type: 'rule', rule: 'empty' });
  assert.deepEqual([person.fix, person.proposals], [undefined, undefined]);
});
