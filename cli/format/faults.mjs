// The faults of a design, and what can be done with each one.
import { complete, failed } from './envelope.mjs';
import { combinationOf, fileOf, notLooked } from './shapes.mjs';

const picturesOf = list => (list ?? []).map(x => ({ combination: combinationOf(x.themes), before: x.before, after: x.after }));

function repairOf(x) {
  if (x.proposals?.length) {
    return {
      type: 'choice',
      options: x.proposals.filter(y => !y.why).map(({ id, fix }) => ({ id, fix, pictures: [] })),
      discarded: x.proposals.filter(y => y.why).map(({ id, fix, why }) => ({ id, fix, why })),
    };
  }
  if (x.why) return { type: 'impossible', fix: x.tried ?? '', why: x.why };
  if (x.fix) return { type: x.ask ? 'proposed' : 'sure', fix: x.fix, pictures: picturesOf(x.pictures) };
  return { type: 'by-hand' };
}

export const faultOf = x => ({
  id: x.id, from: x.from ?? 'penpot-cli', file: fileOf(x['file-id'], x.file), page: x.page ?? '', layer: { id: x['layer-id'] ?? '', path: x.layer ?? '' }, kind: x.kind, problem: x.problem, repair: repairOf(x),
});

/** `asked`: how many files were asked for. */
export function faultsOutcome({ faults, failed: bad }, names, asked) {
  const none = notLooked(bad, names);
  if (none.length && none.length === asked) return failed('no file could be looked at', none.map(x => `${x.file.name}: ${x.why}`));
  return complete({ faults: faults.map(faultOf) }, none);
}
