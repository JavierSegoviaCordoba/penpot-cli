// An invented person in a temporary Penpot, and a `login` that is not the one of the user of this computer.
import { execFileSync, spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const cli = path.join(import.meta.dirname, '..', '..', '..', 'cli', 'main.mjs');

async function ask(url, command, body) {
  const answer = await fetch(`${url}/api/rpc/command/${command}`, { method: 'POST', headers: { 'content-type': 'application/json', accept: 'application/json' }, body: JSON.stringify(body), signal: AbortSignal.timeout(30_000) });
  if (!answer.ok) throw new Error(`${command}: ${answer.status} ${(await answer.text()).slice(0, 300)}`);
  return answer.json();
}

/** { env, forget }: what the program needs to be that person, and how to leave nothing of them here. */
export async function account(url) {
  const email = 'jane@example.com', password = `Aa1!${randomBytes(18).toString('base64url')}`; // Penpot asks for one of each kind
  const { token } = await ask(url, 'prepare-register-profile', { fullname: 'Jane Doe', email, password });
  await ask(url, 'register-profile', { token });
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-proof-'));
  const env = { PENPOT_CLI_HOME: home, PENPOT_CLI_SERVER: '', PENPOT_CLI_TOKEN: '', PENPOT_CLI_SESSION: '' };
  // The program stays in memory when the proofs are stopped in the middle
  const forget = () => { spawnSync(process.execPath, [cli, 'stop'], { env: { ...process.env, ...env }, timeout: 30_000 }); fs.rmSync(home, { recursive: true, force: true }); };
  try {
    execFileSync(process.execPath, [cli, 'login', url, '--email', email], { input: password, stdio: ['pipe', 'inherit', 'inherit'], env: { ...process.env, ...env }, timeout: 60_000 });
  } catch (error) { forget(); throw error; }
  return { env, forget };
}
