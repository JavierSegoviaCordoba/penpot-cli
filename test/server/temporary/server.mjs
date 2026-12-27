// A Penpot in Docker with a name of its own, so that it never touches another one. Every call has a limit.
import { execFileSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import net from 'node:net';
import path from 'node:path';

const minutes = 60_000, file = path.join(import.meta.dirname, 'compose.yaml');
const freePort = () => new Promise((resolve, reject) => { const s = net.createServer().on('error', reject).listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => resolve(port)); }); });

export async function start(version) {
  const project = `penpot-cli-proof-${randomBytes(4).toString('hex')}`, port = await freePort(), url = `http://localhost:${port}`;
  const env = { ...process.env, PROOF_VERSION: version, PROOF_PORT: String(port), PROOF_KEY: randomBytes(48).toString('base64url') };
  const compose = (args, limit, stdio = 'inherit') => execFileSync('docker', ['compose', '--progress', 'quiet', '-p', project, '-f', file, ...args], { env, stdio: ['ignore', stdio, 'inherit'], encoding: 'utf8', timeout: limit });
  const end = () => { try { compose(['down', '--volumes', '--timeout', '5'], 2 * minutes); } catch (error) { console.error(`${project} is still there: ${error.message}`); process.exitCode = 1; } };

  console.log(`Penpot ${version}: ${url}`);
  try { compose(['up', '--detach', '--quiet-pull'], 10 * minutes); } catch (error) { end(); throw new Error(`Penpot ${version} did not start: ${error.message}`); }
  return {
    url, end,
    /** The first start makes the database. `stopped` says whether nobody waits for it any more. */
    async ready(stopped = () => false, limit = 5 * minutes) {
      for (const last = Date.now() + limit; Date.now() < last && !stopped(); await new Promise(resolve => setTimeout(resolve, 2000))) {
        const ended = compose(['ps', '--all', '--status', 'exited', '--services'], minutes / 2, 'pipe').trim();
        if (ended) throw new Error(`Penpot ${version} did not start: ${ended.replaceAll('\n', ', ')} ended`);
        if (await fetch(`${url}/readyz`, { signal: AbortSignal.timeout(5000) }).then(answer => answer.ok, () => false)) return;
      }
      if (!stopped()) throw new Error(`Penpot ${version} was not ready in ${limit / minutes} minutes`);
    },
    logs: () => { try { return compose(['logs', '--no-color', '--tail', '15', 'penpot-frontend', 'penpot-backend'], minutes / 2, 'pipe'); } catch (error) { return error.message; } },
  };
}
