// Asks Penpot and the engine the same invented things: `node run.mjs <group> [rounds] [seed...]`. See README.md.
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const here = import.meta.dirname, cases = path.join(here, 'build', 'cases');
const [group, rounds = '1000', ...rest] = process.argv.slice(2), seeds = rest.length ? rest : ['1', '2', '3', '4'];
if (!group) { console.error('Say the group: applied, assets, geometry, layout, cells, lines, boolean'); process.exit(2); }

const record = (seed) => new Promise((resolve, reject) => {
  const file = path.join(cases, `${group}-${seed}.txt`);
  const child = spawn(process.execPath, ['--import', pathToFileURL(path.join(here, 'cube-root.mjs')).href, path.join(here, 'build', 'program', 'random.js'), group, seed, rounds, file], { stdio: 'inherit' });
  child.on('error', reject);
  child.on('exit', (code) => (code === 0 ? resolve(file) : reject(new Error(`the seed ${seed} ended with ${code}`))));
});

mkdirSync(cases, { recursive: true });
const files = [];
// Four at a time: each one is a Node with Penpot inside.
for (let at = 0; at < seeds.length; at += 4) files.push(...await Promise.all(seeds.slice(at, at + 4).map(record)));
try {
  execFileSync('cargo', ['run', '-q', '-j4', '--release', '--manifest-path', path.join(here, 'compare', 'Cargo.toml'), '--', ...files],
    { stdio: 'inherit', env: { RAYON_NUM_THREADS: '4', ...process.env } });
} catch (error) {
  process.exitCode = error.status || 1;
} finally {
  rmSync(cases, { recursive: true, force: true });
}
