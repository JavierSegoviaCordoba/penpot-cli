// `penpot-cli extension`, and the commands that each extension brings: `penpot-cli <extension> <command> ...`.
import { extensionsOutcome } from '../format/reading.mjs';
import { Refusal, say, table } from '../print.mjs';
import { contextOf } from './context.mjs';
import { add, installed, known, load, own, remove } from './store.mjs';

const one = x => `${x.name} ${x.version}`;

function brings({ data, rules, commands }) {
  const names = Object.keys(commands);
  if (names.length) say(`  commands: ${names.join(', ')}`);
  if (rules.length) say(`  rules:    ${rules.map(x => x.id).join(', ')}`);
  if (data) say(`  data:     ${data.namespace}`);
}

/** `taken`: gives the names that no extension can have. */
export const extensionCommand = taken => ({
  args: '[add|update|remove] [address or name]', alone: true,
  summary: 'what the plugins of Penpot add here: the address of the manifest of the plugin, or a folder. Alone, the ones that there are. See docs/extensions.md',
  async run(c, [what, name]) {
    if (!what) {
      const all = installed();
      if (c.json) c.answer(extensionsOutcome(all)); else if (all.length) table(all.map(x => [x.name, x.version, x.from, x.summary])); else say('no extensions');
      return 0;
    }
    if (!['add', 'update', 'remove'].includes(what)) throw new Refusal(`it is add, update or remove, and not "${what}"`);
    if (!name && what !== 'update') throw new Refusal(what === 'add' ? 'say the address of the manifest of the plugin, the same one that Penpot asks for, or a folder' : 'say which one');
    if (what === 'remove') { remove(name); say(`removed: ${name}. The data of its plugin stays in the files`); return 0; }
    if (what === 'add') {
      const { one: x, extension, before } = await add(name, { taken: taken() });
      say(`${before ? 'added again' : 'added'}: ${one(x)}, ${x.summary}`);
      brings(extension);
      return 0;
    }
    for (const x of name ? [known(name)] : installed()) {
      const { one: now, extension } = await add(x.from, { taken: taken(), expected: x.name });
      say(now.hash === x.hash ? `${one(x)}: there is nothing new` : now.version === x.version ? `${one(x)}: its file is another one now` : `${x.name}: ${x.version} -> ${now.version}`);
      if (now.hash !== x.hash) brings(extension);
    }
    return 0;
  },
});

/** The commands of an extension, in the same form as the ones of penpot-cli; nothing if there is no such extension. */
export async function commandsOf(name) {
  const there = installed().find(x => x.name === name);
  if (!there) return null;
  const extension = await load(there);
  return { summary: `${extension.summary} (${extension.version}, ${there.from})`, commands: Object.fromEntries(Object.entries(extension.commands).map(([key, x]) => [key, { ...x, run: (c, args) => own(extension, () => x.run(contextOf(c, extension), args)) }])) };
}
