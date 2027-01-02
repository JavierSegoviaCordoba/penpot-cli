// Which libraries each file takes, and in what order: a library before the files that use it. Nothing is asked here.
import os from 'node:os';

const goneBack = (records, id, date) => records.some(x => x.state === 'SAVED' && (x.undoes || x.restored) && x.files?.some(f => f.id === id) && Date.parse(x.at) > date);

/** The libraries that changed after the file took them. Penpot keeps that date and it does not go back: when an undo or a restore put the file back later, all of it is to take. */
export function behind(id, links, records) {
  const isNew = x => { const taken = x.syncedAt ? Date.parse(x.syncedAt) : 0; return Date.parse(x.modifiedAt) > taken || goneBack(records, id, taken); };
  return links.filter(x => !x.isIndirect && isNew(x)).map(x => x.id);
}

/** The ones that no other of them has to wait for. Without any, they change each other without end. */
export function ready(todo, links) {
  return todo.filter(id => !links.get(id).some(x => x.id !== id && todo.includes(x.id)));
}

/** The files that are done with the same job: the same libraries to take, the same other ones and the same fonts. */
export function groups(files) {
  const all = new Map();
  for (const x of files) {
    const key = JSON.stringify([x.libraries, [...x.others].sort(), x.team]);
    all.set(key, [...(all.get(key) ?? []), x]);
  }
  return [...all.values()];
}

const mb = 1e6;
/** The most that all of this takes at the same time, in MB: what is asked of it is to stay under 1 GB, with this command and the save. */
const most = 920;
/** How many files are done at once, and in how many MB. `libraries`: their bytes; they are read once, and take twice as much. `free`: the memory that nobody uses. */
export function together(libraries, free = os.freemem()) {
  const room = Math.min(most, free / mb * 0.7) - 2 * libraries.reduce((a, b) => a + b, 0) / mb;
  return { atOnce: 4, room: Math.max(0, Math.round(room)) };
}
