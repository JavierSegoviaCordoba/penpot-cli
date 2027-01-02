// The program in Rust that takes the libraries (native/update), in build/native. `npm run build` makes it when there is a Rust; without it everything works but to
// take libraries, that a page of Penpot does when it is asked for. `npm run build:native` makes only this, and fails if it cannot.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const root = path.join(import.meta.dirname, '..'), source = path.join(root, 'native', 'update');
const file = process.platform === 'win32' ? 'penpot-update.exe' : 'penpot-update';
export const program = path.join(root, 'build', 'native', file);

/** Takes a file out of its place. Windows does not delete a program that runs, but lets its name be changed: the next build takes it away. */
function takeAway(file) {
  if (fs.existsSync(file)) fs.renameSync(file, `${file}.${process.pid}.old`);
  if (!fs.existsSync(path.dirname(file))) return;
  for (const name of fs.readdirSync(path.dirname(file)).filter(name => name.startsWith(`${path.basename(file)}.`) && name.endsWith('.old'))) {
    try { fs.rmSync(path.join(path.dirname(file), name), { force: true }); } catch { /* it still runs */ }
  }
}

/** Puts a file in the place of another one, that may be a program that runs. */
export function replace(from, to) {
  const fresh = `${to}.${process.pid}.new`;
  fs.mkdirSync(path.dirname(to), { recursive: true });
  fs.copyFileSync(from, fresh);
  takeAway(to);
  fs.renameSync(fresh, to);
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

/** For the whole build: what it says when the program was not made, or nothing. The one of another build is not left in its place, as it would do another work. */
export function makeIfPossible({ version = cargo, build = make, at = program } = {}) {
  const without = why => { takeAway(at); return `The program in Rust is not built, ${why}: libraries are only taken with \`--engine page\`, slower. \`npm run build:native\` builds it, with https://rustup.rs`; };
  if (!version()) return without('there is no Rust here');
  try { build(); return undefined; } catch (error) { return without(error.message.split('\n')[0]); }
}

if (process.argv[1] && path.resolve(process.argv[1]) === import.meta.filename) {
  if (!cargo()) throw new Error('there is no `cargo`: Rust is installed with https://rustup.rs');
  make();
}
