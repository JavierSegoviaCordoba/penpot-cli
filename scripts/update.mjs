// `npm run pins`: writes here all that is only a number of the Penpot in use: its commit, the layer of its renderer, the versions of its libraries and
// the texts that say it. What needs somebody to read it is left, and said.
//
//   node scripts/update.mjs [<version>]    without it, the version that scripts/penpot/pins.mjs already says
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { bring } from './changes/bring.mjs';
import { libraries } from './changes/libraries.mjs';
import { ours } from './changes/ours.mjs';
import { tree } from './changes/tree.mjs';
import { refs, target } from './changes/versions.mjs';
import { git } from './penpot/net.mjs';
import { image, penpot, source } from './penpot/pins.mjs';
import { published } from './penpot/registry.mjs';
import { wholeCommit } from './update/commits.mjs';
import { plan } from './update/plan.mjs';

const root = path.join(import.meta.dirname, '..');
const remote = (url, limit = 60_000) => refs(git(['ls-remote', '--tags', '--heads', url], { limit }));

/** The lock file, with nothing of the packages run. Only npm knows how to write it. */
function lock() {
  const npm = process.env.npm_execpath;
  if (!npm) return 'package-lock.json: `npm install` writes it';
  execFileSync(process.execPath, [npm, 'install', '--package-lock-only', '--ignore-scripts', '--no-audit', '--no-fund'], { cwd: root, stdio: ['ignore', 'ignore', 'inherit'], timeout: 5 * 60_000 });
  return null;
}

async function update(asked) {
  if (!/^\d+\.\d+\.\d+(-[A-Z]+\d+)?$/.test(asked)) throw new Error(`"${asked}" is not a version of Penpot`);
  const to = target(remote(source.url), penpot, asked), after = tree(bring(to.commit)), mine = await ours();
  const asks = libraries(after, after, mine).map(found => (found.file.endsWith('pins.mjs') ? { ...found, wants: { version: wholeCommit(remote(found.url), found.wants) } } : found));
  const read = file => fs.readFileSync(path.join(root, file), 'utf8');
  const { files, written, left } = plan({ to, image: await published(image.repository, to.version, image.folder), asks, read });
  for (const [file, text] of files) fs.writeFileSync(path.join(root, file), text);
  if (files.has('package.json')) left.push(...[lock()].filter(Boolean));
  return { to, written, left };
}

try {
  const { to, written, left } = await update(process.argv[2] ?? penpot.version);
  console.log(`Penpot ${to.version} (${to.commit})`);
  console.log(written.length ? `\nWritten:\n${written.map(line => `  ${line}`).join('\n')}` : '\nNothing to write.');
  if (left.length) console.log(`\nLeft for a person:\n${left.map(line => `  ${line}`).join('\n')}`);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
