// Downloads the source of a version of Penpot to compare it: what vendor.mjs takes and what is only looked at. It goes to build/changes, one folder for
// each commit, and it is not downloaded again.
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { adapted } from '../penpot/adapted.mjs';
import { checkout } from '../penpot/checkout.mjs';
import { source } from '../penpot/pins.mjs';
import { commands } from './server.mjs';
import { manifests } from './libraries.mjs';
import { rust } from './renderer.mjs';

const folder = path.join(import.meta.dirname, '..', '..', 'build', 'changes');
const paths = [...new Set([...source.paths, ...[...manifests, rust, commands, ...adapted.flatMap(({ from }) => from.map(([file]) => file))].map(file => `/${file}`)])];
const recipe = createHash('sha256').update(paths.join('\n')).digest('hex').slice(0, 8);

export function bring(commit) {
  const dir = path.join(folder, `${commit.slice(0, 12)}-${recipe}`), done = path.join(dir, '.git', 'done');
  if (!fs.existsSync(done)) {
    fs.rmSync(dir, { recursive: true, force: true });
    checkout(dir, { url: source.url, commit, paths });
    fs.writeFileSync(done, commit);
  }
  return dir;
}
