// Who we are in each server. Only `login` asks for it; it stays in the folder of the user of this computer, never in a project.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { Refusal } from './print.mjs';
import { askPerson, readAll } from './person.mjs';

const { env, platform } = process;
const home = os.homedir();
const folder = (windows, mac, other) => path.join(platform === 'win32' ? windows : platform === 'darwin' ? mac : other, 'penpot-cli');

export const settings = env.PENPOT_CLI_HOME || folder(env.APPDATA || path.join(home, 'AppData', 'Roaming'), path.join(home, 'Library', 'Application Support'), env.XDG_CONFIG_HOME || path.join(home, '.config'));
export const data = env.PENPOT_CLI_HOME || folder(env.LOCALAPPDATA || path.join(home, 'AppData', 'Local'), path.join(home, 'Library', 'Application Support'), env.XDG_STATE_HOME || path.join(home, '.local', 'state'));

const slug = url => url.replace(/^https?:\/\//, '').replace(/[^a-z0-9.]+/gi, '-').toLowerCase();
const fileOf = url => path.join(settings, `account-${slug(url)}.json`);
const current = path.join(settings, 'server');

export function normalUrl(text) {
  const url = new URL(/^https?:\/\//.test(text) ? text : `https://${text}`);
  return url.origin + url.pathname.replace(/\/+$/, '');
}

function save(account) {
  fs.mkdirSync(settings, { recursive: true, mode: 0o700 });
  fs.writeFileSync(fileOf(account.url), JSON.stringify(account, null, 1), { mode: 0o600 });
  fs.writeFileSync(current, account.url);
}

/** The server of this command: --server, PENPOT_CLI_SERVER or the last one of `login`. Where there is no person to say who they are, PENPOT_CLI_TOKEN or PENPOT_CLI_SESSION says it and nothing is kept in a file. */
export function account(server = env.PENPOT_CLI_SERVER) {
  if (server && (env.PENPOT_CLI_TOKEN || env.PENPOT_CLI_SESSION)) return { url: normalUrl(server), slug: slug(normalUrl(server)) };
  const url = server ? normalUrl(server) : fs.existsSync(current) ? fs.readFileSync(current, 'utf8').trim() : null;
  if (!url || !fs.existsSync(fileOf(url))) throw new Refusal(url ? `there is no account for ${url}: \`penpot-cli login ${url}\`` : 'there is no server yet: `penpot-cli login <server>`');
  return { url, slug: slug(url), file: fileOf(url) };
}

async function command(url, name, body, headers) {
  const answer = await fetch(`${url}/api/rpc/command/${name}`, { method: 'POST', headers: { 'content-type': 'application/json', accept: 'application/json', ...headers }, body: JSON.stringify(body), signal: AbortSignal.timeout(30_000) })
    .catch(error => { throw new Refusal(`${url} does not answer: ${error.cause?.code || error.message}`); });
  return { ok: answer.ok, status: answer.status, value: await answer.json().catch(() => null), cookies: answer.headers.getSetCookie() };
}

export async function login(server, { token, email }) {
  const url = normalUrl(server), person = process.stdin.isTTY;
  if (token) {
    const secret = person ? await askPerson('Access token: ', { hidden: true }) : (await readAll(process.stdin)).trim();
    const profile = await command(url, 'get-profile', {}, { authorization: `Token ${secret}` });
    if (!profile.ok || !profile.value?.email) throw new Refusal(`${url} does not know that token`);
    save({ url, token: secret });
    return { url, name: profile.value.fullname, note: 'with a token alone the program cannot see who has a file open, and it writes without looking. `login` with a password does' };
  }
  if (!person && !email) throw new Refusal('say who: `--email jane@example.com` with the password in the standard input, or `--token` with the token there');
  const who = email || await askPerson('Email: '), password = person ? await askPerson('Password: ', { hidden: true }) : (await readAll(process.stdin)).replace(/\r?\n$/, '');
  const answer = await command(url, 'login-with-password', { email: who, password });
  if (!answer.ok) throw new Refusal(`${url} does not accept that email and password (${answer.status})`);
  // The password is not kept: only the session, which Penpot renews while it is used and ends after some weeks.
  const session = answer.cookies.map(c => c.split(';')[0]).find(c => c.startsWith('auth-token='));
  if (!session) throw new Refusal(`${url} gave no session`);
  save({ url, session });
  return { url, name: answer.value?.fullname };
}

export function logout(server) {
  const { url, file } = account(server);
  fs.rmSync(file);
  fs.rmSync(path.join(data, 'cache', slug(url)), { recursive: true, force: true }); // the files downloaded with it
  if (fs.existsSync(current) && fs.readFileSync(current, 'utf8').trim() === url) fs.rmSync(current);
  return { url };
}
