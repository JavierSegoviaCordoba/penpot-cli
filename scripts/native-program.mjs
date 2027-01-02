// The program in Rust that takes the libraries (native/update), in build/native. `npm run build` makes it when there is a Rust; without it everything works, and a
// page of Penpot takes the libraries, slower. `npm run build:native` makes only this, and fails if it cannot.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const root = path.join(import.meta.dirname, '..'), source = path.join(root, 'native', 'update');
const file = process.platform === 'win32' ? 'penpot-update.exe' : 'penpot-update';
export const program = path.join(root, 'build', 'native', file);

/** Puts a file in the place of another one. Windows does not write over a program that runs, but lets its name be changed. */
export function replace(from, to) {
  const fresh = `${to}.${process.pid}.new`, old = `${to}.${process.pid}.old`;
  fs.mkdirSync(path.dirname(to), { recursive: true });
  fs.copyFileSync(from, fresh);
  if (fs.existsSync(to)) fs.renameSync(to, old);
  fs.renameSync(fresh, to);
  for (const name of fs.readdirSync(path.dirname(to)).filter(name => name.startsWith(`${path.basename(to)}.`) && name.endsWith('.old'))) {
    try { fs.rmSync(path.join(path.dirname(to), name), { force: true }); } catch { /* it still runs: the next build takes it away */ }
  }
}

/** The version of `cargo`, or nothing if there is none. */
export function cargo(command = 'cargo') {
  try { return execFileSync(command, ['--version'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { return undefined; }
}

export function make() {
  const target = path.join(source, 'target');
  execFileSync('cargo', ['build', '--release', '--locked', '--target-dir', target], { cwd: source, stdio: 'inherit' });
  replace(path.join(target, 'release', file), program);
}

/** For the whole build: what it says when the program was not made, or nothing. */
export function makeIfPossible({ version = cargo, build = make } = {}) {
  const without = why => `The program in Rust is not built, ${why}: a page of Penpot takes the libraries, slower. \`npm run build:native\` builds it, with https://rustup.rs`;
  if (!version()) return without('there is no Rust here');
  try { build(); return undefined; } catch (error) { return without(error.message.split('\n')[0]); }
}

if (process.argv[1] && path.resolve(process.argv[1]) === import.meta.filename) {
  if (!cargo()) throw new Error('there is no `cargo`: Rust is installed with https://rustup.rs');
  make();
}
