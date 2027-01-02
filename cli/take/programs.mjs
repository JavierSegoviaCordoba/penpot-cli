// The programs in Rust: who takes the libraries (native/update) and who brings and saves files (native/save). One runs after another, each one only for its work, so
// that their memory is never added.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { data } from '../account.mjs';
import { checkMemory } from './memory.mjs';
import { versions } from '../program.mjs';

const ours = path.join(import.meta.dirname, '..', '..', 'build', 'native');
const ending = process.platform === 'win32' ? '.exe' : '';
/** The form of the jobs and of the answers that is known here. */
const protocol = 1;
const secrets = ['PENPOT_CLI_ACCOUNT', 'PENPOT_CLI_TOKEN', 'PENPOT_CLI_SESSION'];
/** The last words of a program that failed, without the whole of a long one. */
const lastOf = text => text.trim().split('\n').slice(-8).join('\n').slice(-2000);

/** The program does not do what it should: `lacks` is `build`, it has to be built, or `learn`. */
export class Lacking extends Error {
  constructor(message, lacks) { super(message); this.lacks = lacks; }
}

/** `onLine`: each line of its output as it comes. `alone`: it is not cut with the command that started it. */
function run(file, args, { env, input = '', onLine = () => {}, alone = false }) {
  return new Promise((resolve, reject) => {
    const child = spawn(file, args, { env, windowsHide: true, detached: alone, stdio: ['pipe', 'pipe', 'pipe'] });
    let rest = '', errors = '';
    child.stdout.setEncoding('utf8').on('data', chunk => { const lines = (rest + chunk).split('\n'); rest = lines.pop(); lines.forEach(onLine); });
    child.stderr.setEncoding('utf8').on('data', chunk => { errors = (errors + chunk).slice(-20_000); });
    child.stdin.on('error', () => { /* it ended before it read all: its end says why */ });
    child.stdin.end(input);
    child.on('error', reject);
    child.on('close', (code, signal) => { if (rest) onLine(rest); resolve({ code, errors: lastOf(errors) || `it ended with ${signal ?? code}` }); });
  });
}

/** `engine`: `rust`, or the path of another program that takes the libraries. `folder`: where they are. */
export function programs({ account, engine = 'rust', folder = ours, say }) {
  const update = engine === 'rust' ? path.join(folder, `penpot-update${ending}`) : engine, save = path.join(folder, `penpot-save${ending}`);
  const history = path.join(data, 'history', account.slug), cache = path.join(data, 'cache', account.slug);
  // Only who talks to the server knows who we are.
  const open = Object.fromEntries(Object.entries(process.env).filter(([name]) => !secrets.includes(name)));
  const known = { ...process.env, PENPOT_CLI_SERVER: account.url, PENPOT_CLI_HISTORY: history, PENPOT_CLI_CACHE: cache };
  if (account.file) known.PENPOT_CLI_ACCOUNT = account.file; else delete known.PENPOT_CLI_ACCOUNT;

  async function version(file) {
    if (!fs.existsSync(file)) return 'it is not there';
    const lines = [], { code } = await run(file, ['--version'], { env: open, onLine: line => lines.push(line) });
    let said;
    try { said = JSON.parse(lines[0]); } catch { /* it is another program */ }
    if (code || !said) return 'it does not say its version';
    if (said.protocol !== protocol) return `it is another build: it talks in the form ${said.protocol} and here it is ${protocol}`;
    return said.penpot && said.penpot !== versions().penpot ? `it is for Penpot ${said.penpot} and this program for ${versions().penpot}` : undefined;
  }

  return {
    history, cache, renderer: path.join(ours, 'renderer'),
    /** Fails when one of them cannot be used. */
    async check() {
      for (const file of [update, save]) {
        const why = await version(file);
        if (why) throw new Lacking(`the program in Rust cannot be used, ${file}: ${why}`, 'build');
      }
    },
    /** What a job of `penpot-update` needs. */
    async needs(job) {
      const lines = [], { code, errors } = await run(update, ['--needs', job], { env: open, onLine: line => lines.push(line) });
      if (code) { checkMemory(errors); throw new Lacking(errors, 'learn'); }
      return JSON.parse(lines[0]);
    },
    /** 1 is that it refused some file, and its answer says which ones. */
    async update(job) {
      const { code, errors } = await run(update, [job], { env: open });
      if (code !== 0 && code !== 1) checkMemory(errors);
      if (code !== 0 && code !== 1) throw new Lacking(`the program in Rust failed: ${errors}`, 'learn');
    },
    /** A command of `penpot-save`: its answer, or `{ ended }` with its last words when there is none. Once it writes, it is never cut in the middle by who stops this command. */
    async save(command, job) {
      let answer;
      const onLine = line => { let said; try { said = JSON.parse(line); } catch { return; } if (typeof said.step === 'string') say(said.step); else answer = said; };
      const { errors } = await run(save, [command, '-'], { env: known, input: JSON.stringify(job), onLine, alone: command !== 'download' });
      return answer ?? { ended: errors };
    },
  };
}
