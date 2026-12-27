// The functions of Penpot that src/ calls by name. They come with Penpot, so nothing has to be copied: one that is gone does not compile, and one that
// does something else is only seen here.
import { compare } from './compare.mjs';

const roots = ['common/src', 'frontend/src', 'exporter/src'];
const required = /\[([a-z][\w.*+!?-]*)((?:\s+:[a-z-]+\s+(?:\[[^\]]*\]|[^\s\]]+))*)\s*\]/g;

/** The namespaces of `prefix` that a file requires: [{ space, as, refer }]. */
export function requires(text, prefix = 'app.') {
  return [...text.matchAll(required)].filter(([, space]) => space.startsWith(prefix)).map(([, space, rest]) => ({
    space, as: /:as(?:-alias)?\s+([^\s\]]+)/.exec(rest)?.[1], refer: /:refer\s+\[([^\]]*)\]/.exec(rest)?.[1].split(/\s+/).filter(Boolean) ?? [],
  }));
}

const escaped = text => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
/** The names after `alias/`, not the ones of a keyword as `::dw/ready`. */
export const after = (text, alias) => [...new Set([...text.matchAll(new RegExp(`(?<![\\w:.*+!?/-])${escaped(alias)}/([^\\s()\\[\\]{}"@^\`~,;]+)`, 'g'))].map(m => m[1].replace(/\.$/, '')))];

/** The files of a namespace: a function and a macro with the same one are in two. */
const filesOf = (before, space) => roots.flatMap(root => ['cljs', 'cljc', 'clj'].map(end => `${root}/${space.replaceAll('-', '_').replaceAll('.', '/')}.${end}`)).filter(file => before.read(file) !== null);

/** Where a name of a namespace is written: [file, name]. A namespace also gives names of others, with `(dm/export other/name)`. */
function place(before, space, name, depth = 0) {
  for (const file of filesOf(before, space)) {
    if (before.named(file).has(name)) return [file, name];
    const [, alias] = new RegExp(`\\(dm/export\\s+([\\w.-]+)/${escaped(name)}\\)`).exec(before.read(file)) ?? [];
    const from = alias && depth < 3 && requires(before.read(file)).find(r => r.as === alias);
    if (from) return place(before, from.space, name, depth + 1);
  }
  return null;
}

/** `sources`: [[file of ours, its text]]. A name that is not found in the pinned version is `unknown`: it would not be watched. */
export function used(before, now, sources) {
  const all = new Map();
  for (const [ours, text] of sources) {
    for (const { space, as, refer } of requires(text)) {
      for (const name of new Set([...refer, ...(as ? after(text, as) : [])])) {
        const [file, real] = place(before, space, name) ?? [space, name], key = `${file} ${real}`;
        all.set(key, { file, name: real, ours: new Set([...(all.get(key)?.ours ?? []), ours]) });
      }
    }
  }
  return [...all.values()].flatMap(({ file, name, ours }) => compare(before, now, file, [name]).map(x => ({ ...x, ours: [...ours].join(', ') })));
}
