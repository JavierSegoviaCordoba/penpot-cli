// Some folders of a git repository at one commit, without its history.
import fs from 'node:fs';
import path from 'node:path';
import { git } from './net.mjs';

/** `paths` as in a sparse checkout: '/common/src/' is a folder and '/LICENSE' a file. A path that is not there is not an error. */
export function checkout(dir, { url, commit, paths }) {
  const here = (...args) => git(['-C', dir, ...args]);
  fs.mkdirSync(dir, { recursive: true });
  here('init', '--quiet');
  here('config', 'core.autocrlf', 'false');
  here('config', 'core.longpaths', 'true');
  here('config', 'core.sparseCheckout', 'true');
  fs.mkdirSync(path.join(dir, '.git', 'info'), { recursive: true });
  fs.writeFileSync(path.join(dir, '.git', 'info', 'sparse-checkout'), paths.join('\n') + '\n');
  here('fetch', '--quiet', '--depth', '1', '--filter=blob:none', url, commit);
  here('-c', 'advice.detachedHead=false', 'checkout', '--quiet', '--force', 'FETCH_HEAD');
  const got = here('rev-parse', 'HEAD').trim();
  if (got !== commit) throw new Error(`${url} gave ${got}, not ${commit}`);
}
