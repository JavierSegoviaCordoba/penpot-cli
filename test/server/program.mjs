// The program, as the proofs run it: in a folder of their own, with the account of this computer or with none.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const cli = path.join(import.meta.dirname, '..', '..', 'cli', 'main.mjs');
/** Where the program is run and the files of the proofs are. */
export const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-'));

/** `breaks` spoils a write on purpose (see write.cljs) and `mb` is the size of the parts of a save; both are taken when the program starts. */
export function run(args, { code = 0, breaks, mb } = {}) {
  if (breaks !== undefined || mb) spawnSync(process.execPath, [cli, 'stop']);
  const r = spawnSync(process.execPath, [cli, ...args], { encoding: 'utf8', cwd: folder, env: { ...process.env, PENPOT_CLI_TEST: breaks || '', PENPOT_CLI_MB: mb || '' } });
  assert.ok([code].flat().includes(r.status), `penpot-cli ${args.join(' ')} ended with ${r.status}, not ${code}\n${(r.stdout + r.stderr).slice(0, 1500)}`);
  return r.stdout + r.stderr.replace(/^\.\.\. .*\n/gm, '');
}
/** The same, without stopping this process: a socket of this test must go on answering while the program works. */
export const runAsync = args => new Promise(resolve => { const child = spawn(process.execPath, [cli, ...args], { cwd: folder, env: process.env }); let out = ''; child.stdout.on('data', d => { out += d; }); child.stderr.on('data', d => { out += d; }); child.on('close', code => resolve({ code, out })); });
/** How a command ended, as a program reads it: docs/json.md. */
export const outcomeOf = text => { const { format, command, outcome } = JSON.parse(text); assert.equal(format, 1); assert.ok(command.type); return outcome; };
export const json = (args, options) => outcomeOf(run([...args, '--json'], options));
export const list = (name, value) => { fs.writeFileSync(path.join(folder, name), JSON.stringify(value)); return name; };
export const does = (file, operations, options, ...rest) => json(['do', file, list('operations.json', operations), ...rest], options);

/** An empty home and no address: the program as somebody with no account has it. */
const home = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-home-')), alone = { ...process.env, PENPOT_CLI_HOME: home, PENPOT_CLI_SERVER: '', PENPOT_CLI_TOKEN: '', PENPOT_CLI_SESSION: '' };
/** The program with no account. */
export const offline = (args, code = 0) => {
  const r = spawnSync(process.execPath, [cli, ...args], { encoding: 'utf8', cwd: folder, env: alone });
  assert.equal(r.status, code, `penpot-cli ${args.join(' ')}\n${(r.stdout + r.stderr).slice(0, 1500)}`);
  return r.stdout + r.stderr;
};
/** Lets go of a design in a folder, and deletes it. */
export const leave = dir => { spawnSync(process.execPath, [cli, 'stop', '--design', dir], { env: alone }); fs.rmSync(dir, { recursive: true, force: true }); };
/** An answer without its times. */
export const plain = text => text.replace(/\d+(\.\d+)? s\b/g, 'N s');

/** Stops what the proofs started and deletes their folders. */
export function clean() {
  spawnSync(process.execPath, [cli, 'stop']);
  spawnSync(process.execPath, [cli, 'stop'], { env: alone });
  for (const dir of [home, folder]) fs.rmSync(dir, { recursive: true, force: true });
}
