// The history of this computer, as the program and `penpot-save` keep it: a job that could not be written stays in it, so that `resume` runs it again.
import fs from 'node:fs';
import path from 'node:path';

const two = n => String(n).padStart(2, '0');
const slug = name => name.toLowerCase().normalize('NFD').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 30);

export function history(folder) {
  const read = name => { try { return JSON.parse(fs.readFileSync(path.join(folder, name), 'utf8')); } catch { return undefined; } };
  const put = (name, value) => {
    fs.mkdirSync(folder, { recursive: true });
    const fresh = path.join(folder, `${name}.${process.pid}.new`);
    fs.writeFileSync(fresh, JSON.stringify(value, null, 1));
    fs.renameSync(fresh, path.join(folder, name));
  };
  return {
    /** All the writes, the last one first. */
    records: () => (fs.existsSync(folder) ? fs.readdirSync(folder) : []).filter(x => x.endsWith('.json')).map(read).filter(x => x?.id).sort((a, b) => String(b.at).localeCompare(String(a.at))),
    /** Readable and in order: 1224-235901-update-all. */
    newId(name, now = new Date()) {
      const base = `${two(now.getMonth() + 1)}${two(now.getDate())}-${two(now.getHours())}${two(now.getMinutes())}${two(now.getSeconds())}-${slug(name)}`;
      for (let n = 1; ; n += 1) { const id = n === 1 ? base : `${base}-${n}`; if (!fs.existsSync(path.join(folder, `${id}.json`))) return id; }
    },
    putRecord: record => put(`${record.id}.json`, { at: new Date().toISOString(), ...record }),
    /** What was asked, as it was written. */
    putRequest: (id, request) => put(`${id}.job`, request),
  };
}
