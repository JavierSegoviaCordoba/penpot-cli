// Brings what this program takes from Penpot, always from the same version: the shared code, the parts of the page that are
// used without the page, and the renderer. Nothing of it is kept in this repository; it all goes to build/penpot.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { gunzipSync } from 'node:zlib';

export const penpot = { version: '2.20.0', commit: '4651a5962ffe83925d775d1b80af4e702e9fab81' };

const root = path.join(import.meta.dirname, '..');
export const vendor = path.join(root, 'build', 'penpot');
const at = (...parts) => path.join(vendor, ...parts);

// The renderer is Rust. Building it needs Emscripten and Skia, so it is taken as Penpot publishes it: the layer with the
// exporter of its official image. A layer has the hash of its content as its name, so it cannot change.
const image = { repository: 'penpotapp/exporter', layer: 'sha256:b39169bbaf889cb4f3f4ae1c252f3d4f4df16a41e0715f0a05e1532302caf16a' };

const repositories = [
  {
    to: 'source',
    url: 'https://github.com/penpot/penpot',
    commit: penpot.commit,
    paths: [
      '/LICENSE',
      '/common/src/',
      '/common/resources/',
      '/exporter/src/app/wasm.cljs',
      '/exporter/src/app/wasm/',
      '/exporter/vendor/',
      '/frontend/src/app/main/data/',
      '/frontend/src/app/render_wasm/',
    ],
  },
  { to: 'datoteka', url: 'https://github.com/funcool/datoteka', commit: '3372f3ab33034030a6118de74592b9fb22d8c7d0', paths: ['/src/', '/LICENSE'] },
  { to: 'tubax', url: 'https://github.com/funcool/tubax', commit: '2d9a986b7f3df27882e2306851df7cd2932ac310', paths: ['/src/', '/LICENSE'] },
];

// The page of Penpot cannot be loaded without a browser, but some of its functions do not need one. They are copied as they
// are, by name, into namespaces of their own. If a new version of Penpot renames one, this stops and says which.
const page = 'frontend/src/app/main/data/workspace';
const pieces = [
  {
    to: 'penpot_page/modifiers.cljs',
    requires: `
   [app.common.data :as d]
   [app.common.data.macros :as dm]
   [app.common.files.helpers :as cfh]
   [app.common.geom.matrix :as gmt]
   [app.common.geom.point :as gpt]
   [app.common.geom.rect :as grc]
   [app.common.geom.shapes :as gsh]
   [app.common.math :as mth]
   [app.common.types.component :as ctk]
   [app.common.types.container :as ctn]
   [app.common.types.modifiers :as ctm]
   [app.common.types.text :as txt]
   [app.common.uuid :as uuid]`,
    from: [
      [`${page}/modifiers.cljs`, ['transform-attrs', 'check-delta', 'calculate-ignore-tree', 'cached-transform', 'calculate-ignore-tree-wasm', 'parse-structure-modifiers', 'propagate-structure-modifiers', 'xf:parse-geometry-modifier', 'parse-geometry-modifiers']],
      [`${page}/libraries.cljs`, ['text-size-attrs', 'without-fills', 'text-size-change?', 'grow-type-after', 'sync-auto-grow-text-ids-on-page']],
    ],
  },
  {
    to: 'penpot_page/grid.cljs',
    requires: `
   [app.common.data :as d]
   [app.common.render-wasm.helpers :as h]
   [app.common.render-wasm.mem :as mem]
   [app.common.render-wasm.serializers :as sr]
   [app.common.render-wasm.wasm :as wasm]
   [app.common.uuid :as uuid]`,
    from: [['frontend/src/app/render_wasm/api.cljs', ['GRID-LAYOUT-ROW-U8-SIZE', 'GRID-LAYOUT-COLUMN-U8-SIZE', 'GRID-LAYOUT-CELL-U8-SIZE', 'set-grid-layout-data', 'set-grid-layout-rows', 'set-grid-layout-columns', 'set-grid-layout-cells', 'set-grid-layout']]],
  },
  {
    to: 'penpot_page/attributes.cljs',
    requires: `
   [app.common.data :as d]
   [app.common.types.fills :as types.fills]
   [app.common.types.stroke :as stroke]
   [app.common.types.shape.layout :as ctl]
   [app.main.data.tinycolor :as tinycolor]
   [clojure.set :as set]
   [cuerdas.core :as str]`,
    from: [
      [`${page}/shape_layout.cljs`, ['fix-parent-sizing', 'update-shape-layout']],
      [`${page}/colors.cljs`, ['stroke-style-attrs', 'build-stroke-style-attrs', 'update-shape-stroke-color']],
      [`${page}/tokens/application.cljs`, ['value->color', 'value->shadow']],
    ],
  },
  {
    to: 'penpot_page/groups.cljs',
    requires: `
   [app.common.data :as d]
   [app.common.files.helpers :as cfh]`,
    from: [[`${page}/groups.cljs`, ['get-empty-groups-after-group-creation']]],
  },
];

// Whole files of the page that need nothing of it, or only after leaving out what draws the interface.
const files = [
  { file: 'app/main/data/tinycolor.cljs' },
  { file: 'app/main/data/workspace/tokens/errors.cljs' },
  { file: 'app/main/data/workspace/tokens/warnings.cljs' },
  {
    file: 'app/main/data/style_dictionary.cljs',
    without: ['resolve-tokens-interactive', 'resolve-tokens-with-verbose-errors', 'use-resolved-tokens', 'use-resolved-tokens*'],
    requires: ['app.config', 'app.main.data.tokenscript', 'rumext.v2'],
  },
];

/** The forms of the first level of a Clojure file: [{ name, start, end }]. */
export function forms(text) {
  const found = [];
  const comment = i => { while (i < text.length && text[i] !== '\n') i += 1; return i; };
  for (let i = 0; i < text.length; i += 1) {
    if (text[i] === ';') { i = comment(i); continue; }
    if (text[i] !== '(') continue;
    const start = i;
    for (let depth = 0; i < text.length; i += 1) {
      const c = text[i];
      if (c === ';') i = comment(i);
      else if (c === '\\') i += 1;
      else if (c === '"') { i += 1; while (text[i] !== '"') i += text[i] === '\\' ? 2 : 1; }
      else if ('([{'.includes(c)) depth += 1;
      else if (')]}'.includes(c)) { depth -= 1; if (!depth) break; }
    }
    const form = text.slice(start, i + 1);
    found.push({ start, end: i + 1, form, name: /^\((?:def\S*|mf\/def\S*)\s+(?:\^(?:\{[^}]*\}|\S+)\s+)*([^\s()]+)/.exec(form)?.[1] });
  }
  return found;
}

const git = (dir, ...args) => execFileSync('git', ['-C', dir, ...args], { stdio: ['ignore', 'pipe', 'inherit'], encoding: 'utf8' });

function checkout({ to, url, commit, paths }) {
  const dir = at(to);
  fs.mkdirSync(dir, { recursive: true });
  git(dir, 'init', '--quiet');
  git(dir, 'config', 'core.autocrlf', 'false');
  git(dir, 'config', 'core.longpaths', 'true');
  fs.mkdirSync(path.join(dir, '.git', 'info'), { recursive: true });
  git(dir, 'config', 'core.sparseCheckout', 'true');
  fs.writeFileSync(path.join(dir, '.git', 'info', 'sparse-checkout'), paths.join('\n') + '\n');
  git(dir, 'fetch', '--quiet', '--depth', '1', '--filter=blob:none', url, commit);
  git(dir, '-c', 'advice.detachedHead=false', 'checkout', '--quiet', '--force', 'FETCH_HEAD');
  const got = git(dir, 'rev-parse', 'HEAD').trim();
  if (got !== commit) throw new Error(`${url} gave ${got}, not ${commit}`);
}

/** The files of a layer of a public image, by name. A layer is a tar, compressed. */
async function layer({ repository, layer: digest }, wanted) {
  const { token } = await (await fetch(`https://auth.docker.io/token?service=registry.docker.io&scope=repository:${repository}:pull`)).json();
  const answer = await fetch(`https://registry-1.docker.io/v2/${repository}/blobs/${digest}`, { headers: { authorization: `Bearer ${token}` } });
  if (!answer.ok) throw new Error(`the layer with the renderer cannot be read: ${answer.status}`);
  const packed = Buffer.from(await answer.arrayBuffer());
  const hash = 'sha256:' + createHash('sha256').update(packed).digest('hex');
  if (hash !== digest) throw new Error(`the layer with the renderer is another one: ${hash}`);
  const tar = gunzipSync(packed), out = {};
  for (let i = 0; i < tar.length && tar[i];) {
    const name = tar.toString('utf8', i, i + 100).replace(/\0.*$/s, ''), prefix = tar.toString('utf8', i + 345, i + 500).replace(/\0.*$/s, '');
    const size = parseInt(tar.toString('utf8', i + 124, i + 136), 8), whole = prefix ? `${prefix}/${name}` : name;
    if (wanted.includes(whole)) out[whole] = tar.subarray(i + 512, i + 512 + size);
    i += 512 + Math.ceil(size / 512) * 512;
  }
  for (const name of wanted) if (!out[name]) throw new Error(`the layer with the renderer does not have ${name}`);
  return out;
}

async function renderer() {
  const dir = 'opt/penpot/exporter', found = await layer(image, [`${dir}/version.txt`, `${dir}/app.js.map`, `${dir}/resources/wasm/render-wasm.js`, `${dir}/resources/wasm/render-wasm.wasm`]);
  const version = found[`${dir}/version.txt`].toString().trim();
  if (version !== penpot.version) throw new Error(`the renderer is of Penpot ${version}, not ${penpot.version}`);
  fs.mkdirSync(at('renderer'), { recursive: true });
  for (const name of ['render-wasm.js', 'render-wasm.wasm']) fs.writeFileSync(at('renderer', name), found[`${dir}/resources/wasm/${name}`]);
  // The numbers of its enumerations are written by the build of the renderer; the exporter carries that file in its source map.
  const whole = JSON.parse(found[`${dir}/app.js.map`]), maps = whole.sections?.map(section => section.map) ?? [whole];
  const shared = maps.flatMap(map => map.sources.map((name, i) => [name, map.sourcesContent?.[i]])).find(([name, text]) => text && name.endsWith('app/wasm/shared.js'));
  if (!shared) throw new Error('the source map of the exporter does not have the enumerations of the renderer');
  fs.writeFileSync(at('source', 'exporter', 'src', 'app', 'wasm', 'shared.js'), shared[1]);
}

function copyPieces() {
  const source = file => fs.readFileSync(at('source', file), 'utf8'), write = (to, text) => { fs.mkdirSync(path.dirname(at('page', to)), { recursive: true }); fs.writeFileSync(at('page', to), text); };
  const license = source(`${page}/modifiers.cljs`).split('\n').filter((line, i, all) => line.startsWith(';;') && all.slice(0, i).every(l => l.startsWith(';;'))).join('\n');
  for (const { to, requires, from } of pieces) {
    const parts = from.flatMap(([file, names]) => {
      const all = forms(source(file));
      return [`;; ${file}`, ...names.map(name => {
        const form = all.find(f => f.name === name)?.form;
        if (!form) throw new Error(`Penpot ${penpot.version} has no "${name}" in ${file}: the program has to be adapted`);
        return form.replace(/^\(defn-/, '(defn').replace(/\^:private /, '');
      })];
    });
    write(to, `${license}\n\n(ns ${to.replace('.cljs', '').replaceAll('/', '.').replaceAll('_', '-')}\n  "Functions of the page of Penpot ${penpot.version}, as they are. Written by scripts/vendor.mjs."\n  (:require${requires}))\n\n${parts.join('\n\n')}\n`);
  }
  for (const { file, without = [], requires = [] } of files) {
    let text = source(`frontend/src/${file}`);
    for (const { name, start, end } of forms(text).reverse()) if (without.includes(name)) text = text.slice(0, start) + text.slice(end);
    for (const name of requires) { const line = new RegExp(`\\n\\s*\\[${name.replaceAll('.', '\\.')}[^\\]]*\\](\\)*)`); if (!line.test(text)) throw new Error(`${file} does not require ${name}`); text = text.replace(line, '$1'); }
    write(file, text);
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

/** Does nothing when build/penpot is already of this version of this file. */
export async function bring() {
  const mark = at('.done'), id = createHash('sha256').update(fs.readFileSync(import.meta.filename)).digest('hex');
  if (fs.existsSync(mark) && fs.readFileSync(mark, 'utf8') === id) return;
  fs.rmSync(vendor, { recursive: true, force: true });
  console.log(`Penpot ${penpot.version}: source`);
  repositories.forEach(checkout);
  console.log(`Penpot ${penpot.version}: renderer`);
  await renderer();
  copyPieces();
  classes();
  fs.writeFileSync(mark, id);
}

if (process.argv[1] && path.resolve(process.argv[1]) === import.meta.filename) await bring();
