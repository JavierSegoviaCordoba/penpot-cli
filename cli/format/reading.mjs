// What the commands that only read give.
import { complete } from './envelope.mjs';
import { checksOf, fileOf, piecesOf, versionOf } from './shapes.mjs';

const text = value => (typeof value === 'string' ? value : JSON.stringify(value));

export const versionOutcome = ({ version, penpot }) => complete({ version, penpot });
export const filesOutcome = r => complete({ files: r.files.map(x => ({ ...fileOf(x.id, x.name), team: x.team ?? '', project: x.project ?? '', library: Boolean(x.library) })) });
export const foundOutcome = r => complete({ layers: r.layers.map(x => ({ id: x.id, page: x.page, path: x.path, type: x.type, text: x.text ?? '', hidden: Boolean(x.hidden) })) });
/** As Penpot keeps it: what is inside is of Penpot, and it changes with it. */
export const layerOutcome = r => complete({ layers: r.layers });

function componentOf(x) {
  const of = name => ({ name, variant: x.variant ?? {}, library: x.library ?? '' });
  return x.main ? { type: 'main', ...of(x.main) } : x['copy-of'] ? { type: 'copy', ...of(x['copy-of']) } : { type: 'none' };
}
const nodeOf = x => ({
  id: x.id, name: x.name, type: x.type, x: x.x ?? 0, y: x.y ?? 0, width: x.width ?? 0, height: x.height ?? 0, hidden: Boolean(x.hidden), text: x.text ?? '', tokens: x.tokens ?? {}, component: componentOf(x),
  inside: typeof x.inside === 'number' ? { type: 'not-shown', count: x.inside } : { type: 'shown', layers: (x.inside ?? []).map(nodeOf) },
});
export const treeOutcome = r => complete({ layers: r.layers.map(x => ({ page: x.page, layer: nodeOf(x) })) });

export const componentsOutcome = r => complete({ components: r.components.map(x => ({ id: x.id, name: x.name, variant: x.variant ?? {}, library: x.library ?? '', main: x.main, copies: x.copies, annotation: x.annotation ?? '' })) });

export const tokensOutcome = r => complete({
  tokens: r.tokens.map(x => ({
    set: x.set, name: x.name, type: x.type,
    value: x.now === undefined ? { type: 'unresolved', written: text(x.value), why: x.why } : { type: 'resolved', written: text(x.value), now: String(x.now) },
  })),
  themes: r.themes,
});

export const versionsOutcome = r => complete({ versions: r.versions.map(x => ({ id: x.id, at: x.at, revision: x.revn, name: x.label ?? '' })) });

const ends = { SAVED: 'saved', WRITING: 'writing', 'NOTHING TO CHANGE': 'nothing-to-change' }, wrong = { 'NOTHING WRITTEN': 'nothing-written', 'ROLLED BACK': 'rolled-back', 'ROLLBACK FAILED': 'rollback-failed' };
function endOf(x) {
  if (x.undone) return { type: 'undone', by: x.undone };
  return ends[x.state] ? { type: ends[x.state] } : { type: wrong[x.state] ?? 'not-known', why: x.why ?? '' };
}
/** `records`: as they are in the history. */
export const historyOutcome = records => complete({
  jobs: records.map(x => ({
    id: x.id, name: x.name, at: x.at, end: endOf(x), files: (x.files ?? []).map(f => ({ ...fileOf(f.id, f.name), layers: f.layers ?? 0, version: versionOf(f.version) })), pieces: piecesOf(x.pieces), checks: checksOf(x.verify),
  })),
});

export const extensionsOutcome = all => complete({ extensions: all.map(({ name, version, from, summary }) => ({ name, version, from, summary })) });
