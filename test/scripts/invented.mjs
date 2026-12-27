// Two versions of an invented Penpot, in folders that go away with the test.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { tree } from '../../scripts/changes/tree.mjs';

const home = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-versions-'));
test.after(() => fs.rmSync(home, { recursive: true, force: true }));
let count = 0;

/** `files`: { 'common/src/app/common/paint.cljc': '(def x 1)' }. */
export function version(files) {
  const dir = path.join(home, String(count += 1));
  fs.mkdirSync(dir);
  for (const [file, text] of Object.entries(files)) {
    fs.mkdirSync(path.join(dir, path.dirname(file)), { recursive: true });
    fs.writeFileSync(path.join(dir, file), text);
  }
  return tree(dir);
}

/** Only what a finding is about, to compare it. */
export const short = found => found.map(({ kind, name, now }) => [kind, name, ...(now ? [now] : [])]);
