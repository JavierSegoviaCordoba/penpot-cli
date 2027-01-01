// Compiles the oracle into build/program. It needs the source of Penpot in ../../build/penpot: `npm run build` of the repository brings it.
import { execFileSync } from 'node:child_process';
import path from 'node:path';

const here = import.meta.dirname, runner = path.join(here, '..', '..', 'node_modules', 'shadow-cljs', 'cli', 'runner.js');
execFileSync(process.execPath, [runner, 'release', ...(process.argv.length > 2 ? process.argv.slice(2) : ['oracle', 'tests'])], { cwd: here, stdio: 'inherit' });
