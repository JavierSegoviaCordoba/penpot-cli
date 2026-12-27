// All that is compared between two versions of Penpot, in sections: [{ id, title, todo, found }]. It reads folders and writes nothing.
import { byHand, copied } from './originals.mjs';
import { libraries } from './libraries.mjs';
import { newPackages, standIns } from './packages.mjs';
import { functions } from './renderer.mjs';
import { server } from './server.mjs';
import { used } from './used.mjs';

/** The same finding for several files of ours is one. */
function together(found) {
  const all = new Map();
  for (const x of found) {
    const key = [x.kind, x.name, x.file].join(' '), ours = new Set([...(all.get(key)?.ours.split(', ') ?? []), x.ours].filter(Boolean));
    all.set(key, { ...x, ours: [...ours].join(', ') });
  }
  return [...all.values()].map(({ ours, ...x }) => (ours ? { ...x, ours } : x));
}

/**
 * `before` and `after`: see tree.mjs. `ours`: { pieces, adapted, sources: [[file, text]], edn, npm, git, modules }. `image`: what renderer.mjs says of the
 * image, or nothing when the version is the pinned one.
 */
export const look = (before, after, ours, image = []) => [
  { id: 'copied', title: 'Copied as they are', todo: 'the build takes a changed one by itself; a name that is not there is mended in scripts/penpot/pieces.mjs', found: copied(before, after, ours.pieces) },
  { id: 'by-hand', title: 'Done by hand here', todo: 'read what changed there and do it in our file; the list is scripts/penpot/adapted.mjs', found: byHand(before, after, ours.adapted) },
  { id: 'used', title: 'Called by name from src/', todo: 'look at how it is called here', found: used(before, after, ours.sources) },
  { id: 'server', title: 'Commands of the server', todo: 'look at what is sent and what is read of the answer', found: together(server(before, after, ours.sources)) },
  { id: 'renderer', title: 'Renderer', todo: 'the layer goes to scripts/penpot/pins.mjs; look at each function where it is called', found: [...image, ...together(functions(before, after, ours.sources))] },
  { id: 'libraries', title: 'Libraries', todo: 'write the version of Penpot, so that its code runs here as it runs there', found: [...libraries(before, after, ours), ...newPackages(before, after, new Set(Object.keys(JSON.parse(ours.npm).dependencies)))] },
  { id: 'stand-ins', title: 'Stand-ins', todo: 'a name that is missing there is undefined and says nothing until it is called', found: standIns(after, ours.modules) },
];
