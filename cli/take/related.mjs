// What a file has to do with the others: the libraries that it uses, and the files that use it.
import { each } from './each.mjs';

/** The links of `targets`, and of every file that could get a change of them, also through others: {links: id -> its libraries, users: id -> the files that use it}. */
export async function related(targets, known, server) {
  const links = new Map(), users = new Map();
  for (let todo = [...targets]; todo.length;) {
    const rows = await each(todo, async id => {
      const [its, using] = await Promise.all([server.links(id), known.get(id)?.isShared ? server.users(id) : []]);
      return { id, its, using: using.filter(x => x !== id && known.has(x)) };
    });
    for (const { id, its, using } of rows) { links.set(id, its.filter(x => x.id !== id)); users.set(id, using); }
    todo = [...new Set(rows.flatMap(x => x.using))].filter(id => !links.has(id));
  }
  return { links, users };
}
