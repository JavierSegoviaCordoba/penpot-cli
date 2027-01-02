// The program stays in memory between commands: files, fonts and the renderer are ready, so a change takes tenths of a second.
// It is started by the first command and ends by itself after an hour without work, or five minutes when it reads a folder. One for each server and for
// each folder with a design.
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { data } from './account.mjs';
import { engineOf } from './engine.mjs';
import { fullSpeed, lines } from './full-speed.mjs';
import { lastWords } from './last-words.mjs';
import { Refusal } from './print.mjs';

const ours = path.join(import.meta.dirname, '..', 'build', 'program');
/** How long is waited, in ms: for `stop`, that never cuts a write, and for a page that is asked who it is. */
export const limits = { start: 120_000, stop: 120_000, answer: 30_000 };
const wait = ms => new Promise(resolve => setTimeout(resolve, ms));

/** The version of this program, and the one of Penpot whose code it was built with. */
export const versions = (built = ours) => ({
  version: JSON.parse(fs.readFileSync(path.join(import.meta.dirname, '..', 'package.json'), 'utf8')).version,
  penpot: JSON.parse(fs.readFileSync(path.join(built, 'penpot.json'), 'utf8')).version,
});

/** The program went away without an answer. */
class Ended extends Error {}

/** `engine`: what `--engine` says. `design`: a folder with files that were downloaded before. That program knows no server nor account. `built`: where the program is; the tests have another one. */
export function program({ design, engine: asked, built = ours, ...account }) {
  // Another build is another program: the one of before ends by itself. So are the rules of another design: they are not of the one that began first.
  const rules = process.env.PENPOT_CLI_RULES && path.resolve(process.env.PENPOT_CLI_RULES);
  // And so is one that takes the libraries in another way.
  const engine = engineOf(asked);
  const code = path.join(built, 'program.js'), at = fs.existsSync(code) ? fs.statSync(code).mtimeMs : 0;
  const id = createHash('sha256').update([data, design ?? account.url, built, at, process.env.PENPOT_CLI_TOKEN, process.env.PENPOT_CLI_SESSION, ...(rules ? [rules] : []), `engine ${engine}`].join(' ')).digest('hex').slice(0, 16);
  const folder = path.join(os.tmpdir(), `penpot-cli-${os.userInfo().uid}`);
  const words = lastWords(folder, id);
  const pipe = process.platform === 'win32' ? `\\\\.\\pipe\\penpot-cli-${id}` : path.join(folder, `${id}.sock`);
  const connect = () => new Promise((resolve, reject) => { const socket = net.connect(pipe); socket.once('connect', () => resolve(socket)); socket.once('error', reject); });

  async function start() {
    try { return await connect(); } catch { /* it is not running */ }
    if (!fs.existsSync(path.join(built, 'program.js'))) throw new Refusal('the program is not built: `npm install` and `npm run build`');
    if (process.platform !== 'win32') { fs.mkdirSync(folder, { recursive: true, mode: 0o700 }); fs.rmSync(pipe, { force: true }); }
    const env = { ...process.env, PENPOT_CLI_PIPE: pipe, PENPOT_CLI_RENDERER: path.join(built, 'renderer'), PENPOT_CLI_MEMORY: path.join(data, 'memory.json'), PENPOT_CLI_FULL_SPEED: lines('PID'), ...(rules && { PENPOT_CLI_RULES: rules }), PENPOT_CLI_ENGINE: engine };
    for (const name of ['PENPOT_CLI_DESIGN', 'PENPOT_CLI_ACCOUNT', 'PENPOT_CLI_CACHE', ...(design ? ['PENPOT_CLI_SERVER', 'PENPOT_CLI_TOKEN', 'PENPOT_CLI_SESSION'] : [])]) delete env[name];
    if (design) Object.assign(env, { PENPOT_CLI_DESIGN: design, PENPOT_CLI_HISTORY: path.join(data, 'history', 'folders'), PENPOT_CLI_IDLE: process.env.PENPOT_CLI_IDLE || '5' });
    else Object.assign(env, { PENPOT_CLI_SERVER: account.url, ...(account.file && { PENPOT_CLI_ACCOUNT: account.file }), PENPOT_CLI_HISTORY: path.join(data, 'history', account.slug), PENPOT_CLI_CACHE: path.join(data, 'cache', account.slug) });
    // A ceiling, not what it takes: a file can have some GB in memory, and its libraries too.
    const log = words.open();
    const running = spawn(process.execPath, ['--max-old-space-size=16384', path.join(built, 'program.js')], { cwd: os.tmpdir(), detached: true, stdio: ['ignore', 'ignore', log], windowsHide: true, env });
    fs.closeSync(log);
    running.unref();
    fullSpeed(running.pid);
    // One that ended may have left its place to another that started at the same time, so that one is asked for a while too.
    let ended;
    running.once('exit', () => { ended = Date.now(); });
    for (const since = Date.now(); Date.now() - since < limits.start && !(Date.now() - ended > 3000);) { await wait(100); try { return await connect(); } catch { /* not yet */ } }
    if (ended) throw new Error(`the program did not start: ${words.why(0)}`);
    running.kill();
    throw new Error(`the program did not start in ${limits.start / 1000} s and was stopped: this computer may have too much work now`);
  }

  async function send(request) {
    const socket = await start();
    socket.setEncoding('utf8');
    socket.write(JSON.stringify(request) + '\n');
    return new Promise((resolve, reject) => {
      let text = '';
      const ended = () => reject(new Ended('the program ended'));
      socket.on('data', chunk => {
        text += chunk;
        for (let end = text.indexOf('\n'); end >= 0; end = text.indexOf('\n')) {
          const said = JSON.parse(text.slice(0, end));
          text = text.slice(end + 1);
          // What it does meanwhile goes to the error output: the other one is the answer.
          if (typeof said.progress === 'string') console.error(`... ${said.progress}`); else { socket.end(); resolve(said); return; }
        }
      });
      socket.on('close', ended);
      socket.on('error', ended);
    });
  }

  return {
    /** When it ends without an answer it is started again: it puts back what was cut, and says how this command ended. Why it ended is in its last words. */
    async ask(request) {
      const asked = Date.now(), name = `${process.pid}-${asked}`;
      try { return await send({ ...request, ask: name }); } catch (error) { if (!(error instanceof Ended)) throw error; delete process.env.PENPOT_CLI_TEST; }
      const why = words.why(asked);
      for (let i = 0; ; i += 1) {
        await wait(200 * (i + 1));
        try { const said = await send({ cmd: 'after-crash', ask: name }); return said.error ? { ...said, error: `${said.error}: ${why}` } : said; } catch (error) {
          if (i === 5) return { state: 'NOT KNOWN', error: `the program does not stay up (${error.message}: ${why}); run it again and \`history\` says how the last writes ended` };
        }
      }
    },
    async stop() {
      try { const socket = await connect(); socket.write('stop\n'); const ended = await new Promise(resolve => { const limit = setTimeout(() => resolve(false), limits.stop); socket.on('close', () => { clearTimeout(limit); resolve(true); }); }); socket.destroy(); if (!ended) throw new Refusal(`the program has not ended in ${limits.stop / 1000} s: it is writing, or waits for the server. Look at it with \`history\``); return true; } catch (error) { if (error instanceof Refusal) throw error; return false; }
    },
    /** Built with the code of one version of Penpot: with another one it does not write. */
    async sameVersion() {
      const { penpot: version } = versions(built);
      const page = await (await fetch(`${account.url}/`, { signal: AbortSignal.timeout(limits.answer) }).catch(error => { throw new Refusal(`${account.url} does not answer: ${error.cause?.code || error.message}`); })).text(), there = /penpotVersion = "([^"]+)"/.exec(page)?.[1];
      if (there !== version) throw new Refusal(`${account.url} is Penpot ${there ?? 'of a version that it does not say'} and this program is made for ${version}: it only reads there`);
    },
  };
}
