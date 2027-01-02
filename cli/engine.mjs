// Who takes what the libraries have new: the program in Rust, or a page of Penpot in a process, as before there was one. The second one only when it is asked for.
import path from 'node:path';
import { Refusal } from './print.mjs';

export const engines = ['rust', 'page'];
/** The option of the commands that take libraries. */
export const option = { engine: ['rust|page', 'who takes the libraries: `rust`, if it is not said, or `page`, the way of before, slower, with a page of Penpot for each file. `PENPOT_CLI_ENGINE` says it for all the commands'] };

/** What the program in memory is told: `rust`, `page`, or the path of another program in Rust, that only the setting can say. */
export function engineOf(asked, setting = process.env.PENPOT_CLI_ENGINE) {
  if (asked !== undefined && !engines.includes(asked)) throw new Refusal(`--engine is ${engines.join(' or ')}, not "${asked}"`);
  const engine = asked ?? (setting || 'rust');
  return engines.includes(engine) ? engine : path.resolve(engine);
}

const issues = 'https://github.com/JavierSegoviaCordoba/penpot-cli/issues';
const plain = /^[\w./:@%+=,-]+$/;
const quoted = text => (plain.test(text) ? text : `"${text.replaceAll('"', '\\"')}"`);

/** The same command, for a page. */
export function byPage(args) {
  const kept = args.filter((x, i) => !(x === '--engine' || x.startsWith('--engine=') || args[i - 1] === '--engine'));
  return ['penpot-cli', ...kept.map(quoted), '--engine', 'page'].join(' ');
}

/** The last lines when the program in Rust could not do what it should, `lacks`: who mends it, and how it is done meanwhile. Nothing for any other error, that a page would have too. */
export function advice({ lacks }, args = process.argv.slice(2)) {
  if (!lacks) return [];
  const mend = lacks === 'build' ? 'The Rust engine has to be built. In the folder of penpot-cli: npm run build:native' : `The Rust engine has to learn this. Report it: ${issues}`;
  return [mend, `Meanwhile, the slow way does it: ${byPage(args)}`];
}

/** The same in the error, for who only reads that. */
export const advised = r => (r.lacks ? { ...r, error: [r.error, ...advice(r)].join('\n') } : r);
