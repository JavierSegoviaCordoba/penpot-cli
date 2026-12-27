// The server of the proofs, asked without the program: the project that they make in it, and the layers as they are there.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { account } from '../../cli/account.mjs';
import { json } from './program.mjs';

export const project = `${process.env.PENPOT_CLI_PROOF_NAME ?? 'penpot-cli proof'} ${Date.now()}`;
export const library = `${project}/Library`, screens = `${project}/Screens`, more = `${project}/More screens`;

export const saved = account(), who = saved.file ? JSON.parse(fs.readFileSync(saved.file, 'utf8')) : { token: process.env.PENPOT_CLI_TOKEN, session: process.env.PENPOT_CLI_SESSION };
const headers = { 'content-type': 'application/json', accept: 'application/json', ...(who.token ? { authorization: `Token ${who.token}` } : { cookie: who.session }) };
/** What the program has no command for, and what it is compared with: the server itself. */
export async function server(command, body) {
  const answer = await fetch(`${saved.url}/api/rpc/command/${command}`, { method: 'POST', headers, body: JSON.stringify(body) });
  if (!answer.ok) throw new Error(`${command}: ${answer.status} ${(await answer.text()).slice(0, 300)}`);
  return answer.status === 204 ? null : answer.json();
}

/** The id of each file that was asked for, by its name. */
export const ids = {};
/** The layers of a file, as the server has them now. */
export async function layers(file) {
  ids[file] ??= json(['files']).files.find(f => `${f.project}/${f.name}` === file).id;
  return Object.values((await server('get-file', { id: ids[file] })).data.pagesIndex).flatMap(p => Object.values(p.objects));
}
export const layer = async (file, name) => { const found = (await layers(file)).filter(l => l.name === name); assert.equal(found.length, 1, `${found.length} layers "${name}" in ${file}`); return found[0]; };
export const revisions = () => Promise.all([library, screens, more].map(async f => { await layers(f); return (await server('get-file', { id: ids[f] })).revn; }));

/** The files as the page of Penpot gets them in JSON, in a folder: files.json and one JSON for each. */
export async function download(files) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-design-')), rows = [];
  for (const file of files) {
    await layers(file);
    const answer = await fetch(`${saved.url}/api/rpc/command/get-file`, { method: 'POST', headers, body: JSON.stringify({ id: ids[file] }) });
    fs.writeFileSync(path.join(dir, `${ids[file]}.json`), await answer.text());
    rows.push({ id: ids[file], name: file.split('/').pop(), file: `${ids[file]}.json` });
  }
  fs.writeFileSync(path.join(dir, 'files.json'), JSON.stringify(rows));
  return dir;
}

/** Deletes the project of the proofs. */
export async function deleteProject() {
  for (const team of await server('get-teams', {})) for (const p of await server('get-projects', { 'team-id': team.id })) if (p.name === project) await server('delete-project', { id: p.id });
}
