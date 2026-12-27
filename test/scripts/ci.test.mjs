import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { clean, faults, head, tail } from '../../scripts/ci/log.mjs';
import { markdown, verdict } from '../../scripts/ci/markdown.mjs';

const root = path.join(import.meta.dirname, '..', '..'), step = path.join(root, 'scripts', 'ci', 'step.mjs');
const result = (name, state, log = '') => ({ name, state, seconds: 75, minutes: 5, log });

test('a log has no colours, no keys and no home', () => {
  const said = clean('\x1b[31mred\x1b[0m /home/jane/x\ncookie: auth-token=abcdef\nAuthorization: Bearer abcdefghijklmnop\npassword="hunter2" ok\nhttps://jane:key@example.com/a\nghp_abc123\n', '/home/jane');
  assert.equal(said, 'red ~/x\ncookie: ***\nAuthorization: ***\npassword="***" ok\nhttps://***@example.com/a\n***');
});

test('a long log is cut, and says so', () => {
  const text = Array.from({ length: 50 }, (_, i) => `line ${i}`).join('\n');
  assert.deepEqual(tail(text, 2).split('\n'), ['... 48 lines before', 'line 48', 'line 49']);
  assert.equal(head(text, 14), 'line 0\nline 1\n... the rest is in the log');
});

test('the names of what fails, once each', () => {
  const log = 'ok     one (1.0 s)\nWRONG  two\n✖ three (12.5ms)\n✖ failing tests:\n✖ three (12.5ms)\nFAIL in (four) (x.cljs:1)';
  assert.deepEqual(faults(log), ['WRONG  two', '✖ three', 'FAIL in (four) (x.cljs:1)']);
});

test('the summary says first whether there are failures, and which', () => {
  assert.equal(verdict([result('build', 'right'), result('test', 'right')]), 'No failures');
  assert.equal(verdict([result('build', 'right'), result('changes', 'answer')]), 'No failures; to read before merging: changes');
  const bad = [result('build', 'right'), result('test', 'wrong', 'WRONG  a button\n```\nmore'), result('server', 'late'), result('last', 'missing')], text = markdown('Penpot', bad);
  assert.equal(verdict(bad), 'Failures in 3 of 4: test, server, last');
  for (const part of ['### ❌ Penpot', 'Failures in 3 of 4', '| ✅ | build | right | 1 min 15 s |', '| ⚪ | last | did not run |', 'WRONG  a button', '````text', '`server` was stopped after 5 minutes']) assert.ok(text.includes(part), `${part}\n${text}`);
});

test('the summary fits in a comment, and what fails is always there', () => {
  const log = `WRONG  a button\n${'x\n'.repeat(3000)}`, text = markdown('Penpot', [result('changes', 'answer', log), result('test', 'wrong', log)], 700);
  assert.ok(text.length < 1000, String(text.length));
  assert.match(text, /WRONG {2}a button/);
  assert.match(text, /too long for here/);
});

test('a check ends as its command does, or when its time does', () => {
  const run = (name, minutes, code, ...options) => {
    const { status } = spawnSync(process.execPath, [step, name, minutes, ...options, '--', process.execPath, '-e', code], { encoding: 'utf8', timeout: 60_000 }), file = path.join(root, 'build', 'ci', `${name}.json`);
    const { state, log } = JSON.parse(fs.readFileSync(file, 'utf8')); fs.rmSync(file);
    return [status, state, log.trim()];
  };
  assert.deepEqual(run('a-right-one', '1', 'console.log("done")'), [0, 'right', 'done']);
  assert.deepEqual(run('a-wrong-one', '1', 'process.exit(5)'), [1, 'wrong', '']);
  assert.deepEqual(run('an-answer', '1', 'process.exit(5)', '--answer'), [0, 'answer', '']);
  assert.deepEqual(run('a-late-one', '0.01', 'setInterval(() => {}, 1000)'), [1, 'late', '']);
});
