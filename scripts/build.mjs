// Builds the program into build/: what it takes from Penpot, the compiled source and the renderer.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { bring, penpot, vendor } from './vendor.mjs';

const root = path.join(import.meta.dirname, '..');
export const shadow = (...args) => execFileSync(process.execPath, [path.join(root, 'node_modules', 'shadow-cljs', 'cli', 'runner.js'), ...args], { cwd: root, stdio: 'inherit' });

/** `sax` is a CommonJS package: Node only gives it whole, as the default import. */
export function mendImports(file) {
  const text = fs.readFileSync(file, 'utf8'), mended = text.replace(/import\s*\*\s*as (\S+) from\s*"sax"/, 'import $1 from "sax"');
  if (mended === text) throw new Error(`${file} does not import sax`);
  fs.writeFileSync(file, mended);
}

if (path.resolve(process.argv[1]) === import.meta.filename) {
  await bring();
  shadow('release', 'program');
  mendImports(path.join(root, 'build', 'program', 'program.js'));
  fs.cpSync(path.join(vendor, 'renderer'), path.join(root, 'build', 'program', 'renderer'), { recursive: true });
  fs.writeFileSync(path.join(root, 'build', 'program', 'penpot.json'), JSON.stringify(penpot) + '\n');
}
