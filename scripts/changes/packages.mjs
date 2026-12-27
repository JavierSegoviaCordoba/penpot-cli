// The npm packages that Penpot's own code requires: the ones that are a stand-in here (stand-in/), and the ones that it did not require before.
import { forms } from '../penpot/forms.mjs';
import { after as namesOf } from './used.mjs';

const places = ['common/src/', 'frontend/src/', 'exporter/src/app/wasm.cljs', 'exporter/src/app/wasm/'];
const strings = /\["([^"]+)"((?:\s+:[a-z-]+\s+(?:\[[^\]]*\]|[^\s\]]+))*)\s*\]/g;

/** Each package that a file of ClojureScript requires, and the names that it uses of it: [{ name, part, names }]. `x$default` is the part `default`. */
export function packages(text) {
  const head = forms(text).find(({ form }) => form.startsWith('(ns'))?.form ?? '';
  return [...head.matchAll(strings)].map(([, said, rest]) => {
    const [name, part] = said.split('$'), as = /:as\s+([^\s\]]+)/.exec(rest)?.[1], refer = /:refer\s+\[([^\]]*)\]/.exec(rest)?.[1].split(/\s+/).filter(Boolean) ?? [];
    return { name, part, names: [...new Set([...refer, ...(as ? namesOf(text, as) : [])])] };
  });
}

/** name -> { files, names, default }: all that the taken code requires. */
function all(tree) {
  const found = new Map();
  for (const file of places.flatMap(place => tree.files(place)).filter(name => /\.clj[cs]$/.test(name))) {
    for (const { name, part, names } of packages(tree.read(file))) {
      const it = found.get(name) ?? { file, names: new Set(), inside: new Set() };
      for (const n of names) (part === 'default' ? it.inside : it.names).add(n);
      found.set(name, it);
    }
  }
  return found;
}

/** `standIns`: Map of the name of a package -> its module, loaded. */
export function standIns(tree, modules) {
  const required = all(tree);
  return [...modules].flatMap(([name, module]) => {
    const it = required.get(name), file = `stand-in/${name.split('/').at(-1)}/index.js`;
    if (!it) return [{ kind: 'gone', name, file, note: 'Penpot does not require it any more' }];
    const lacks = [...[...it.names].filter(n => !(n in module)), ...[...it.inside].filter(n => !(n in (module.default ?? {}))).map(n => `default.${n}`)];
    return lacks.map(n => ({ kind: 'missing', name: `${name} ${n}`, file, note: `${it.file} uses it and the stand-in does not have it` }));
  });
}

/** The packages that the new version requires and the old one did not. `ours`: the names in package.json. */
export function newPackages(before, after, ours) {
  const old = all(before), whole = name => name.split('/').slice(0, name.startsWith('@') ? 2 : 1).join('/');
  return [...all(after)].filter(([name]) => !old.has(name) && !ours.has(whole(name)) && !name.startsWith('node:') && !/^[./]/.test(name))
    .map(([name, { file }]) => ({ kind: 'new', name, file, note: 'a package for package.json, or a stand-in when it is only for the screen' }));
}
