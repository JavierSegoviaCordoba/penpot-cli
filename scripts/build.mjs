// Builds the program into build/: what it takes from Penpot, the compiled source and the renderer.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { makeIfPossible } from './native-program.mjs';
import { prepare } from './native-renderer.mjs';
import { penpot } from './penpot/pins.mjs';
import { bring, vendor } from './vendor.mjs';

const root = path.join(import.meta.dirname, '..');
export const shadow = (...args) => execFileSync(process.execPath, [path.join(root, 'node_modules', 'shadow-cljs', 'cli', 'runner.js'), ...args], { cwd: root, stdio: 'inherit' });

/** `sax` is a CommonJS package: Node only gives it whole, as the default import. */
export function mendImports(file) {
  const text = fs.readFileSync(file, 'utf8'), mended = text.replace(/import\s*\*\s*as (\S+) from\s*"sax"/, 'import $1 from "sax"');
  if (/from\s*"sax"/.test(mended) && !/import \S+ from "sax"/.test(mended)) throw new Error(`${path.basename(file)} does not import \`sax\` as it did: look at mendImports in scripts/build.mjs`);
  fs.writeFileSync(file, mended);
}

if (path.resolve(process.argv[1]) === import.meta.filename) {
  await bring();
  prepare();
  shadow('release', 'program', 'page');
  for (const name of ['program.js', 'page.js']) mendImports(path.join(root, 'build', 'program', name));
  fs.cpSync(path.join(vendor, 'renderer'), path.join(root, 'build', 'program', 'renderer'), { recursive: true });
  fs.writeFileSync(path.join(root, 'build', 'program', 'penpot.json'), JSON.stringify(penpot) + '\n');
  const without = makeIfPossible();
  if (without) console.log(without);
}
