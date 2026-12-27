// What to write to go to a version of Penpot, worked out whole before any file is touched. Nothing here goes out to the network.
import * as write from './write.mjs';

const pins = 'scripts/penpot/pins.mjs', edn = 'shadow-cljs.edn', npm = 'package.json';
const writers = {
  [pins]: (text, { url }, value) => write.library(text, url, value),
  [edn]: (text, { name }, value) => write.dependency(text, name, value),
  [npm]: (text, { name }, value) => write.npmPackage(text, name, value),
};

/** The one version of ours for what Penpot asks for: the first of a `^`, and nothing for a range that is not so simple. */
export function exact(asked) {
  if (!asked || /\.x\b/.test(asked)) return null;
  if (/^[\w-]+\/[\w.-]+#[\w.-]+$/.test(asked)) return `github:${asked}`;
  return /^(?:\^|~)?([\w.+-]+|github:[\w.\/#-]+)$/.exec(asked)?.[1] ?? null;
}

/**
 * `to`: { version, commit }. `image`: { layer } or { why }. `asks`: the libraries with another version here, as libraries.mjs says them. `read`: the text of a file.
 * It gives { files: Map of file -> its new text, written, left }; the last two are lines for a person.
 */
export function plan({ to, image, asks, read }) {
  const texts = new Map(), files = new Map(), written = [], left = [];
  const change = (file, what, make) => {
    if (!texts.has(file)) texts.set(file, read(file));
    const old = texts.get(file), text = make(old);
    if (text === old) return;
    texts.set(file, text); files.set(file, text); written.push(`${file}: ${what}`);
  };
  change(pins, `version ${to.version}`, text => write.version(text, to.version));
  change(pins, `commit ${to.commit}`, text => write.commit(text, to.commit));
  if (image.layer) change(pins, `layer ${image.layer}`, text => write.layer(text, image.layer));
  else left.push(`${pins}: the layer of the renderer of ${to.version}: ${image.why}`);
  for (const ask of asks) {
    const value = exact(ask.wants.version);
    if (value) change(ask.file, `${ask.name} ${value}`, text => writers[ask.file](text, ask, value));
    else left.push(`${ask.file}: ${ask.name}, Penpot asks for ${ask.now}`);
  }
  for (const file of ['README.md', 'NOTICE', edn]) change(file, 'the version in its text', text => write.sentences(text, to.version));
  return { files, written, left };
}
