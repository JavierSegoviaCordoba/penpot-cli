// Compiles the recorder into ../build/recorder/recorder.js. It needs the source of Penpot in ../../../build/penpot: `npm run build` of the repository brings it.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const here = import.meta.dirname, runner = path.join(here, '..', '..', '..', 'node_modules', 'shadow-cljs', 'cli', 'runner.js');
execFileSync(process.execPath, [runner, 'release', 'recorder'], { cwd: here, stdio: 'inherit' });
// `sax` is a CommonJS package: Node only gives it whole, as the default import. The same that scripts/build.mjs does.
const file = path.join(here, '..', 'build', 'recorder', 'recorder.js');
fs.writeFileSync(file, fs.readFileSync(file, 'utf8').replace(/import\s*\*\s*as (\S+) from\s*"sax"/, 'import $1 from "sax"'));
