// `npm run changes`: looks for a newer Penpot and says what it changes in what this program takes from it or does as it does. It changes nothing here.
//
//   node scripts/changes.mjs [--to <tag, branch or commit>] [--from <version>] [--json]
//
// `--from` looks back: from that version to the one that is used now, for who reviews an update that is already written.
//
// Exit codes: 0 nothing to do, 5 there is something (it is an answer, not an error), 1 it could not be known.
import { parseArgs } from 'node:util';
import { bring } from './changes/bring.mjs';
import { look } from './changes/look.mjs';
import { ours } from './changes/ours.mjs';
import { newImage } from './changes/renderer.mjs';
import { report } from './changes/report.mjs';
import { taken } from './changes/taken.mjs';
import { tree } from './changes/tree.mjs';
import { refs, target } from './changes/versions.mjs';
import { git } from './penpot/net.mjs';
import { penpot, source } from './penpot/pins.mjs';
import { published } from './penpot/registry.mjs';

async function changes(asked, from) {
  const found = refs(git(['ls-remote', '--tags', '--heads', source.url], { limit: 60_000 })), base = from ? target(found, penpot, from) : penpot;
  const to = from && !asked ? penpot : target(found, penpot, asked), same = to.commit === base.commit;
  const [before, after] = [base.commit, to.commit].map(commit => tree(bring(commit)));
  const sections = look(before, after, await ours(), same ? [] : await newImage(to.version, published));
  const there = found.get(base.version), moved = there && there !== base.commit ? there : null;
  const nothing = same && !moved && sections.every(section => !section.found.length);
  return { result: nothing ? 'nothing' : 'changes', pinned: base, target: to, used: penpot.version, moved, sections, taken: same ? [] : taken(before, after, source.paths) };
}

try {
  const { values: { to, from, json } } = parseArgs({ options: { to: { type: 'string' }, from: { type: 'string' }, json: { type: 'boolean' } } });
  const answer = await changes(to, from);
  console.log(json ? JSON.stringify(answer, null, 1) : report(answer));
  process.exitCode = answer.result === 'nothing' ? 0 : 5;
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
