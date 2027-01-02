// Every file that changes, a library before the files that use it: what these take is the library as it would be.
import { behind, groups, ready } from './plan.mjs';
import { work } from './working.mjs';

/** How each file ended, by its id. `targets`: the ones that were asked for. A file that uses a library that changes comes too, as both are one thing. */
export async function workOut(targets, { links, users }, tools) {
  const { local, records, known, from, dry, say } = tools, ends = new Map(), name = id => known.get(id)?.name ?? id;
  const named = ids => Object.fromEntries(ids.map(id => [id, name(id)]));
  const uses = id => links.get(id).map(x => x.id), changedIn = id => links.get(id).filter(x => !x.isIndirect && local.changed(x.id)).map(x => x.id);
  await local.bring(targets.flatMap(id => [id, ...uses(id)]), dry ? {} : named(targets));
  let number = 0;
  for (let todo = [...links.keys()]; todo.length;) {
    const level = ready(todo, links);
    if (!level.length) return new Map(targets.map(id => [id, { state: 'bad', why: `${todo.map(x => `"${name(x)}"`).join(' and ')} change each other without end`, seconds: 0, engine: { name: 'rust', lacks: 'learn' } }]));
    todo = todo.filter(id => !level.includes(id));
    const lost = id => uses(id).find(x => ends.get(x) && ends.get(x).state !== 'good');
    for (const id of level) if (targets.includes(id) && lost(id)) ends.set(id, { state: 'waits', why: `it needs "${name(lost(id))}", a library of it`, needs: lost(id) });
    const now = level.filter(id => !ends.has(id) && (targets.includes(id) || changedIn(id).length));
    if (!now.length) continue;
    const others = now.filter(id => !targets.includes(id));
    await local.bring(now.flatMap(id => [id, ...uses(id)]), dry ? {} : named(others));
    const fonts = await local.teamFonts(now);
    const files = now.filter(id => local.before.has(id)).map(id => {
      const late = new Set(from?.file === id ? [from.library] : [...behind(id, links.get(id), records), ...changedIn(id)]), its = uses(id).filter(x => !local.gone.has(x)), { team, variants } = fonts(id);
      return { id, libraries: its.filter(x => late.has(x)), others: its.filter(x => !late.has(x)), team, variants, isUsed: users.get(id).length > 0, fonts: new Set() };
    });
    for (const group of groups(files.sort((a, b) => local.size(b.id) - local.size(a.id)))) {
      say(`taking the libraries in ${group.map(x => `"${name(x.id)}"`).join(', ')}`);
      const of = await work(group, { ...tools, variants: group[0].variants }, number += 1);
      for (const x of group) {
        const end = of.get(x.id);
        ends.set(x.id, { ...end, taken: x.libraries, own: !targets.includes(x.id) });
        if (end.state === 'good' && end.did.changes && x.isUsed) local.put(x.id, local.whole(`${x.id}.after.transit`));
      }
    }
  }
  return ends;
}

/** What is left out with the files that fail: the ones that use them, and a library whose change does not fit in a file that nobody asked for. */
export function leaveOut(ends, { users, links }, name) {
  for (let more = true; more;) {
    more = false;
    for (const [id, end] of ends) {
      if (end.state !== 'good') continue;
      const library = links.get(id).find(x => ends.get(x.id) && ends.get(x.id).state !== 'good'), user = end.did.changes && users.get(id).find(x => ends.get(x)?.own && ends.get(x).state !== 'good');
      const other = library?.id ?? user;
      if (other) { ends.set(id, { ...end, state: 'waits', why: library ? `it needs "${name(other)}", a library of it` : `"${name(other)}" cannot take its change` }); more = true; }
    }
  }
  return ends;
}
