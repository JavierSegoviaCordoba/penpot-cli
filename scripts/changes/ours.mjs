// What this repository has that depends on Penpot, read from its files.
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { adapted } from '../penpot/adapted.mjs';
import { pieces } from '../penpot/pieces.mjs';
import { libraries as git } from '../penpot/pins.mjs';

const root = path.join(import.meta.dirname, '..', '..');
const read = file => fs.readFileSync(path.join(root, file), 'utf8').replaceAll('\r\n', '\n');
const inside = (dir, end) => fs.readdirSync(path.join(root, dir)).filter(name => name.endsWith(end)).map(name => `${dir}/${name}`);

export async function ours() {
  const npm = read('package.json'), modules = new Map();
  for (const [name, version] of Object.entries(JSON.parse(npm).dependencies)) {
    if (version.startsWith('file:')) modules.set(name, await import(pathToFileURL(path.join(root, version.slice(5), 'index.js')).href));
  }
  return { pieces, adapted, git, npm, modules, edn: read('shadow-cljs.edn'), sources: [...inside('src/penpot_cli', '.cljs'), ...inside('cli', '.mjs')].map(file => [file, read(file)]) };
}
