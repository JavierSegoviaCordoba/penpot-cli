// A picture is the same bytes whatever was painted before it: in another order, after other pictures, in another process.
// It needs the built program (`npm run build`) and no server: the design is the one of the fixtures, read from a folder, and the boards are invented here.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

const root = path.join(import.meta.dirname, '..', '..');
const main = process.env.PENPOT_CLI_MAIN || path.join(root, 'cli', 'main.mjs');
const home = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-pictures-'));
const folder = path.join(home, 'design').replaceAll('\\', '/');
const env = { ...process.env, PENPOT_CLI_HOME: path.join(home, 'data') };
const run = (...args) => {
  const r = spawnSync(process.execPath, [main, ...args], { encoding: 'utf8', maxBuffer: 1 << 28, env });
  assert.equal(r.status, 0, r.stdout + r.stderr);
  return r.stdout;
};
const stop = () => run('stop', '--design', folder);
test.after(() => { spawnSync(process.execPath, [main, 'stop', '--design', folder], { env }); fs.rmSync(home, { recursive: true, force: true }); });

const base = JSON.parse(fs.readFileSync(path.join(root, 'test', 'fixtures', 'design', 'design.json'), 'utf8'));
fs.mkdirSync(folder, { recursive: true });
fs.writeFileSync(path.join(folder, 'design.json'), JSON.stringify(base));
fs.writeFileSync(path.join(folder, 'files.json'), JSON.stringify([{ id: base.id, name: 'Design', file: 'design.json' }]));

// Boards that are in no file, with the tokens of the design: rectangles and circles that begin and end between two pixels, as the ones of a real design do.
let seed = 7;
const random = () => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return seed / 0x7fffffff; };
const boards = Array.from({ length: 40 }, (_, i) => ({
  name: `board-${i}`, width: 120.5, height: 80.25, back: 'color.brand',
  shapes: [
    { type: 'rect', x: 10.3 + random() * 5, y: 9.7 + random() * 5, width: 60.37 + random(), height: 30.61 + random(), radius: 8, tokens: { fill: 'color.one' } },
    { type: 'rect', x: 70.2, y: 20.4, width: 30.3, height: 30.3, radius: 15.15, tokens: { fill: 'color.two' } },
  ],
}));
const shuffled = list => list.map(x => [random(), x]).sort((a, b) => a[0] - b[0]).map(x => x[1]);

/** The boards in that order, in the program that is running: name -> hash of the bytes of its picture. */
function paint(list, out) {
  fs.writeFileSync(path.join(folder, 'boards.json'), JSON.stringify(list));
  const answer = JSON.parse(run('picture', 'Design', '--boards', path.join(folder, 'boards.json'), '--theme', 'Mode/Day', '--scale', '2', '--design', folder, '--out', path.join(home, out), '--json')).outcome;
  assert.equal(answer.pictures.length, list.length);
  return Object.fromEntries(answer.pictures.map(p => [p.board.name, createHash('sha256').update(fs.readFileSync(p.path)).digest('hex')]));
}

test('a board is the same picture in another place of the list, after other pictures and in another process', () => {
  stop();
  const first = paint(boards, 'first');
  assert.ok(new Set(Object.values(first)).size > 1, 'the boards are not all the same');
  const reversed = paint([...boards].reverse(), 'reversed'); // same process
  stop();
  const other = paint(shuffled(boards), 'other'); // another process
  const differ = pictures => boards.filter(({ name }) => pictures[name] !== first[name]).map(({ name }) => name);
  assert.deepEqual([differ(reversed), differ(other)], [[], []], 'pictures that are not the same as when they were painted first');
});
