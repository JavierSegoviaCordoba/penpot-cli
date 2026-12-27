// Runs one check of a workflow with a limit and keeps how it ended, for summary.mjs. It ends as the check does.
//
//   node scripts/ci/step.mjs <name> <minutes> [--answer] -- <command...>
//
// `--answer`: exit code 5 is an answer to read, as the one of `npm run changes`, and not a fault.
import { spawn } from 'node:child_process';
import { keep } from './results.mjs';

const at = process.argv.indexOf('--'), [name, minutes, ...options] = process.argv.slice(2, at), [command, ...args] = process.argv.slice(at + 1);
const start = Date.now(), windows = process.platform === 'win32';
let log = '', late = false;
const result = state => ({ name, state, seconds: Math.round((Date.now() - start) / 1000), minutes: Number(minutes), log });

keep(result('running')); // what is read when somebody stops this process
const child = spawn(command, args, { stdio: ['ignore', 'pipe', 'pipe'], detached: !windows, env: { ...process.env, npm_config_update_notifier: 'false' } });
for (const [from, to] of [[child.stdout, process.stdout], [child.stderr, process.stderr]]) from.setEncoding('utf8').on('data', text => { log += text; to.write(text); });

/** The command and all that it started. */
function stop(signal) {
  try { if (windows) child.kill(signal); else process.kill(-child.pid, signal); } catch { /* it had ended */ }
}
const limit = setTimeout(() => { late = true; stop('SIGTERM'); setTimeout(() => stop('SIGKILL'), 20_000).unref(); }, minutes * 60_000);

function end(code) {
  clearTimeout(limit);
  const state = late ? 'late' : code === 0 ? 'right' : code === 5 && options.includes('--answer') ? 'answer' : 'wrong';
  keep(result(state));
  if (late) console.error(`${name} did not end in ${minutes} minutes`);
  process.exitCode = state === 'right' || state === 'answer' ? 0 : 1;
  setTimeout(() => process.exit(), 500); // a process that the command left alive keeps its output open
}
child.on('error', error => { log += error.message; end(1); });
// `exit` and not `close`, for the same reason; the second is for what is still on its way.
child.on('exit', code => setTimeout(end, 1000, code));
