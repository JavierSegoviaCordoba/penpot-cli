// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Writes what Penpot does to an invented file with the operations of a case. The first step of a case only draws, and nobody compares it.
//   node record/case.mjs <case.json> <folder> [<folder with `assets`>]
// It leaves file.transit, before the steps that count, and run, which `examples/against` reads.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const [source, folder, answers] = process.argv.slice(2).map((given) => path.resolve(given));
const here = import.meta.dirname, oracle = path.join(here, '..', '..', 'oracle', 'build', 'program', 'oracle.js');
const run = (...given) => execFileSync(process.execPath, given, { stdio: 'inherit' });
const at = (name) => path.join(folder, name);

/** The page process does some steps, and its folder is `name`. */
const page = (name, given, names, steps) => {
  const task = at(`${name}.json`), runs = at(`${name}.runs`);
  fs.writeFileSync(task, JSON.stringify({ file, given: { [file]: given }, names, steps, answer: at(`${name}.transit`), dry: true }));
  run(path.join(here, 'page.mjs'), task, runs, ...(answers ? [answers] : []));
  const failed = [...fs.readFileSync(at(`${name}.transit`), 'utf8').matchAll(/~:failed","(.*?)","/g)].map(([, why]) => why);
  if (failed.length) throw new Error(`Penpot did not do all of it: ${failed.join('; ')}`);
  return runs;
};

fs.rmSync(folder, { recursive: true, force: true });
run(oracle, 'tokens-file', folder);
const { file } = JSON.parse(fs.readFileSync(at('task.json'), 'utf8'));
const pages = { $first: '00000000-0000-8000-8000-000000000002', $second: '00000000-0000-8000-8000-00000000001b' };
// What a step does is what is looked at here, so nothing of it is a fault.
const allow = ['content', 'layers', 'links', 'order', 'texts', 'names', 'hidden', 'components', 'tokens', 'sizes', 'outside'];
const [drawn, ...steps] = JSON.parse(fs.readFileSync(source, 'utf8')).steps;
const ops = (ops) => ({ do: 'ops', ops, allow });

// `@copy/board/layer`: the first layer with that name inside of the one before it. A copy makes its own ids, so only the page knows them.
const said = [...new Set(JSON.stringify([drawn, steps]).match(/[$@][\w./ -]+/g))].filter((name) => !(name in pages));
const look = `const ids = {}; for (const said of ${JSON.stringify(said)}) {
  const [first, ...rest] = said.slice(1).split('/'); let found; try { found = await layer('$' + first) } catch { continue }
  const inside = (up, name) => { for (const one of up.children ?? []) { const layer = one.name === name ? one : inside(one, name); if (layer) return layer } };
  for (const name of rest) found = found && inside(found, name); if (found) ids[said] = found.id }
return 'ids:' + Object.entries(ids).map(([name, id]) => name + '=' + id).join(';')`;
fs.mkdirSync(at('drawn'));
fs.renameSync(at('file.transit'), at('drawn/file.transit'));
const before = page('draw', at('drawn/file.transit'), pages, [ops(drawn), { do: 'script', code: look, allow }]);
run(oracle, 'replay', before, at('drawn'), folder);
const names = { ...pages };
const answer = fs.readFileSync(at('draw.transit'), 'utf8');
for (const [, name, id] of answer.matchAll(/"(\$[\w.]+)","([0-9a-f-]{36})"/g)) names[name] = id;
for (const one of answer.match(/"ids:(.*?)"/)[1].split(';')) names[one.split('=')[0]] = one.split('=')[1];
const resolved = JSON.parse(JSON.stringify(steps).replace(/"(@[^"]+)"/g, (_, name) => `"${names[name] ?? (() => { throw new Error(`no layer ${name}`); })()}"`));

const runs = page('task', at('file.transit'), Object.fromEntries(Object.entries(names).filter(([name]) => name.startsWith('$'))), resolved.map(ops));
fs.renameSync(path.join(runs, fs.readdirSync(runs)[0]), at('run'));
fs.rmdirSync(runs);
