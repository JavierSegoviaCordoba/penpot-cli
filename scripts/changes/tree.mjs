// The source of one version of Penpot in a folder. Nothing here goes out to the network.
import fs from 'node:fs';
import path from 'node:path';
import { named } from '../penpot/forms.mjs';

export function tree(dir) {
  const texts = new Map(), forms = new Map();
  const keep = (map, key, make) => { if (!map.has(key)) map.set(key, make()); return map.get(key); };
  /** A file, with LF, or null when this version does not have it. */
  const read = file => keep(texts, file, () => { const at = path.join(dir, file); return fs.existsSync(at) ? fs.readFileSync(at, 'utf8').replaceAll('\r\n', '\n') : null; });
  return {
    read,
    /** name -> form of a Clojure file; empty when it is not there. */
    named: file => keep(forms, file, () => named(read(file) ?? '')),
    /** The files of a folder, or that file itself, sorted. */
    files(at) {
      const whole = path.join(dir, at);
      if (!fs.existsSync(whole)) return [];
      if (fs.statSync(whole).isFile()) return [at];
      return fs.readdirSync(whole, { recursive: true, withFileTypes: true }).filter(e => e.isFile()).map(e => path.relative(dir, path.join(e.parentPath, e.name)).replaceAll('\\', '/')).sort();
    },
  };
}
