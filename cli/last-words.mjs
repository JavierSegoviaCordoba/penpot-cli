// Why the program ended without an answer. It has no window, so what it writes when it dies goes to a file, and the command that waited for it reads it there.
import { randomUUID } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { reasonIn } from '../src/penpot_cli/reason.js';

const day = 24 * 60 * 60 * 1000;
/** A file for each start: several commands can start the program at the same time, and only one of them stays. */
export function lastWords(folder, id) {
  /** The files of this program, or of all of them, with the last one written first. One that goes meanwhile is not there. */
  const files = (all = false) => fs.readdirSync(folder).filter(name => name.endsWith('.log') && (all || name.startsWith(`${id}.`)))
    .flatMap(name => { const file = path.join(folder, name); try { return [{ file, at: fs.statSync(file).mtimeMs }]; } catch { return []; } }).sort((a, b) => b.at - a.at);
  return {
    /** A new file for a program that starts: the number to give to it. The old ones go; one that a program still has open cannot in Windows, and goes another day. */
    open() {
      fs.mkdirSync(folder, { recursive: true, mode: 0o700 });
      for (const { file, at } of files(true)) if (Date.now() - at > day) try { fs.rmSync(file, { force: true }); } catch { /* it is open */ }
      return fs.openSync(path.join(folder, `${id}.${randomUUID()}.log`), 'w', 0o600);
    },
    /** Why it ended after `since`, always in words. */
    why(since) {
      if (fs.existsSync(folder)) for (const { file, at } of files()) {
        if (at < since) continue;
        const reason = reasonIn(fs.readFileSync(file, 'utf8'), { total: os.totalmem(), free: os.freemem() });
        if (reason) return reason;
      }
      return 'it did not say why, so something outside may have ended it';
    },
  };
}
