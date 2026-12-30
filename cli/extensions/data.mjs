// What a plugin keeps in a file is written by many hands. An extension says what is right in the data of its plugin: what is not is refused before anything is sent.
import { Refusal } from '../print.mjs';

const isOf = (extension, op) => op?.op === 'plugin-data' && op.namespace !== undefined && op.namespace === extension.data?.namespace;
const placeOf = op => (op.id ? 'layer' : op.page ? 'page' : op.component ? 'component' : 'file');

const marks = new WeakMap();
/** What the page of the plugin looks at to know that somebody else wrote: it changes in each write. The same for all of one command. */
function marksOf(extension) {
  if (!marks.has(extension)) marks.set(extension, Object.entries(extension.data.marks?.() ?? {}));
  return marks.get(extension);
}

/** The same operations, looked at by who knows their data, and with its marks at the end. */
export function guarded(extensions, ops) {
  if (!Array.isArray(ops)) return ops;
  const last = [];
  for (const extension of extensions) {
    const own = ops.filter(op => isOf(extension, op));
    if (!own.length) continue;
    const { namespace, check } = extension.data;
    const wrong = own.flatMap(op => {
      const why = op.value === null || op.value === undefined ? null : check?.({ in: placeOf(op), id: op.id ?? op.page ?? op.component, key: op.key, value: op.value });
      return why ? [`  ${op.key}${op.id ? ` of ${op.id}` : ''}: ${why}`] : [];
    });
    if (wrong.length) throw new Refusal(`"${extension.name}" does not take ${wrong.length === 1 ? 'this' : `these ${wrong.length}`}, and nothing was written`, wrong);
    const said = new Set(own.filter(op => placeOf(op) === 'file').map(op => op.key));
    for (const [key, value] of marksOf(extension)) if (!said.has(key)) last.push({ op: 'plugin-data', namespace, key, value });
  }
  return last.length ? [...ops, ...last] : ops;
}

export function guardedPiece(extensions, piece) {
  if (!piece || typeof piece !== 'object') return piece;
  return { ...piece, ...(piece.ops && { ops: guarded(extensions, piece.ops) }), ...(piece.pieces && { pieces: piece.pieces.map(x => guardedPiece(extensions, x)) }) };
}

/** What `resume --fix` changes of a piece: its operations are a whole list, or {"3": operation} for only some of them, null for one that goes away. */
export function guardedFix(extensions, fix) {
  if (!fix?.ops || Array.isArray(fix.ops)) return guardedPiece(extensions, fix);
  guarded(extensions, Object.values(fix.ops).filter(Boolean));
  return fix;
}

/** For `undo`: the marks are not put back, they say that something changed again. */
export const marksOfAll = extensions => Object.fromEntries(extensions.filter(x => x.data?.marks).map(x => [x.data.namespace, Object.fromEntries(marksOf(x))]));
