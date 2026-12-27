// Puts a version in the text of a file of this repository. Each one changes only what it says, and it is an error when that is not there.
const escaped = text => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** `pattern` has two groups: what goes before the version and after it. */
function put(text, pattern, value, what) {
  if (text.search(pattern) < 0) throw new Error(`${what} is not where it was: it has to be written by hand, and scripts/update/write.mjs has to know the new place`);
  return text.replace(pattern, (_, before, after) => `${before}${value}${after}`);
}

/** pins.mjs */
export const version = (text, value) => put(text, /(export const penpot = \{ version: ')[^']+(')/, value, 'the version of Penpot');
export const commit = (text, value) => put(text, /(export const penpot = \{ version: '[^']+', commit: ')[0-9a-f]+(')/, value, 'the commit of Penpot');
export const layer = (text, value) => put(text, /(layer: ')sha256:[0-9a-f]+(')/, value, 'the layer of the renderer');
export const library = (text, url, value) => put(text, new RegExp(`(url: '${escaped(url)}', commit: ')[0-9a-f]+(')`), value, url);

/** shadow-cljs.edn: `instaparse/instaparse` is written there as `instaparse`. */
export function dependency(text, name, value) {
  const [group, short] = name.split('/'), said = group === short ? `(?:${escaped(name)}|${escaped(short)})` : escaped(name);
  return put(text, new RegExp(`(\\[${said}\\s+")[^"]+("\\])`), value, name);
}

/** package.json */
export const npmPackage = (text, name, value) => put(text, new RegExp(`("${escaped(name)}": ")[^"]+(")`), value, name);

/** The sentences that say the version: "Penpot 1.2.3", "penpotapp/exporter 1.2.3". */
export const sentences = (text, value) => put(text, /((?:Penpot|penpotapp\/exporter) )\d+\.\d+\.\d+(?:-[A-Z]+\d+)?()/g, value, 'the version in a sentence');
