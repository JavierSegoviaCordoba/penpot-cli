// The proofs of proof.mjs against a Penpot that lives only while they run: `npm run test:temporary`. It needs Docker. It has the version of
// scripts/penpot/pins.mjs, an address that only this computer sees and an invented account, and it goes away at the end, however they end.
import { spawn } from 'node:child_process';
import path from 'node:path';
import { penpot } from '../../scripts/penpot/pins.mjs';
import { account } from './temporary/account.mjs';
import { start } from './temporary/server.mjs';

const server = await start(penpot.version);
let proof, signal;
const stop = name => { signal = name; if (proof) proof.kill(name); };
for (const name of ['SIGINT', 'SIGTERM']) process.on(name, stop);

try {
  await server.ready(() => signal);
  if (signal) throw new Error(`stopped by ${signal}`);
  const { env, forget } = await account(server.url);
  try {
    proof = spawn(process.execPath, [path.join(import.meta.dirname, 'proof.mjs')], { stdio: 'inherit', env: { ...process.env, ...env } });
    process.exitCode = await new Promise((resolve, reject) => { proof.on('error', reject); proof.on('exit', code => resolve(code ?? 1)); });
  } finally { forget(); }
} catch (error) {
  if (!signal) console.error(server.logs());
  console.error(error.message); // the last one: a summary has the end of the log
  process.exitCode = 1;
} finally { server.end(); }
