// How a command that took libraries ended, as the program in memory says it: the command line prints both in the same way.

const list = xs => xs.map(x => x.piece).join(', ');

/** Which pieces failed, and which ones were not tried or were left out because of them. */
export function failure(pieces, left = false) {
  const bad = pieces.filter(x => x.state === 'bad'), waits = pieces.filter(x => x.state === 'waits');
  const because = waits.length ? `; ${waits.length} ${waits.length > 1 ? 'were' : 'was'} ${left ? 'left out' : 'not tried'} because of that: ${list(waits)}` : '';
  return `${bad.length} of ${pieces.length} pieces cannot be done: ${list(bad)}${because}`;
}

/** The name of a file in a job: with its project, and the end of its id for two with the same one. */
export const pieceName = ({ id, name, project }) => `${project}/${name} ${id.slice(32)}`;

/** One for each file, the ones that were asked for first. */
export function piecesOf(targets, ends, known) {
  const ids = [...targets, ...[...ends.keys()].filter(id => !targets.includes(id))];
  return ids.filter(id => ends.has(id)).map(id => {
    const { state, why, problems, did, seconds, engine, own } = ends.get(id), file = known.get(id);
    return { piece: own ? `${file.name}: update` : pieceName(file), do: 'update', file: id, name: file.name, state, ...(own && { own }), ...(why && { why }), ...(problems && { problems }), ...(did && { did }), ...(engine && { engine }), seconds };
  });
}

/** The answer of `penpot-save`, as the one of the program. */
export function savedOf(answer) {
  const { state, why, problems, ...more } = answer;
  return { state, ...(why !== undefined && { error: why }), ...(problems && { problems }), ...more };
}

/** How a write ended when its program went away without an answer, from what the history says once it has gone back. */
/** Nobody put it back: which files may have our change, and how it goes back. */
function leftInTheMiddle({ id: job, files = [] }, why, notBack) {
  const names = files.filter(x => x.state === 'sent' || x.state === 'saved').map(x => `"${x.name}"`).join(', ');
  const error = `the program ended in the middle: ${why}. It did not go back either${notBack ? `: ${notBack}` : ''}. What may have changed: ${names || 'nothing'}. \`penpot-cli undo ${job}\` puts it back`;
  return { state: 'ROLLBACK FAILED', job, error };
}

/** `notBack`: why the program that puts it back gave no answer. */
export function afterCrash(record, why, notBack) {
  if (!record) return { state: 'NOTHING WRITTEN', error: `the program ended before it wrote anything: ${why}` };
  const { state, id: job, files = [] } = record;
  if (state === 'WRITING') return leftInTheMiddle(record, why, notBack);
  if (state !== 'SAVED' && state !== 'NOTHING TO CHANGE') return { state, job, error: `the program ended in the middle: ${record.why ?? why}` };
  return { state, job, crash: true, written: files.map(x => ({ id: x.id, name: x.name, revn: x.now, version: x.version, mb: x.mb })) };
}
