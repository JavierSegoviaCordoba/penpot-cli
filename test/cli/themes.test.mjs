// The themes of a picture: one of each group, as many groups as the design has, with the names that it wants.
// It needs the built program (`npm run build`) and no server.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

const root = path.join(import.meta.dirname, '..', '..'), home = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-themes-'));
const design = path.join(home, 'design'), env = { ...process.env, PENPOT_CLI_HOME: path.join(home, 'data') };
const run = (...args) => spawnSync(process.execPath, [path.join(root, 'cli', 'main.mjs'), ...args, '--design', design], { encoding: 'utf8', env });
test.after(() => { run('stop'); fs.rmSync(home, { recursive: true, force: true }); });

const color = value => ({ $value: value, $type: 'color', $description: '' }), idOf = n => `00000000-0000-8000-8000-0000000001${n}`;
const theme = (n, group, name, set) => ({ id: idOf(n), name, group, description: '', isSource: false, selectedTokenSets: { [set]: 'enabled' } });
const base = JSON.parse(fs.readFileSync(path.join(root, 'test', 'fixtures', 'design', 'design.json'), 'utf8'));
base.data.tokensLib = {
  red: { paper: color('#ff0000') }, blue: { paper: color('#0000ff') }, thin: { ink: color('#00ff00') }, thick: { ink: color('#ffff00') }, snow: { frost: color('#ffffff') },
  $themes: [theme(10, 'Brand', 'Red', 'red'), theme(11, 'Brand', 'Blue + White, new', 'blue'), theme(12, 'Line', 'Thin', 'thin'), theme(13, 'Line', 'Thick', 'thick'), theme(14, '', 'Winter', 'snow'), theme(15, 'Line', 'Red', 'thin')],
  $metadata: { tokenSetOrder: ['red', 'blue', 'thin', 'thick', 'snow'], activeThemes: [], activeSets: [] },
};
base.data.tokensStatus = { activeThemeIds: [idOf(10), idOf(12), idOf(14)], activeSetIds: [20, 21, 22].map(idOf) };
fs.mkdirSync(design);
fs.writeFileSync(path.join(design, 'design.json'), JSON.stringify(base));
fs.writeFileSync(path.join(design, 'files.json'), JSON.stringify([{ id: base.id, name: 'Design', file: 'design.json' }]));
const boards = path.join(home, 'boards.json');
fs.writeFileSync(boards, JSON.stringify([{ name: 'board', width: 20, height: 20, back: 'paper', shapes: [{ type: 'rect', x: 5, y: 5, width: 10, height: 10, tokens: { fill: 'ink' } }] }]));
const paint = (...args) => { const r = run('picture', 'Design', '--boards', boards, '--out', path.join(home, 'out'), '--json', ...args); return { code: r.status, ...JSON.parse(r.stdout).outcome }; };
const names = picture => picture.combination.themes.map(x => `${x.group}/${x.name}`);

test('several themes are one picture, and it says all the ones that were on', () => {
  const { code, type, pictures } = paint('--theme', 'Brand/Blue + White, new', '--theme', 'Line/Thick');
  assert.deepEqual([code, type, pictures.length], [0, 'complete', 1]);
  assert.deepEqual(names(pictures[0]), ['/Winter', 'Brand/Blue + White, new', 'Line/Thick']);
  assert.deepEqual(names(paint('--theme', 'Line/Thick').pictures[0]), ['/Winter', 'Brand/Red', 'Line/Thick'], 'a group that is not said stays as the file has it');
});

test('a list of combinations is a picture for each one', () => {
  const from = path.join(home, 'themes.json'), blue = { group: 'Brand', name: 'Blue + White, new' }, red = { group: 'Brand', name: 'Red' }, thin = { group: 'Line', name: 'Thin' }, thick = { group: 'Line', name: 'Thick' };
  fs.writeFileSync(from, JSON.stringify([[red, thin], [blue, thin], [thick, blue, { group: '', name: 'Winter' }]]));
  const { pictures } = paint('--themes', from), bytes = pictures.map(x => fs.readFileSync(x.path).toString('base64'));
  assert.deepEqual(pictures.map(x => names(x).slice(1)), [['Brand/Red', 'Line/Thin'], ['Brand/Blue + White, new', 'Line/Thin'], ['Brand/Blue + White, new', 'Line/Thick']]);
  assert.equal(new Set(pictures.map(x => x.path)).size, 3, 'each one has its file');
  assert.equal(new Set(bytes).size, 3, 'both groups are seen');
  fs.writeFileSync(from, JSON.stringify([[red], [{ group: 'Line', name: 'Red' }]]));
  assert.equal(new Set(paint('--themes', from).pictures.map(x => x.path)).size, 2, 'two themes with the same name');
});

test('a theme that is not there, two of a group and a list that is not clear are refused', () => {
  const said = (...args) => { const { code, type, error } = paint(...args); assert.deepEqual([code, type], [1, 'failed']); return error.message; };
  assert.match(said('--theme', 'Brand/Green'), /no theme "Brand\/Green"; there are: "Winter", "Brand\/Red", "Brand\/Blue \+ White, new"/);
  assert.match(said('--theme', 'Brand/Red', '--theme', 'Brand/Blue + White, new'), /one theme of each group/);
  const from = path.join(home, 'wrong.json');
  fs.writeFileSync(from, JSON.stringify(['Brand/Red']));
  assert.match(said('--themes', from), /list of combinations/);
  assert.match(said('--themes', from, '--theme', 'Brand/Red'), /not both/);
});
