// What goes out to the network. Every call has a limit: it ends, or it fails with its reason.
import { execFileSync } from 'node:child_process';

const minutes = 60_000;

/** Git, with no question to anybody. A transfer that stops for half a minute is an error of git itself; `limit` is for the rest. */
export function git(args, { limit = 5 * minutes } = {}) {
  const calm = ['-c', 'http.lowSpeedLimit=1000', '-c', 'http.lowSpeedTime=30'];
  try {
    return execFileSync('git', [...calm, ...args], { stdio: ['ignore', 'pipe', 'inherit'], encoding: 'utf8', maxBuffer: 1 << 28, timeout: limit, env: { ...process.env, GIT_TERMINAL_PROMPT: '0' } });
  } catch (error) {
    if (error.code === 'ETIMEDOUT') throw new Error(`git ${args.find(a => /^[a-z][a-z-]+$/.test(a))} did not end in ${limit / 1000} s`);
    throw error;
  }
}

/** One request and its whole answer: { ok, status, bytes }. */
export async function ask(url, { headers, limit = minutes / 2 } = {}) {
  try {
    const answer = await fetch(url, { headers, signal: AbortSignal.timeout(limit) });
    return { ok: answer.ok, status: answer.status, bytes: Buffer.from(await answer.arrayBuffer()) };
  } catch (error) {
    throw new Error(`${new URL(url).host} ${error.name === 'TimeoutError' ? `did not answer in ${limit / 1000} s` : `cannot be reached: ${error.cause?.message ?? error.message}`}`);
  }
}
