// Who takes what the libraries have new: the program in Rust, or a page of Penpot in a process, as before there was one.
import path from 'node:path';
import { Refusal } from './print.mjs';

export const engines = ['rust', 'page'];
/** The option of the commands that take libraries. */
export const option = { engine: ['rust|page', 'who takes the libraries: `rust`, if it is not said, or `page`, the way of before, with a page of Penpot for each file. `PENPOT_CLI_ENGINE` says it for all the commands'] };

/** What the program in memory is told: `rust`, `page`, or the path of another program in Rust, that only the setting can say. */
export function engineOf(asked, setting = process.env.PENPOT_CLI_ENGINE) {
  if (asked !== undefined && !engines.includes(asked)) throw new Refusal(`--engine is ${engines.join(' or ')}, not "${asked}"`);
  const engine = asked ?? (setting || 'rust');
  return engines.includes(engine) ? engine : path.resolve(engine);
}
