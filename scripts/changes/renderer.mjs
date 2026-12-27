// The renderer: the functions of it that this program calls or replaces itself, in the Rust of render-wasm, and the image where it is published.
import { image } from '../penpot/pins.mjs';
import { plain } from '../penpot/forms.mjs';

export const rust = 'render-wasm/src/';

/** name -> the functions that a file of Rust gives to JavaScript, whole. */
export function given(text, into = new Map()) {
  for (const { index, 1: name } of text.matchAll(/^pub extern "C" fn (\w+)/gm)) {
    const end = /^\}/m.exec(text.slice(index)); // rustfmt leaves the last bracket of a function alone at the beginning of its line
    into.set(name, text.slice(index, end ? index + end.index + 1 : undefined));
  }
  return into;
}

/** The names in a source of ours: (h/call module "_render_shape"). One that ends in _ is the beginning of many. */
export const called = text => [...new Set([...text.matchAll(/"_([a-z][a-z0-9_]*[a-z0-9])"/g)].map(m => m[1]))];

const head = form => form.slice(0, form.indexOf('{')).replace(/\s+/g, ' ');
// The comments of Rust, as the ones of Clojure, do nothing.
const code = form => plain(form.replace(/\/\/[^\n]*/g, ''));

export function functions(before, after, sources) {
  const all = tree => tree.files(rust).filter(file => file.endsWith('.rs')).reduce((into, file) => given(tree.read(file), into), new Map()), [old, now] = [all(before), all(after)];
  return sources.flatMap(([ours, text]) => called(text).flatMap(name => {
    const [a, b] = [old.get(name), now.get(name)], it = { name: `_${name}`, file: rust, ours };
    if (!a) return [{ kind: 'unknown', ...it }];
    if (!b) return [{ kind: 'gone', ...it }];
    if (code(a) === code(b)) return [];
    return [{ kind: 'changed', ...it, ...(head(a) === head(b) ? {} : { note: `its parameters too: ${head(b)}` }) }];
  }));
}

/** What to write in pins.mjs. `published`: see registry.mjs. */
export async function newImage(version, published) {
  const it = { name: `${image.repository}:${version}`, file: 'scripts/penpot/pins.mjs' }, { layer, why } = await published(image.repository, version, image.folder);
  if (!layer) return [{ kind: 'missing', ...it, note: why }];
  return layer === image.layer ? [] : [{ kind: 'changed', ...it, now: layer }];
}
