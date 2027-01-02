// What the command line does with the programs in Rust alone.
import { engineOf } from '../engine.mjs';
import { names } from '../names.mjs';
import { filesNamed } from './names.mjs';
import { server } from './server.mjs';
import { undo } from './undo.mjs';
import { update } from './update.mjs';

/** Whether `update` and `undo` need nothing of the program in memory. To look at it twice is its work, with the engine of Penpot. */
export const isAlone = c => engineOf(c.engine) !== 'page' && !c['double-check'];

/** `file`: as a person says it, or nothing for all of them. */
export async function take(c, file) {
  const asked = server(c.account);
  const { file: idOf } = names(filesNamed(asked)), id = file && await idOf(file), from = file && c.from && await idOf(c.from);
  return update({ file: id, from, project: c.project, dry: c.dry, allow: c.allow, independent: c.independent }, { account: c.account, engine: engineOf(c.engine), server: asked });
}

/** `marks`: see `undo`. */
export const putBack = (c, job, marks) => undo({ job, dry: c.dry, marks }, { account: c.account, engine: engineOf(c.engine) });
