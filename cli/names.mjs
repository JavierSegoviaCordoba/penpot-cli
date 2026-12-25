// Files and layers by the name that a person sees. If a name can be several things a person chooses; a script gets the list and nothing is done.
import { askPerson, isPerson } from './person.mjs';
import { Refusal } from './print.mjs';

const id = /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/;

async function choose(what, name, list, label) {
  if (list.length === 1) return list[0];
  if (!list.length) throw new Refusal(`there is no ${what} "${name}"`);
  const lines = list.map((x, i) => `  ${String(i + 1).padStart(2)}  ${label(x)}  ${x.id}`);
  if (!isPerson()) throw new Refusal(`"${name}" can be ${list.length} ${what}s; say which one, by its whole name or its id`, lines);
  console.error(`"${name}" can be:\n${lines.join('\n')}`);
  const chosen = list[Number(await askPerson('Which one? ')) - 1];
  if (!chosen) throw new Refusal('none was chosen');
  return chosen;
}

export const names = ask => {
  const known = new Map();
  /** "File", "Project/File", "Team/Project/File", an id, or the address of the file in the browser. */
  async function file(name) {
    const inAddress = /[?&]file-id=([0-9a-f-]{36})/.exec(name)?.[1];
    if (inAddress || id.test(name)) return inAddress || name;
    if (!known.has(name)) {
      const { files, error } = await ask({ cmd: 'files', name });
      if (error) throw new Refusal(error);
      known.set(name, (await choose('file', name, files, f => `${f.team}/${f.project}/${f.name}`)).id);
    }
    return known.get(name);
  }
  /** A name, the end of the way to it ("Board > Row > Label"), or an id. */
  async function layer(fileId, name, page) {
    if (id.test(name)) return name;
    const { layers, error } = await ask({ cmd: 'layers', file: fileId, name, page });
    if (error) throw new Refusal(error);
    return (await choose('layer', name, layers, l => l.path)).id;
  }
  return { file, layer };
};
