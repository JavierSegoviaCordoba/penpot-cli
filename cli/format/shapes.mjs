// The pieces that several answers have.

export const fileOf = (id, name) => ({ id: id ?? '', name: name ?? '' });
/** The files that could not be looked at. `names`: the ones that are known, by id. */
export const notLooked = (failed, names) => (failed ?? []).map(x => ({ file: fileOf(x.file, names?.[x.file] ?? x.file), why: x.why }));

/** The names down to a layer. A board that is the copy, or the layer itself, is said once. */
export const pathOf = names => names.filter((x, i) => x && x !== names[i - 1]).join(' > ');

/** The themes that were on: every group that has one, also the ones that nobody asked for. */
export const combinationOf = themes => (themes ? { type: 'chosen', themes: themes.map(({ group, name }) => ({ group: group ?? '', name })) } : { type: 'as-saved' });

/** The version of the file as it was before a write. A small change right after another one has none of its own. */
export const versionOf = id => (id ? { type: 'kept', id } : { type: 'earlier' });

export const problemOf = x => `${x.kind} ${x.page ? `${x.page} > ` : ''}${x.name}${x.id ? ` (${x.id})` : ''}: ${x.what}`;
export const problemsOf = list => (list ?? []).map(problemOf);

const ends = { good: () => ({ type: 'good' }), bad: x => ({ type: 'bad', why: x.why ?? '', problems: problemsOf(x.problems) }), waits: x => ({ type: 'not-tried', why: x.why ?? '' }) };
/** Who took the libraries, when it is known. */
const engineOf = x => (x.engine ? { engine: x.engine.name === 'page' ? { type: 'page', why: x.engine.why } : { type: x.engine.name } } : {});
/** The pieces of a job. `automatic`: nobody wrote it, it comes with another one. */
export const piecesOf = list => (list ?? []).map(x => ({ name: x.piece, do: x.do, automatic: Boolean(x.own), ...engineOf(x), end: ends[x.state](x) }));
/** How the files of a job look. */
export const checksOf = list => (list ?? []).map(x => ({ file: fileOf(x.id, x.file), right: x.state === 'RIGHT', faults: x.faults.count, moved: x.moved, resized: x.resized }));
