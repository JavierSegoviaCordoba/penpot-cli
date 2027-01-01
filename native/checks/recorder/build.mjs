// Compiles the recorder into ../build/recorder. It needs the source of Penpot in ../../../build/penpot, as the program does.
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { mendImports } from '../../../scripts/build.mjs';

const here = import.meta.dirname, runner = path.join(here, '..', '..', '..', 'node_modules', 'shadow-cljs', 'cli', 'runner.js');
execFileSync(process.execPath, [runner, 'release', 'recorder'], { cwd: here, stdio: 'inherit' });
mendImports(path.join(here, '..', 'build', 'recorder', 'recorder.js'));
