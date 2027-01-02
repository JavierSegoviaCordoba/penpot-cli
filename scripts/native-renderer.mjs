// The renderer for the program in Rust (native/renderer), in build/native/renderer. It is the one of build/penpot/renderer with its exceptions written in the
// final form of WebAssembly: Penpot builds it with the old one, that only browsers and Node run. It also starts with less memory. Nothing else of it changes.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { bring, vendor } from './vendor.mjs';
import { startingWith } from './wasm-memory.mjs';

const root = path.join(import.meta.dirname, '..'), tool = path.join(root, 'node_modules', 'binaryen');
export const folder = path.join(root, 'build', 'native', 'renderer');

// What the renderer of Penpot uses. Without them wasm-opt refuses it, and with `-all` it writes things that are not final yet.
const features = ['bulk-memory', 'bulk-memory-opt', 'exception-handling', 'extended-const', 'multivalue', 'mutable-globals', 'nontrapping-float-to-int', 'reference-types', 'sign-ext', 'simd', 'threads'];

/** MB. Its stack and its data take 2. */
const atFirst = 16;

// The fonts of Google that Penpot knows: the program in Rust needs to say where each one is.
const folderOfFonts = path.join(vendor, 'source', 'common', 'resources', 'fonts'), ofGoogle = () => path.join(folderOfFonts, fs.readdirSync(folderOfFonts).find(name => /^gfonts\..*\.json$/.test(name)));

/** Does nothing when it is already made from that renderer, with this tool and this recipe. */
export function prepare(from = path.join(vendor, 'renderer'), to = folder, fonts = ofGoogle()) {
  const wasm = path.join(from, 'render-wasm.wasm'), mark = path.join(to, 'made-from.txt');
  const { version } = JSON.parse(fs.readFileSync(path.join(tool, 'package.json'), 'utf8'));
  const id = [fs.readFileSync(wasm), fs.readFileSync(path.join(from, 'render-wasm.js')), fs.readFileSync(fonts), version, features.join(' '), String(atFirst)].reduce((hash, part) => hash.update(part), createHash('sha256')).digest('hex');
  if (fs.existsSync(mark) && fs.readFileSync(mark, 'utf8').trim() === id) return false;
  fs.rmSync(to, { recursive: true, force: true });
  fs.mkdirSync(to, { recursive: true });
  const made = path.join(to, 'render-wasm.wasm');
  execFileSync(process.execPath, [path.join(tool, 'bin', 'wasm-opt'), wasm, ...features.map(name => `--enable-${name}`), '--translate-to-exnref', '-o', made], { stdio: 'inherit' });
  fs.writeFileSync(made, startingWith(atFirst, fs.readFileSync(made)));
  fs.copyFileSync(path.join(from, 'render-wasm.js'), path.join(to, 'render-wasm.js'));
  fs.copyFileSync(fonts, path.join(to, 'google-fonts.json'));
  fs.writeFileSync(mark, `${id}\n`);
  return true;
}

if (process.argv[1] && path.resolve(process.argv[1]) === import.meta.filename) {
  await bring();
  prepare();
}
