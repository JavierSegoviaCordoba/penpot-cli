// Brings what this program takes from Penpot, always from the same version (penpot/pins.mjs): the shared code, the page, that works here without a
// screen (page.cljs), and the renderer. Nothing of it is kept in this repository; it all goes to build/penpot, unchanged.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { checkout } from './penpot/checkout.mjs';
import { forms } from './penpot/forms.mjs';
import { pieces } from './penpot/pieces.mjs';
import { image, libraries, penpot, source } from './penpot/pins.mjs';
import { filesOf } from './penpot/registry.mjs';

const root = path.join(import.meta.dirname, '..');
export const vendor = path.join(root, 'build', 'penpot');
const at = (...parts) => path.join(vendor, ...parts);

async function renderer() {
  const dir = image.folder, found = await filesOf(image, [`${dir}/version.txt`, `${dir}/app.js.map`, `${dir}/resources/wasm/render-wasm.js`, `${dir}/resources/wasm/render-wasm.wasm`].map(name => name.slice(1)));
  const file = name => found[`${dir}/${name}`.slice(1)];
  const version = file('version.txt').toString().trim();
  if (version !== penpot.version) throw new Error(`the renderer is of Penpot ${version}, not ${penpot.version}`);
  fs.mkdirSync(at('renderer'), { recursive: true });
  for (const name of ['render-wasm.js', 'render-wasm.wasm']) fs.writeFileSync(at('renderer', name), file(`resources/wasm/${name}`));
  // The numbers of its enumerations are written by the build of the renderer; the exporter carries that file in its source map.
  const whole = JSON.parse(file('app.js.map')), maps = whole.sections?.map(section => section.map) ?? [whole];
  const shared = maps.flatMap(map => map.sources.map((name, i) => [name, map.sourcesContent?.[i]])).find(([name, text]) => text && name.endsWith('app/wasm/shared.js'));
  if (!shared) throw new Error('the source map of the exporter does not have the enumerations of the renderer');
  for (const place of [['exporter', 'src', 'app', 'wasm'], ['frontend', 'src', 'app', 'render_wasm', 'api']]) fs.writeFileSync(at('source', ...place, 'shared.js'), shared[1]);
}

function copyPieces() {
  const read = file => fs.readFileSync(at('source', file), 'utf8'), write = (to, text) => { fs.mkdirSync(path.dirname(at('page', to)), { recursive: true }); fs.writeFileSync(at('page', to), text); };
  const license = read(pieces[0].from[0][0]).split('\n').filter((line, i, all) => line.startsWith(';;') && all.slice(0, i).every(l => l.startsWith(';;'))).join('\n');
  for (const { to, requires, from } of pieces) {
    const parts = from.flatMap(([file, names]) => {
      const all = forms(read(file));
      return [`;; ${file}`, ...names.map(name => {
        const form = all.find(f => f.name === name)?.form;
        if (!form) throw new Error(`Penpot ${penpot.version} has no "${name}" in ${file}: the program has to be adapted`);
        return form.replace(/^\(defn-/, '(defn').replace(/\^:private /, '');
      })];
    });
    write(to, `${license}\n\n(ns ${to.replace('.cljs', '').replaceAll('/', '.').replaceAll('_', '-')}\n  "Functions of the page of Penpot ${penpot.version}, as they are. Written by scripts/vendor.mjs."\n  (:require${requires}))\n\n${parts.join('\n\n')}\n`);
  }
}

function classes() {
  const from = at('source', 'common', 'src');
  const java = fs.readdirSync(from, { recursive: true }).filter(file => file.endsWith('.java')).map(file => path.join(from, file));
  // They use Clojure: the one that shadow-cljs downloads.
  const found = execFileSync(process.execPath, [path.join(root, 'node_modules', 'shadow-cljs', 'cli', 'runner.js'), 'classpath'], { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] });
  const clojure = found.split(/[\r\n]/).flatMap(line => line.split(path.delimiter)).find(entry => /[\\/]clojure-[\d.]+\.jar$/.test(entry));
  if (!clojure) throw new Error('shadow-cljs did not say where Clojure is');
  fs.mkdirSync(at('classes'), { recursive: true });
  execFileSync('javac', ['--release', '17', '-nowarn', '-cp', clojure, '-d', at('classes'), ...java], { stdio: ['ignore', 'inherit', 'inherit'] });
}

/** What says what is brought and how: when one of these files changes, it is brought again. */
const recipe = ['vendor.mjs', ...['pins', 'pieces', 'forms', 'checkout', 'registry'].map(name => `penpot/${name}.mjs`)];

/** Does nothing when build/penpot is already the one of this recipe. */
export async function bring() {
  const mark = at('.done'), id = createHash('sha256').update(recipe.map(file => fs.readFileSync(path.join(import.meta.dirname, file))).join('\n')).digest('hex');
  if (fs.existsSync(mark) && fs.readFileSync(mark, 'utf8') === id) return;
  fs.rmSync(vendor, { recursive: true, force: true });
  console.log(`Penpot ${penpot.version}: source`);
  for (const one of [source, ...libraries]) checkout(at(one.to), one);
  console.log(`Penpot ${penpot.version}: renderer`);
  await renderer();
  copyPieces();
  classes();
  fs.writeFileSync(mark, id);
}

if (process.argv[1] && path.resolve(process.argv[1]) === import.meta.filename) await bring();
