// The commands as a person or a script writes them, without a server.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { commands } from '../../cli/commands.mjs';
import { names } from '../../cli/names.mjs';
import { state } from '../../cli/print.mjs';

const home = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-test-'));
test.after(() => fs.rmSync(home, { recursive: true, force: true }));
const run = (...args) => spawnSync(process.execPath, [path.join(import.meta.dirname, '..', '..', 'cli', 'main.mjs'), ...args], { encoding: 'utf8', env: { ...process.env, PENPOT_CLI_HOME: home, PENPOT_CLI_SERVER: '', PENPOT_CLI_TOKEN: '', PENPOT_CLI_SESSION: '' } });
const said = t => { const lines = []; t.mock.method(console, 'log', text => lines.push(text)); return lines; };

test('every command has its help', () => {
  const all = run('--help');
  assert.equal(all.status, 0);
  for (const name of Object.keys(commands)) assert.match(all.stdout, new RegExp(`^  ${name}\\b`, 'm'));
  assert.match(run('reset', '--help').stdout, /--keep-nothing/);
});

test('what is not clear is refused with exit code 1', () => {
  for (const [args, why] of [[['paint'], /there is no command "paint"/], [['text', 'File'], /it is `penpot-cli text <file> <layer> <words>`/], [['files', '--loud'], /--help/], [['files'], /penpot-cli login/]]) {
    const { status, stderr } = run(...args);
    assert.equal(status, 1);
    assert.match(stderr, why);
  }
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
  for (const [answer, code] of [[{ state: 'SAVED', written: [] }, 0], [{ state: 'NOTHING WRITTEN', error: 'no' }, 2], [{ state: 'ROLLED BACK', error: 'no' }, 3], [{ state: 'ROLLBACK FAILED', error: 'no' }, 4], [{ state: 'DRY RUN' }, 0], [{ state: 'DRY RUN', problems: [{ kind: 'texts', name: 'Label', id: 'x', what: 'a -> b' }] }, 2]]) assert.equal(state(answer), code);
});

test('a save in parts is told part by part', t => {
  const lines = said(t);
  state({ state: 'SAVED', job: 'j', written: [{ name: 'Screens', mb: 12.04, version: 'v', parts: [{ mb: 8, seconds: 2, hears: 0.1 }, { mb: 4.04, seconds: 1, hears: 0.1 }] }] });
  assert.match(lines[0], /12\.0 MB sent in 2 parts/);
  assert.match(lines[2], /part 2: 4\.0 MB, saved in 1\.0 s/);
});
