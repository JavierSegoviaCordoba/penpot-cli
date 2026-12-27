// Where an extension comes from: the address that is pasted in Penpot to install its plugin, a folder, or the file itself.
import fs from 'node:fs';
import path from 'node:path';
import { Refusal } from '../print.mjs';

/** The file of the extension, always beside the `manifest.json` of its plugin. */
export const fileName = 'penpot-cli.js';
const isHere = url => ['localhost', '127.0.0.1', '[::1]'].includes(url.hostname);

async function download(address) {
  const url = new URL(address);
  if (url.protocol !== 'https:' && !isHere(url)) throw new Refusal(`${address}: an extension is a program, so it has to come through https`);
  const file = url.pathname.endsWith('.js') ? url : new URL(fileName, url);
  const answer = await fetch(file, { signal: AbortSignal.timeout(30_000) }).catch(error => { throw new Refusal(`${file} does not answer: ${error.cause?.code || error.message}`); });
  const text = answer.ok ? await answer.text() : '';
  // A server of pages answers with its first page to what it does not have.
  if (!answer.ok || /^\s*</.test(text)) throw new Refusal(`there is no ${file}: that plugin has nothing for penpot-cli`);
  return { text, from: address };
}

function read(place) {
  const at = path.resolve(place);
  if (!fs.existsSync(at)) throw new Refusal(`there is no ${at}. It is the address of the manifest of the plugin, the same one that Penpot asks for, or a folder of this computer`);
  const beside = at.endsWith('.js') ? at : path.join(fs.statSync(at).isDirectory() ? at : path.dirname(at), fileName);
  if (!fs.existsSync(beside)) throw new Refusal(`there is no ${beside}: that plugin has nothing for penpot-cli`);
  return { text: fs.readFileSync(beside, 'utf8'), from: at };
}

export const bring = place => (/^https?:\/\//.test(place) ? download(place) : read(place));
