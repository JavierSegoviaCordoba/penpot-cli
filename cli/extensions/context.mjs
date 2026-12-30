// What an extension can use. It reads with the page of Penpot and writes with the operations of `do`: so a write of an extension is also all or nothing,
// it is read back, and `undo` puts it back.
import { writeOutcome } from '../format/write.mjs';
import { Refusal, exits, say, state, table } from '../print.mjs';
import { guarded } from './data.mjs';


/** `c`: what every command has. `extension`: the one that asks. */
export function contextOf(c, extension) {
  /** JavaScript inside the page, that only reads: what it returns, as JSON. */
  async function page(file, code) {
    const r = await c.ask({ cmd: 'script', file, code, dry: true, allow: [] });
    if (r.error) throw new Refusal(r.error);
    return r.returned;
  }
  const context = {
    options: c, dry: Boolean(c.dry), json: Boolean(c.json), say, table, page,
    /** With `--json`, what the command gives to a program; without it, nothing. What was said with `say` is in the answer only if there is no other. */
    answer(value) { if (c.json) c.answer({ type: 'answered', value }); },
    refuse(message, lines) { throw new Refusal(message, lines); },
    /** "Project/File", an id or an address: its id. */
    file: name => c.names.file(name),
    /** A name, the end of the way to it, or an id: its id. */
    layer: (file, name) => c.names.layer(file, name, c.page),
    /** What `read` of the extension gives of a file. */
    read: file => extension.read({ file, page: code => page(file, code) }),
    /** The operations of docs/operations.md as one write. Returns the exit code. */
    async write(file, ops) {
      if (!ops.length) { if (c.json) c.answer(writeOutcome({ state: 'NOTHING TO CHANGE' })); else say('NOTHING TO CHANGE: it is already so'); return 0; }
      const r = await c.ask({ cmd: 'ops', file, ops: guarded([extension], ops), dry: c.dry, allow: c.allow ?? [] });
      if (c.json) { c.answer(writeOutcome(r)); return r.error ? exits[r.state] || 4 : r.problems?.length ? 2 : 0; }
      return state(r);
    },
  };
  return context;
}
