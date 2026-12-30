// What `check`, `status` and `diff` find.
import { complete, failed } from './envelope.mjs';
import { fileOf, notLooked, pathOf } from './shapes.mjs';

const kinds = { own: 'own-value', value: 'token-value' };
const faultOf = x => ({ type: kinds[x.kind], page: x.page ?? '', layer: { id: x.id, path: pathOf([x.board, x.copy, x.name]) }, attribute: String(x.attr), message: x.what });
const rounded = n => Math.round(n * 100) / 100;

export function checkOutcome(r, id) {
  const file = fileOf(id, r.file), themeless = r.faults.filter(x => x.attr === 'theme' && x.kind === 'value');
  return complete({
    file,
    faults: [
      ...r.faults.filter(x => !themeless.includes(x)).map(faultOf),
      ...r['out-of-place'].map(x => ({ type: 'out-of-place', page: x.page, layer: { id: x.id, path: x.path }, moved: rounded(x.pos), resized: rounded(x.size) })),
    ],
  }, themeless.map(x => ({ file, why: x.what })));
}

export const statusOutcome = r => complete({
  files: r.files.filter(x => x.libraries.length || x.layers.length).map(x => ({
    file: fileOf(x.id, x.name), project: x.project ?? '', libraries: x.libraries, layers: x.layers.map(({ id, page, path, attributes }) => ({ page, layer: { id, path }, attributes })),
  })),
}, r.files.filter(x => x['no-theme']).map(x => ({ file: fileOf(x.id, x.name), why: 'no theme is on, so the values of its tokens were not looked at' })));

const layerOf = x => ({ id: x.id, name: x.name, changes: x.what });
function boardOf(file, b) {
  const both = { file, page: b.page, board: { id: b.id, name: b.name }, why: b.why ?? [] };
  if (b.is === 'new') return { type: 'added', ...both, picture: b.after };
  if (b.is === 'gone') return { type: 'removed', ...both, picture: b.before };
  const [x, y, width, height] = b.box ?? [0, 0, 0, 0];
  return {
    type: 'changed', ...both, before: b.before, after: b.after, pixels: b.pixels ?? 0, share: b.share ?? 0, most: b.most ?? 0, box: { x, y, width, height },
    layers: (b.layers ?? []).map(layerOf), unexpected: (b.surprises ?? b.layers ?? []).map(layerOf), incomplete: Boolean(b.incomplete),
  };
}

export function diffOutcome(r, names) {
  const none = notLooked(r.failed, names);
  if (none.length && !r.files.length) return failed('no file could be looked at', none.map(x => `${x.file.name}: ${x.why}`));
  const all = r.files.flatMap(f => f.changed.map(b => [Boolean(b.expected), boardOf(fileOf(f.id, f.file), b)]));
  return complete({
    files: r.files.map(f => ({ file: fileOf(f.id, f.file), since: { id: f.since.id, name: f.since.label ?? '', at: f.since.at }, boards: f.boards, equal: f.equal })),
    surprises: all.filter(([expected]) => !expected).map(([, b]) => b),
    expected: all.filter(([expected]) => expected).map(([, b]) => b),
    boards: r.boards, painted: r.painted, equal: r.equal, hidden: r.hidden ?? 0, others: r.others ?? 0,
    rules: r.expect ?? [], components: r.library?.components ?? [], notes: r.library?.unknown ?? [],
  }, none);
}
