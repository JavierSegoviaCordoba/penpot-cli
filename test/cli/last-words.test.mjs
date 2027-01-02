// A program that dies in the middle of a command says why.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { limits, program } from '../../cli/program.mjs';
import { reasonIn } from '../../src/penpot_cli/reason.js';

/** A program that answers `after-crash` as the real one, and with any other command does what `dies` says. */
function deadly(t, dies) {
  const built = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-deadly-'));
  t.after(() => fs.rmSync(built, { recursive: true, force: true }));
  fs.writeFileSync(path.join(built, 'package.json'), '{ "type": "module" }');
  fs.writeFileSync(path.join(built, 'program.js'), `
    import net from 'node:net';
    import readline from 'node:readline';
    setTimeout(() => process.exit(0), 20000);
    net.createServer(socket => { socket.on('error', () => {}); readline.createInterface({ input: socket }).on('line', line => {
      if (line === 'stop') process.exit(0);
      if (JSON.parse(line).cmd === 'after-crash') socket.write(JSON.stringify({ error: 'the program ended before it wrote anything', state: 'NOTHING WRITTEN' }) + '\\n');
      else { ${dies} }
    }); }).on('error', () => process.exit(0)).listen(process.env.PENPOT_CLI_PIPE);`);
  return program({ design: built, built });
}

test('without memory it says so, and what can be done', async t => {
  const dead = deadly(t, `process.stderr.write('[1:0]  900 ms: Mark-Compact (reduce) 8192.0 (8200.1) -> 8191.9 (8200.1) MB\\nFATAL ERROR: Reached heap limit Allocation failed - JavaScript heap out of memory\\n', () => process.abort());`);
  const { state, error } = await dead.ask({ cmd: 'fixes' });
  await dead.stop();
  assert.equal(state, 'NOTHING WRITTEN');
  assert.match(error, /^the program ended before it wrote anything: there was no memory left for it, it was using 8\.0 GB\. .*close other programs/);
});

test('an error that nobody took is said', async t => {
  const dead = deadly(t, `setTimeout(() => { throw new TypeError('the board has no size'); });`);
  const { error } = await dead.ask({ cmd: 'fixes' });
  await dead.stop();
  assert.match(error, /: TypeError: the board has no size$/);
});

test('without last words it says that too', async t => {
  const dead = deadly(t, 'process.exit(1);');
  const { error } = await dead.ask({ cmd: 'fixes' });
  await dead.stop();
  assert.match(error, /it did not say why/);
});

test('several commands at the same time can start it', async t => {
  const alive = deadly(t, `socket.write(JSON.stringify({ right: true }) + '\\n');`);
  const answers = await Promise.all(Array.from({ length: 5 }, () => alive.ask({ cmd: 'fixes' })));
  await alive.stop();
  assert.deepEqual(answers, Array(5).fill({ right: true }));
});

test('a program that does not start says why', async t => {
  const built = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-deadly-'));
  t.after(() => fs.rmSync(built, { recursive: true, force: true }));
  fs.writeFileSync(path.join(built, 'program.js'), 'throw new Error("no renderer here")');
  await assert.rejects(program({ design: built, built }).ask({ cmd: 'fixes' }), /did not start: Error: no renderer here/);
});

test('a slow program is waited for, and one that never listens is stopped and said', async t => {
  const built = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-deadly-')), start = limits.start;
  t.after(() => { limits.start = start; fs.rmSync(built, { recursive: true, force: true }); });
  assert.ok(start >= 60_000);
  limits.start = 500;
  fs.writeFileSync(path.join(built, 'program.js'), 'setTimeout(() => {}, 20000)');
  await assert.rejects(program({ design: built, built }).ask({ cmd: 'fixes' }), /did not start in 0\.5 s and was stopped/);
});

test('the reason is found among the rest of what it wrote', () => {
  const memory = { total: 32 * 2 ** 30, free: 2 ** 30 };
  assert.equal(reasonIn('warn: a font was not there\n', memory), undefined);
  assert.match(reasonIn('# Fatal process out of memory: Zone\n', memory), /no memory left for it\. This computer has 32\.0 GB, and 1\.0 GB are free/);
  assert.equal(reasonIn('a.js:1\nthrow x;\n\nRangeError: Invalid array length\n    at go (a.js:1:2)\n', memory), 'RangeError: Invalid array length');
});
