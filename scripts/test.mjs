// The tests that need no server: the command line, the program and the scripts. `npm run test:server` has the ones that write.
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { shadow } from './build.mjs';
import { bring } from './vendor.mjs';

const root = path.join(import.meta.dirname, '..'), history = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-history-'));
const run = (args, env) => spawnSync(process.execPath, args, { cwd: root, stdio: 'inherit', env: { ...process.env, ...env } }).status === 0;
/** The tests of the pictures run the program: it is built again when its source is newer. */
const built = path.join(root, 'build', 'program', 'program.js');
const newest = dir => Math.max(0, ...fs.readdirSync(dir, { withFileTypes: true }).map(e => (e.isDirectory() ? newest(path.join(dir, e.name)) : fs.statSync(path.join(dir, e.name)).mtimeMs)));

try {
  // The pages of the unit tests are not real, and the program in Rust would be: only its own tests ask for it.
  await bring();
  if (!fs.existsSync(built) || fs.statSync(built).mtimeMs < newest(path.join(root, 'src'))) execFileSync(process.execPath, [path.join(import.meta.dirname, 'build.mjs')], { stdio: 'inherit' });
  shadow('release', 'unit');
  const right = [run(['--test', 'test/scripts/*.test.mjs', 'test/cli/*.test.mjs']), run(['build/unit/unit.js'], { PENPOT_CLI_HISTORY: history, PENPOT_CLI_ENGINE: 'page' })];
  process.exitCode = right.every(Boolean) ? 0 : 1;
} finally { fs.rmSync(history, { recursive: true, force: true }); }
