// What an extension is. It is checked when it is added, and not in the middle of a command.
import { Refusal } from '../print.mjs';

/** Goes up when an extension that was made for the one of before cannot work any more. */
export const api = 1;

const word = /^[a-z][a-z0-9-]*$/;
const isText = x => typeof x === 'string' && x.trim() !== '';
const isFunction = x => typeof x === 'function';

export function checked(extension, taken = []) {
  const no = why => { throw new Refusal(`it is not a right extension: ${why}`); };
  if (!extension || typeof extension !== 'object') no('its file has to have an object as its default export');
  const { name, version, summary, data, read, translations, rules = [], commands = {} } = extension;
  if (extension.api !== api) no(`it is made for the version ${extension.api} of the extensions, and this penpot-cli has the ${api}`);
  if (!word.test(name ?? '')) no('its `name` has to be a word in small letters, as "notes"');
  if (taken.includes(name)) no(`"${name}" is a command of penpot-cli`);
  if (!isText(version)) no('it does not say its `version`');
  if (!isText(summary)) no('it does not say its `summary`');
  if (data && !isText(data.namespace)) no('its `data` does not say its `namespace`');
  if (data) for (const key of ['check', 'marks']) if (data[key] && !isFunction(data[key])) no(`\`${key}\` of its \`data\` is not a function`);
  if (read && !isFunction(read)) no('its `read` is not a function');
  for (const rule of rules) if (!word.test(rule?.id ?? '') || !isText(rule.summary) || !isFunction(rule.find)) no('each one of its `rules` needs `id`, `summary` and `find`');
  if (rules.length && !read) no('it has `rules` and no `read`, that gives them the file');
  if (translations && !(isFunction(translations.languages) && isFunction(translations.texts))) no('its `translations` need the functions `languages` and `texts`');
  if (translations && !read) no('it has `translations` and no `read`, that gives them the file');
  for (const [key, command] of Object.entries(commands)) if (!word.test(key) || !isText(command.summary) || typeof command.args !== 'string' || !isFunction(command.run)) no(`its command "${key}" needs \`args\`, \`summary\` and \`run\``);
  return { ...extension, rules, commands };
}
