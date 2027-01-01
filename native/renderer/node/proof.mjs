// Runs the scenes in Node with the renderer of Penpot and writes their tapes, that the program in Rust plays.
//
//   node node/proof.mjs <folder of render-wasm.js and .wasm> <folder for the tapes> [<font.ttf> <weight>]
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { many, small } from './scenes.mjs';
import { record } from './recorder.mjs';
import { fixSeed, restart } from './seed.mjs';
import { storeFont } from './shapes.mjs';

const [from, to, font, weight = '400'] = process.argv.slice(2);
fixSeed(); // before the renderer is loaded
const { default: create } = await import(pathToFileURL(path.resolve(from, 'render-wasm.js')));
const compiled = await WebAssembly.compile(fs.readFileSync(path.resolve(from, 'render-wasm.wasm')));

async function start() {
  restart();
  const renderer = await create({ instantiateWasm: (imports, done) => { WebAssembly.instantiate(compiled, imports).then(done); return {}; } });
  return renderer;
}

async function scene(name, run) {
  const renderer = await start(), tape = record(renderer, path.join(to, `${name}.tape`));
  renderer._init_headless(1920, 1080);
  const answer = run(renderer);
  tape.flush();
  return answer;
}

const show = moved => [...moved].map(([id, numbers]) => `${id}: ${numbers.map(n => +n.toFixed(4)).join(' ')}`).join('\n    ');
const print = ({ texts, moved }) => {
  for (const [id, { width, height }] of Object.entries(texts)) console.log(`  text ${id}: ${width} x ${height}`);
  for (const [name, layers] of Object.entries(moved)) console.log(`  ${name}:\n    ${show(layers)}`);
};

fs.mkdirSync(to, { recursive: true });
console.log('small');
print(await scene('small', renderer => small(renderer)));
if (font) {
  const id = [0xf0000000, 0, 0, 1];
  console.log('small, with another font');
  print(await scene('font', renderer => {
    storeFont(renderer, id, Number(weight), fs.readFileSync(font));
    return small(renderer, { font: id, weight: Number(weight) });
  }));
}
for (const count of [1000, 5000, 25000]) {
  const renderer = await start();
  renderer._init_headless(1920, 1080);
  const before = performance.now(), { shapes, moved } = many(renderer, count), time = performance.now() - before;
  console.log(`${shapes} shapes: ${time.toFixed(0)} ms, ${moved} moved, ${renderer.HEAPU8.length / 2 ** 20} MiB of the renderer, ${(process.memoryUsage().rss / 2 ** 20).toFixed(0)} MiB in use`);
  await scene(`many-${count}`, one => many(one, count));
}
