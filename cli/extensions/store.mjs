// The extensions of this computer. Each one is a copy of the file that a person added: it does not change until they say `extension update`.
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { settings } from '../account.mjs';
import { Refusal } from '../print.mjs';
import { checked } from './shape.mjs';
import { bring } from './source.mjs';

const root = path.join(settings, 'extensions');
const about = name => path.join(root, name, 'about.json');
const hashOf = text => createHash('sha256').update(text).digest('hex');
/** The name of the file has its hash, so Node never gives the one of before. */
const codeOf = ({ name, hash }) => path.join(root, name, `${hash.slice(0, 16)}.mjs`);

/** What is known of them without running anything: [{ name, version, summary, from, hash }]. */
export function installed() {
  if (!fs.existsSync(root)) return [];
  return fs.readdirSync(root).filter(name => fs.existsSync(about(name))).map(name => JSON.parse(fs.readFileSync(about(name), 'utf8')));
}

const run = async file => (await import(pathToFileURL(file).href)).default;

export async function load(one) {
  const file = codeOf(one), again = `\`penpot-cli extension update ${one.name}\``;
  if (!fs.existsSync(file) || hashOf(fs.readFileSync(file, 'utf8')) !== one.hash) throw new Refusal(`the extension "${one.name}" is not the file that was added: ${again} brings it again`);
  try { return checked(await run(file)); } catch (error) {
    if (error instanceof Refusal) throw new Refusal(`the extension "${one.name}": ${error.message}. ${again}`);
    throw new Refusal(`the extension "${one.name}" does not start: ${error.message}. ${again}`);
  }
}
/** What it does by itself: when it fails, it says which one it was, and where. */
export async function own(extension, work) {
  try { return await work(); } catch (error) {
    if (error instanceof Refusal) throw error;
    throw new Refusal(`the extension "${extension.name}" failed: ${error.message}`, String(error.stack).split('\n').filter(line => /^\s+at /.test(line)).slice(0, 3));
  }
}
export const loadAll = () => Promise.all(installed().map(load));

/** `taken`: the names of the commands of penpot-cli. `expected`: the one that is being updated. */
export async function add(place, { taken, expected }) {
  const { text, from } = await bring(place), hash = hashOf(text);
  fs.mkdirSync(root, { recursive: true, mode: 0o700 });
  // It is tried in a folder apart: one that does not work leaves the one of before as it was.
  const trial = fs.mkdtempSync(path.join(root, '.trial-'));
  try {
    const file = path.join(trial, 'extension.mjs');
    fs.writeFileSync(file, text);
    let extension;
    try { extension = checked(await run(file), taken); } catch (error) { throw error instanceof Refusal ? error : new Refusal(`it does not start: ${error.message}`); }
    const { name, version, summary } = extension, before = installed().find(x => x.name === name);
    if (expected && name !== expected) throw new Refusal(`${from} has "${name}" now, and not "${expected}"`);
    if (before && before.from !== from && !expected) throw new Refusal(`there is an extension "${name}" already, from ${before.from}: \`penpot-cli extension remove ${name}\` first`);
    const one = { name, version, summary, from, hash };
    fs.mkdirSync(path.join(root, name), { recursive: true });
    fs.renameSync(file, codeOf(one));
    fs.writeFileSync(about(name), `${JSON.stringify(one, null, 1)}\n`);
    if (before && before.hash !== hash) fs.rmSync(codeOf(before), { force: true });
    return { one, extension, before };
  } finally { fs.rmSync(trial, { recursive: true, force: true }); }
}

export const known = name => installed().find(x => x.name === name) ?? (() => { throw new Refusal(`there is no extension "${name}"${installed().length ? `; there are: ${installed().map(x => x.name).join(', ')}` : ''}`); })();
export function remove(name) { known(name); fs.rmSync(path.join(root, name), { recursive: true }); }
