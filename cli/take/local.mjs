// The files of a command on the disk: as the server has them, and as they would be.
import fs from 'node:fs';
import path from 'node:path';
import { each } from './each.mjs';

/** Somebody has a file open, or it cannot be read: nothing was done. */
export class Stopped extends Error {
  constructor({ why, ended, state = 'NOTHING WRITTEN', problems }) { super(why ?? ended); this.state = state; this.problems = problems; }
}

export function localFiles({ programs, server, folder }) {
  const before = new Map(), after = new Map(), gone = new Set(), teams = new Map(), named = new Map(), read = new Map();
  const whole = name => path.join(folder, name).replaceAll('\\', '/');
  return {
    whole, before, gone,
    /** Brings the ones that are not here. `free`: {id: name} of the ones that will be written, so that nobody has them open. */
    async bring(ids, free = {}) {
      const files = [...new Set(ids)].filter(id => !before.has(id) && !gone.has(id));
      if (!files.length && !Object.keys(free).length) return;
      const answer = await programs.save('download', { files, to: folder, free });
      if (!answer.files) throw new Stopped(answer);
      for (const x of answer.files) { before.set(x.id, x.path.replaceAll('\\', '/')); teams.set(x.id, x['team-id']); named.set(x.id, x.name); read.set(x.id, { revn: x.revn, project: x['project-id'] }); }
      for (const id of answer.missing ?? []) gone.add(id);
    },
    now: id => after.get(id) ?? before.get(id),
    /** It changed in this command: from now on the others use this one. */
    put: (id, file) => after.set(id, file),
    changed: id => after.has(id),
    size: id => fs.statSync(before.get(id)).size,
    name: id => named.get(id),
    /** The number of the file that was brought, and its project. */
    readAs: id => read.get(id),
    /** The fonts of the team of each file: one list for all the files of a team. */
    async teamFonts(ids) {
      const asked = new Map();
      await each(ids.filter(id => !asked.has(teams.get(id)) && asked.set(teams.get(id))), async id => asked.set(teams.get(id), await server.fonts(id)));
      return id => ({ team: teams.get(id), variants: asked.get(teams.get(id)) });
    },
  };
}
