// The tests that need no server: the command line and the program. `npm run test:server` has the ones that write.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { shadow } from './build.mjs';
import { bring } from './vendor.mjs';

const root = path.join(import.meta.dirname, '..'), history = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-history-'));
const run = (args, env) => spawnSync(process.execPath, args, { cwd: root, stdio: 'inherit', env: { ...process.env, ...env } }).status === 0;
try {
  await bring();
  shadow('release', 'unit');
  const right = [run(['--test', 'test/cli/*.test.mjs']), run(['build/unit/unit.js'], { PENPOT_CLI_HISTORY: history })];
  process.exitCode = right.every(Boolean) ? 0 : 1;
} finally { fs.rmSync(history, { recursive: true, force: true }); }
