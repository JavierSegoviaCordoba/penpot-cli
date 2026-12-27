// What happened to some forms of Penpot between two versions of it: { kind, name, file, now?, note? }.
//   changed  it does something else, or says it in another way; only comments and spaces do not count
//   renamed  it is not there, and a new one in the same file is almost the same: `now` is its name
//   moved    it is in another file: `now` is that file
//   gone     nothing like it was found; `note` when another file has one with that name that is not like it
import { alike, plain } from '../penpot/forms.mjs';

const enough = { moved: 0.6, renamed: 0.75 };
const roots = ['common/src', 'frontend/src', 'exporter/src', 'backend/src'];
const clojure = /\.clj[cs]?$/;

function renamed(before, after, form) {
  const [best] = [...after].filter(([name]) => !before.has(name)).map(([name, other]) => [alike(form, other), name]).sort((a, b) => b[0] - a[0]);
  return best?.[0] >= enough.renamed ? best[1] : null;
}

/** The form of `file` called `name`, that the old version has and the new one does not. */
function lost(before, after, file, name) {
  const form = before.named(file).get(name), it = { name, file };
  const places = roots.flatMap(root => after.files(root)).filter(other => other !== file && clojure.test(other) && after.read(other).includes(name) && after.named(other).has(name));
  const [best] = places.map(other => [alike(form, after.named(other).get(name)), other]).sort((a, b) => b[0] - a[0]);
  if (best?.[0] >= enough.moved) return { kind: 'moved', ...it, now: best[1] };
  const now = renamed(before.named(file), after.named(file), form);
  if (now) return { kind: 'renamed', ...it, now };
  return { kind: 'gone', ...it, ...(best && { note: `another one with that name is in ${best[1]}` }) };
}

/** `names` of `file`; without them, the whole file. A name that the old version did not have either is `unknown`: what names it is wrong. */
export function compare(before, after, file, names) {
  if (!names) {
    const [a, b] = [before.read(file), after.read(file)], it = { name: file.split('/').at(-1), file };
    return a === b ? [] : [a === null ? { kind: 'new', ...it } : { kind: b === null ? 'gone' : 'changed', ...it }];
  }
  return names.flatMap(name => {
    const [a, b] = [before.named(file).get(name), after.named(file).get(name)];
    if (a === undefined) return [{ kind: 'unknown', name, file }];
    if (b === undefined) return [lost(before, after, file, name)];
    return plain(a) === plain(b) ? [] : [{ kind: 'changed', name, file }];
  });
}
