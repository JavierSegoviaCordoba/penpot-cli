// How the checks of a workflow ended: a file for each one, in a folder that is never committed.
import fs from 'node:fs';
import path from 'node:path';

const folder = path.join(import.meta.dirname, '..', '..', 'build', 'ci');
const file = name => path.join(folder, `${name}.json`);

export function keep(result) {
  fs.mkdirSync(folder, { recursive: true });
  fs.writeFileSync(file(result.name), JSON.stringify(result));
}

/** A check that never began is `missing`. */
export const kept = names => names.map(name => (fs.existsSync(file(name)) ? JSON.parse(fs.readFileSync(file(name), 'utf8')) : { name, state: 'missing', log: '' }));
