// What is said at the end of each command, and its exit code.
export const exits = { 'NOTHING WRITTEN': 2, 'ROLLED BACK': 3, 'ROLLBACK FAILED': 4, 'NOT KNOWN': 4 };
/** Only a part was done: the rest is said with its reason. */
export const part = 6;

/** The command is not clear, or cannot be done: nothing was sent. */
export class Refusal extends Error {
  constructor(message, lines = []) { super(message); this.lines = lines; }
}

let kept = null;
const say = text => { if (kept) kept.push(String(text)); else console.log(text); };
/** From now on what is said is kept, and not printed: with `--json` the only thing in the output is the answer. */
export const keep = () => { kept = []; return kept; };
const size = n => (n < 0.1 ? `${Math.max(1, Math.round(n * 1000))} KB` : `${n.toFixed(1)} MB`);
const box = ([x, y, width, height]) => `${width}x${height} at ${x},${y}`;
const more = (list, limit) => { if (list.length > limit) say(`  ... and ${list.length - limit} more (--json)`); };

/** Columns as wide as their longest value; the last one is not cut. */
export function table(rows) {
  const widths = [];
  for (const row of rows) row.forEach((value, i) => { widths[i] = Math.max(widths[i] ?? 0, String(value ?? '').length); });
  for (const row of rows) say(row.map((value, i) => (i === row.length - 1 ? String(value ?? '') : String(value ?? '').padEnd(widths[i]))).join('  ').trimEnd());
}

export function problems(list) {
  list ??= [];
  for (const x of list.slice(0, 40)) say(`  ${x.kind.padEnd(10)} ${x.page ? `${x.page} > ` : ''}${x.name}${x.id ? ` (${x.id})` : ''}: ${x.what}`);
  more(list, 40);
}

export function report(r, indent = '  ') {
  if (!r) return;
  say(`${indent}${r.file}: ${r['resized-count']} resized, ${r['only-moved']} only moved${r.new || r.gone ? `, ${r.gone} layers gone, ${r.new} new` : ''}`);
  for (const t of r.texts) say(`${indent}  text   ${t.name}: "${t.from}" -> "${t.to}"`);
  for (const t of r.hidden) say(`${indent}  ${t.hidden ? 'hidden' : 'shown '} ${t.name}`);
  for (const t of r.tokens.slice(0, 15)) say(`${indent}  token  ${t.name}: ${[...Object.entries(t.new).map(([k, v]) => `${k} = ${v}`), ...Object.entries(t.lost).map(([k, v]) => `LOST ${k} (${v})`)].join(', ')}`);
  for (const t of r.resized.slice(0, 25)) say(`${indent}  size   ${t.name}: ${box(t.from)} -> ${box(t.to)}`);
  if (r['resized-count'] > 25) say(`${indent}  ... and ${r['resized-count'] - 25} more`);
}

/** The state of a write, one line for each file. Returns the exit code. */
export function state(r) {
  if (r.note) say(`NOTE: ${r.note}`);
  if (r.dropped) say(`NOTE: ${r.dropped.length} old ${r.dropped.length === 1 ? 'write' : 'writes'} cannot be undone any more, there are 60 newer ones in the same files: ${r.dropped.slice(0, 5).join(', ')}${r.dropped.length > 5 ? '...' : ''}. The versions stay in Penpot: \`undo\` says how to go back to them.`);
  if (r.error) { say(`${r.state}: ${r.error}${r.stack ? `\n${r.stack}` : ''}`); problems(r.problems); return exits[r.state] || 4; }
  if (r.state === 'DRY RUN') {
    const sends = () => { for (const x of r.sends ?? []) say(`  ${x.name}: it would send ${size(x.mb)}${x.parts > 1 ? ` in ${x.parts} parts` : ''}`); };
    if (!r.problems?.length) { say('DRY RUN: it can be written; nothing was'); sends(); return 0; }
    say(`DRY RUN: it would be refused, ${r.problems.length} things that nobody asked for`);
    problems(r.problems);
    return 2;
  }
  if (r.written?.length) for (const w of r.written) {
    say(`${r.state} ${w.name}: read back and equal; ${w.mb === undefined ? '' : `${size(w.mb)} sent${w.parts?.length > 1 ? ` in ${w.parts.length} parts` : ''}; `}${w.version ? `version of before ${w.version}` : 'the version of before is the one of the write before it'}${w.note ? `; ${w.note}` : ''}`);
    if (w.parts?.length > 1) w.parts.forEach((x, i) => say(`  part ${i + 1}: ${size(x.mb)}, saved in ${x.seconds.toFixed(1)} s, the server hears ${x.hears.toFixed(1)} s after`));
  } else say(r.state === 'NOTHING TO CHANGE' ? 'NOTHING TO CHANGE: it is already so' : r.state);
  if (r.crash) say('the program ended before it could answer, but all was saved and read back');
  if (r.job) say(`\`penpot-cli undo ${r.job}\` puts it back`);
  return 0;
}

export function pieces(list) {
  for (const x of list ?? []) {
    say(`  ${(x.again === false ? 'as before' : x.state).padEnd(9)} ${x.piece} (${x.do}${x.name ? `, ${x.name}` : ''})${x.state === 'good' ? ` ${(x.seconds || 0).toFixed(1)} s` : `: ${x.why}`}${x.engine?.name === 'rust' ? ', in Rust' : ''}${x.stack ? `\n${x.stack}` : ''}`);
    if (x.problems) problems(x.problems);
  }
}

/** What the program in Rust did not take, one line for each file with the reason; only one for all when there is no program. */
export function takenBy(list) {
  const page = (list ?? []).filter(x => x.engine?.name === 'page'), missing = page.find(x => x.engine.missing);
  if (missing) say(`NOTE: ${missing.engine.why}, so a page of Penpot took the libraries, slower`);
  for (const x of page.filter(x => !x.engine.missing)) say(`  NOT IN RUST ${x.name}: ${x.engine.why}`);
}

/** How the files are after a job. A job can be saved and its files have faults: that is said in the last line, not only in a list. */
export function looks(list, how) {
  for (const x of list ?? []) {
    say(`  ${x.state} ${x.file}: ${x.faults.count} faults, ${x.moved} layers out of place, ${x.resized} of another size${x.library ? `; values of its own ${x.library.before} -> ${x.library.now}, ${x.library.new} that were not there` : ''}`);
    for (const y of x.faults.first.slice(0, 15)) say(`     ${y.page} > ${y.copy ? `${y.copy} > ` : ''}${y.name} (${y.id}): ${y.what}`);
  }
  const wrong = (list ?? []).filter(x => x.state !== 'RIGHT');
  if (how === 'SAVED' && wrong.length) say(`SAVED BUT NOT RIGHT: ${wrong.map(x => x.file).join(', ')}. \`"verify": "must"\` in the job writes nothing in that case`);
}

export { say };
