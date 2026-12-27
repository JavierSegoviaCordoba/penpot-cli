// `picture --language`: what the texts of a file say in another language. Only the extension of the plugin that keeps the translations knows it.
import { Refusal } from '../print.mjs';
import { contextOf } from './context.mjs';
import { own } from './store.mjs';

/** Each text with other words, `{ id, runs }`, or why it stays as the design has it, `{ id, left }`. */
export async function textsIn(c, extensions, file, language) {
  const able = extensions.filter(x => x.translations), there = new Set();
  if (!able.length) throw new Refusal(`no extension keeps translations${extensions.length ? `; there are: ${extensions.map(x => x.name).join(', ')}` : ''}. The plugin that keeps them brings one: see \`penpot-cli extension --help\``);
  for (const extension of able) {
    const texts = await own(extension, async () => {
      const read = await contextOf(c, extension).read(file);
      const languages = read ? extension.translations.languages(read) : [];
      if (languages.includes(language)) return extension.translations.texts(read, language);
      for (const x of languages) there.add(x);
    });
    if (texts) return texts;
  }
  throw new Refusal(`the file has no language "${language}"; ${there.size ? `there are: ${[...there].join(', ')}` : 'it has none'}`);
}

/** What a person has to know of those pictures. */
export function about({ left = [], unfit = [] }, language) {
  const row = x => `  ${x.board} > "${x.words.replace(/\s+/g, ' ').slice(0, 80)}"`;
  return [
    ...(left.length ? [`${left.length} texts stay as they are, without words in "${language}":`, ...left.map(x => `${row(x)}: ${x.why}`)] : []),
    ...(unfit.length ? [`${unfit.length} texts do not fit in "${language}":`, ...unfit.map(row)] : []),
  ];
}
