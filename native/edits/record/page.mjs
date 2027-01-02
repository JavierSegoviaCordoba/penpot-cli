// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// What Penpot answers to a task, heard (native/oracle/page), from files on disk and without a server of Penpot: nothing is read from one or written in one.
//   node record/page.mjs <task.json> <folder for the record> [<answers>]
// `answers`: a folder with `server` and `assets`, as another record leaves them. Without it the file has no libraries and no fonts of its own.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';

const [task, record, answers] = process.argv.slice(2).map((given) => path.resolve(given));
const root = path.join(import.meta.dirname, '..', '..', '..');
const { file } = JSON.parse(fs.readFileSync(task, 'utf8'));

/** The bytes of an answer that was kept, or nothing. */
const kept = (kind, name) => {
  const at = answers && path.join(answers, kind, name);
  return at && fs.existsSync(at) ? fs.readFileSync(at) : undefined;
};
const server = http.createServer((request, response) => {
  const [, command] = request.url.match(/^\/api\/rpc\/command\/([a-z-]+)/) ?? [];
  if (request.url === '/readyz') return response.end('ok');
  if (command && !command.startsWith('get-')) return response.writeHead(400).end('only read');
  const found = command ? (kept('server', `${command}-${file}.transit`) ?? '[]') : kept('assets', request.url.replace(/[^A-Za-z0-9._-]+/g, '_'));
  return found ? response.end(found) : response.writeHead(404).end();
});

server.listen(0, '127.0.0.1', () => {
  const env = {
    ...process.env,
    PENPOT_CLI_SERVER: `http://127.0.0.1:${server.address().port}`, PENPOT_CLI_SESSION: 'auth-token=none',
    PENPOT_CLI_RENDERER: path.join(root, 'build', 'penpot', 'renderer'), PENPOT_ORACLE_RECORD: record,
  };
  // An account or a folder of this shell would be asked instead of the files.
  delete env.PENPOT_CLI_ACCOUNT;
  delete env.PENPOT_CLI_DESIGN;
  const page = spawn(process.execPath, ['--max-old-space-size=12288', path.join(root, 'native', 'oracle', 'build', 'page', 'heard.js'), task], { env, stdio: 'inherit' });
  page.on('exit', (code) => { server.close(); process.exitCode = code ?? 1; });
});
