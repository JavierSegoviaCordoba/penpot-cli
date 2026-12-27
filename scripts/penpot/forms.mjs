// Reads the forms of a Clojure file without running it: enough to take one by its name (vendor.mjs) and to compare it with the one of another version.

/** Where the form that opens at `start` ends: the place after its last bracket. */
function endOf(text, start) {
  const comment = i => { while (i < text.length && text[i] !== '\n') i += 1; return i; };
  for (let i = start, depth = 0; i < text.length; i += 1) {
    const c = text[i];
    if (c === ';') i = comment(i);
    else if (c === '\\') i += 1;
    else if (c === '"') { i += 1; while (i < text.length && text[i] !== '"') i += text[i] === '\\' ? 2 : 1; }
    else if ('([{'.includes(c)) depth += 1;
    else if (')]}'.includes(c)) { depth -= 1; if (!depth) return i + 1; }
  }
  return text.length;
}

const nameOf = form => /^\((?:[\w.]+\/)?(?:def\S*)\s+(?:\^(?:\{[^}]*\}|\S+)\s+)*([^\s()]+)/.exec(form)?.[1];

/** The forms of the first level of a Clojure file: [{ name, start, end, form }]. */
export function forms(text) {
  const found = [];
  for (let i = 0; i < text.length; i += 1) {
    if (text[i] === ';') { while (i < text.length && text[i] !== '\n') i += 1; continue; }
    if (text[i] !== '(') continue;
    const end = endOf(text, i), form = text.slice(i, end);
    found.push({ start: i, end, form, name: nameOf(form) });
    i = end - 1;
  }
  return found;
}

/**
 * name -> its form, also of what is inside `#?(:clj ... :cljs ...)`. A name with several forms, as one for each platform or the methods of a multimethod,
 * has them all together. The methods of a protocol are names too.
 */
export function named(text, into = new Map()) {
  const add = (name, form) => into.set(name, into.has(name) ? `${into.get(name)}\n${form}` : form);
  for (const { form, name } of forms(text)) {
    if (name) add(name, form);
    if (/^\(defprotocol\s/.test(form)) for (const { form: method } of forms(form.slice(1, -1))) add(/^\(([^\s()]+)/.exec(method)[1], method);
    if (name) continue;
    if (/^\(:clj/.test(form)) named(form.slice(1, -1), into);
  }
  return into;
}

/** What a form is made of, without its comments and spaces: texts, characters, brackets and the rest. */
const pieces = form => form.match(/"(?:\\[^]|[^"\\])*"?|\\[^]|;[^\n]*|[()[\]{}]|[^\s,()[\]{}";\\]+/g)?.filter(x => x[0] !== ';') ?? [];

/** Two forms that are equal here do the same: only their comments and their spaces can be different. */
export const plain = form => pieces(form).join(' ');

/** How much two forms have in common, from 0 to 1, whatever their names are. */
export function alike(a, b) {
  const [x, y] = [a, b].map(form => pieces(form).filter(p => !/^[()[\]{}]$/.test(p))), left = new Map();
  for (const w of x) left.set(w, (left.get(w) ?? 0) + 1);
  let same = 0;
  for (const w of y) if (left.get(w)) { same += 1; left.set(w, left.get(w) - 1); }
  return x.length + y.length ? (2 * same) / (x.length + y.length) : 1;
}
