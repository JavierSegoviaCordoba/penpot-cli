// Compiles the page process that is heard and what the program does after it into ../build/page, heard.js and still.js. It needs the source of Penpot in ../../../build/penpot, as the program does.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const here = import.meta.dirname, runner = path.join(here, '..', '..', '..', 'node_modules', 'shadow-cljs', 'cli', 'runner.js');
execFileSync(process.execPath, [runner, 'release', 'heard', 'still'], { cwd: here, stdio: 'inherit' });
// `sax` is a CommonJS package: Node only gives it whole, as the default import. The same that scripts/build.mjs does.
for (const name of ['heard.js', 'still.js']) {
  const file = path.join(here, '..', 'build', 'page', name);
  fs.writeFileSync(file, fs.readFileSync(file, 'utf8').replace(/import\s*\*\s*as (\S+) from\s*"sax"/, 'import $1 from "sax"'));
}
