// How a write ended. Every command that writes answers one of these, whatever it changes.
import { errorOf } from './envelope.mjs';
import { checksOf, fileOf, piecesOf, problemsOf, versionOf } from './shapes.mjs';

const ids = list => (list ?? []).map(x => x.id);
const details = r => ({
  fixed: ids(r.fixed), left: ids(r.left), pieces: piecesOf(r.pieces), checks: checksOf(r.verify), names: r.names ?? {},
  returned: r.returned === undefined || r.returned === null ? [] : [r.returned],
});
const saved = x => ({ ...fileOf(x.id, x.name), revision: x.revn, version: versionOf(x.version), parts: x.parts?.length || 1 });
const notes = r => [r.note, ...(r.written ?? []).map(x => x.note), r.crash && 'the program ended before it could answer, but all was saved and read back', r.dropped && `${r.dropped.length} old writes cannot be undone any more`].filter(Boolean);
const leftOut = r => (r['left-out'] ? r.pieces.filter(x => x.state !== 'good').map(x => ({ piece: x.piece, why: x.why ?? '' })) : []);

/** The error with the reasons of the pieces that failed, for who only reads that. The list of pieces has all of them. */
export function reasoned(r) {
  const bad = (r.pieces ?? []).filter(x => x.state === 'bad' && x.why && !r.error?.includes(x.why));
  if (!r.error || !bad.length) return r;
  const more = bad.length > 3 ? [`... and ${bad.length - 3} more`] : [];
  return { ...r, error: [r.error, ...bad.slice(0, 3).map(x => `${x.piece}: ${x.why}`), ...more].join('\n') };
}

function wrong(r) {
  const error = errorOf(r.error, problemsOf(r.problems)), pieces = piecesOf(r.pieces), checks = checksOf(r.verify);
  // A job stays in the history, and `resume` runs it again; one that was only tried does not.
  if (r.state === 'NOTHING WRITTEN' && pieces.length) return r.job ? { type: 'job-not-written', job: r.job, pieces, checks, error } : { type: 'would-be-refused', pieces, checks, error };
  if (r.state === 'NOTHING WRITTEN') return { type: 'nothing-written', error };
  if (r.state === 'ROLLED BACK') return { type: 'rolled-back', job: r.job, error };
  if (r.state === 'ROLLBACK FAILED' && r.job) return { type: 'rollback-failed', job: r.job, error };
  return { type: 'not-known', error };
}

/** `r`: what the program says. */
export function writeOutcome(r) {
  if (r.error) return wrong(r);
  const more = details(r), out = leftOut(r);
  if (r.state === 'NOTHING TO CHANGE') return { type: 'nothing-to-change', ...more, leftOut: out };
  if (r.state === 'SAVED') return { type: out.length ? 'partly-saved' : 'saved', job: r.job, files: r.written.map(saved), ...more, ...(out.length && { leftOut: out }), notes: notes(r) };
  if (r.problems?.length) return { type: 'would-be-refused', pieces: more.pieces, checks: more.checks, error: errorOf(`it would do ${r.problems.length} things that nobody asked for`, problemsOf(r.problems)) };
  return { type: 'dry-run', files: (r.sends ?? []).map(x => fileOf(x.id, x.name)), ...more, leftOut: out };
}

/** `restore` puts back a whole file. */
export const restoredOutcome = r => writeOutcome(r.error ? r : { ...r, state: r.job ? r.state : 'NOTHING TO CHANGE', written: [{ id: r.id, name: r.file, revn: r.revn, version: r.version }] });

/** What only the server does, as a new file or a link: it is not in the history, so `undo` does not know it. */
export function serverOutcome(r, found) {
  const kinds = { 'NOTHING WRITTEN': 'nothing-written', 'ROLLED BACK': 'rolled-back', 'ROLLBACK FAILED': 'rollback-failed' };
  return r.error ? { type: kinds[r.state] ?? 'not-known', error: errorOf(r.error, problemsOf(r.problems)) } : found;
}
