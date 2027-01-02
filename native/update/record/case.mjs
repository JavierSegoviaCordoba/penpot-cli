// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Writes what Penpot does to an invented file when it takes the update of an invented library.
//   node record/case.mjs <case.json> <folder> [<folder with `assets`>]
// In the case, `library` is what draws the library, `file` what draws the file that uses it, and `changed` what then changes in the library.
// `$library` is its id, and `$first` the first page of each file.
// It leaves file.transit and library.transit, before the update, and run, which `examples/against` reads.
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const [source, folder, answers] = process.argv.slice(2).map((given) => path.resolve(given));
const here = import.meta.dirname, oracle = path.join(here, '..', '..', 'oracle', 'build', 'program', 'oracle.js');
const listener = path.join(here, '..', '..', 'edits', 'record', 'page.mjs');
const run = (...given) => execFileSync(process.execPath, given, { stdio: 'inherit' });
const at = (...names) => path.join(folder, ...names);
const LIBRARY = '00000000-0000-8000-8000-', FILE = '00000000-0000-8000-9000-', FIRST = '000000000001';
const library = LIBRARY + FIRST, file = FILE + FIRST;
// What a step does is what is looked at here, so nothing of it is a fault.
const allow = ['content', 'layers', 'links', 'order', 'texts', 'names', 'hidden', 'components', 'tokens', 'sizes', 'outside'];

/** What the server would say: the libraries of the file, and the letters of another record. */
const said = at('said');
/** The page process does a step in a file, and its record is in `name`.runs. It gives the names of the layers that it made. */
const page = (name, id, given, names, step) => {
  const task = at(`${name}.json`), answer = at(`${name}.transit`);
  fs.writeFileSync(task, JSON.stringify({ file: id, given, names, steps: [{ allow, ...step }], answer, dry: true }));
  const { stdout } = spawnSync(process.execPath, [listener, task, at(`${name}.runs`), said], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 1 << 28 });
  if (!fs.existsSync(answer)) {
    // The renderer leaves anything in the bytes of a boolean that say nothing, so the page does not find its lines equal to the ones of its changes.
    // That is looked at last, when the record is whole.
    const [, odd] = stdout.match(/the page has something that its changes do not give: (.*?)", :stack/) ?? [];
    if (odd && [...odd.matchAll(/\[(:[^\]]*)\]/g)].every(([, attributes]) => attributes === ':content')) return {};
    throw new Error(`The page failed in ${name}: ${stdout.slice(-2000)}`);
  }
  const text = fs.readFileSync(answer, 'utf8'), failed = text.match(/~:failed","(.*?)","/);
  if (failed) throw new Error(`Penpot did not do the step ${name}: ${failed[1]}`);
  return Object.fromEntries([...text.matchAll(/"(\$[\w.]+)","([0-9a-f-]{36})"/g)].map(([, layer, made]) => [layer, made]));
};
/** The same with some operations. The file is left in the folder `to`. */
const draw = (name, id, given, names, ops, to) => {
  const made = page(name, id, given, names, { do: 'ops', ops });
  fs.mkdirSync(at(`${name}.before`));
  fs.copyFileSync(given[id], at(`${name}.before`, 'file.transit'));
  run(oracle, 'replay', at(`${name}.runs`), at(`${name}.before`), at(to));
  return { ...names, ...made };
};

fs.rmSync(folder, { recursive: true, force: true });
run(oracle, 'tokens-file', at('empty'));
fs.mkdirSync(at('said', 'server'), { recursive: true });
if (answers) fs.cpSync(path.join(answers, 'assets'), at('said', 'assets'), { recursive: true });
fs.writeFileSync(at('said', 'server', `get-file-libraries-${file}.transit`), `[["^ ","~:id","~u${library}","~:name","Library","~:is-indirect",false]]`);
const empty = fs.readFileSync(at('empty', 'file.transit'), 'utf8');
fs.writeFileSync(at('empty', 'other.transit'), empty.replaceAll(LIBRARY, FILE));

const steps = JSON.parse(fs.readFileSync(source, 'utf8').replaceAll('$library', library));
const drawn = draw('draw-library', library, { [library]: at('empty', 'file.transit') }, { $first: `${LIBRARY}000000000002` }, steps.library, 'library');
const before = at('library', 'file.transit');
draw('draw-file', file, { [file]: at('empty', 'other.transit'), [library]: before }, { ...drawn, $first: `${FILE}000000000002` }, steps.file, 'file');
draw('change-library', library, { [library]: before }, drawn, steps.changed, 'changed');
fs.copyFileSync(at('file', 'file.transit'), at('file.transit'));
fs.copyFileSync(at('changed', 'file.transit'), at('library.transit'));
page('task', file, { [file]: at('file.transit'), [library]: at('library.transit') }, {}, { do: 'update', libraries: [library] });
fs.renameSync(at('task.runs', fs.readdirSync(at('task.runs'))[0]), at('run'));
