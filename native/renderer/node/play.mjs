// Plays a tape in Node, with the renderer as Penpot gives it: how long it takes, to compare with the program in Rust, which plays the same one. With a
// second file it writes the tape again with the answers of now, without the fonts: what Penpot would do if it had none.
//
//   node --expose-gc node/play.mjs <folder of render-wasm.js and .wasm> <tape> [<new tape without fonts>]
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { record } from './recorder.mjs';
import { fixSeed } from './seed.mjs';

const [from, tape, to] = process.argv.slice(2);
fixSeed();
const { default: create } = await import(pathToFileURL(path.resolve(from, 'render-wasm.js')));
const compiled = await WebAssembly.compile(fs.readFileSync(path.resolve(from, 'render-wasm.wasm')));
const begun = performance.now();
const renderer = await create({ instantiateWasm: (imports, done) => { WebAssembly.instantiate(compiled, imports).then(done); return {}; } });
const started = performance.now() - begun;
const steps = fs.readFileSync(tape, 'utf8').trim().split('\n').map(line => {
  const { call, numbers, given } = JSON.parse(line);
  return { name: `_${call}`, numbers, given: given === undefined ? null : Uint8Array.from(Buffer.from(given, 'hex')) };
}).filter(({ name }) => !(to && name === '_store_font'));
if (to) record(renderer, to);

const start = performance.now();
for (const { name, numbers, given } of steps) {
  if (given) renderer.HEAPU8.set(given, renderer._alloc_bytes(given.length) >>> 0);
  renderer[name](...numbers);
}
const time = performance.now() - start;
globalThis.gc?.();
console.log(`${steps.length} calls: ${time.toFixed(0)} ms, started in ${started.toFixed(1)} ms; ${(process.memoryUsage().rss / 2 ** 20).toFixed(0)} MiB in use, ${renderer.HEAPU8.length / 2 ** 20} of the renderer`);
