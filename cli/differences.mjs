// What `diff` prints, in its two modes: all that looks different since a version, file by file; with `--expect`, also which of it nobody said.
import { say } from './print.mjs';

const some = 5;

/** The layers of a board, the first ones: all that changed, or only the ones that no rule says. */
function layers(list) {
  for (const x of list.slice(0, some)) say(`          ${x.name} (${x.id}): ${x.what.join(', ')}`);
  if (list.length > some) say(`          ... and ${list.length - some} layers more (--json)`);
}

/** A board that is in only one of both has only one picture. */
function board(b) {
  const how = b.pixels ? `${b.pixels} pixels, ${(b.share * 100).toPrecision(2)} %, by ${b.most} of 255 at most, in ${b.box[2]}x${b.box[3]} at ${b.box[0]},${b.box[1]}` : '';
  const judged = b.expected === undefined ? '' : b.expected ? 'expected ' : 'SURPRISE ';
  say(`  ${judged}${b.is.padEnd(7)} ${b.page} > ${b.name} (${b.id})${how && `: ${how}`}${b.incomplete ? '  INCOMPLETE: it has a kind of drawing that is not painted, and it is another one' : ''}`);
  for (const why of b.why ?? []) say(`          ${why}`);
  layers((b.surprises ?? b.layers) ?? []);
  for (const x of [b.before, b.after]) if (x) say(`          ${x}`);
}

/** What was said to be expected, and what of the files is not compared, so that nobody takes it for equal. */
function summary(r, out) {
  const painted = `${r.equal} equal (${r.boards - r.painted} of them not painted: nothing that is seen changed in them)`;
  const seconds = `${(r.seconds || 0).toFixed(1)} s`;
  const found = r.surprises === undefined ? `${r.changed} different` : `${r.changed} different: ${r.surprises} surprises, ${r.changed - r.surprises} as expected`;
  say(`${found}, ${painted}, ${seconds}${r.changed ? `. The pictures are in ${out}` : ''}`);
  if (r.library) {
    const { components, unknown } = r.library;
    say(`  Components that changed in the libraries since then: ${components.length ? components.map(x => `${x.name} (${x.library})`).join(', ') : 'none'}`);
    for (const why of unknown) say(`  Could not be worked out, so it is not expected: ${why}`);
  }
  if (r.others !== undefined) say(`Not compared: ${r.others} boards that --board does not name.`);
  for (const x of r.expect ?? []) say(`  --expect ${x.rule}: ${x.layers ? `${x.layers} layers` : `NO LAYER${/^(images|library)/.test(x.rule) ? '' : '. Is the name right?'}`}`);
  if (r.hidden) say(`Not compared: ${r.hidden} hidden boards.`);
}

export function printDifferences(r, out) {
  for (const f of r.files) {
    say(`${f.file}: ${f.changed.length} of ${f.boards} boards look different since "${f.since.label || f.since.id}" (${f.since.at})`);
    f.changed.filter(b => !b.expected).forEach(board);
    f.changed.filter(b => b.expected).forEach(board);
  }
  summary(r, out);
}
