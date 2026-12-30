// The pictures of boards, and what is missing in them.
import { combinationOf } from './shapes.mjs';

const layerOf = x => ({ id: x.id, name: x.name, type: x.type, x: x.x, y: x.y, width: x.w, height: x.h, text: x.text ?? '', stroke: x.stroke ?? 0 });
const boardOf = x => ({ id: x.id, name: x.name });
const textOf = x => ({ board: x.board, layer: x.id, words: x.words });

export function picturesOutcome(r) {
  const problems = [
    ...(r.unknown ?? []).map(x => ({ type: 'token-without-value', combination: combinationOf(x.themes), token: x.token, why: x.why })),
    ...r.pictures.filter(x => x.incomplete).map(x => ({ type: 'not-painted', board: boardOf(x), why: 'it has a kind of drawing that is not painted' })),
  ];
  const found = {
    pictures: r.pictures.map(x => ({ board: boardOf(x), combination: combinationOf(x.themes), path: x.path, layers: (x.layers ?? []).map(layerOf) })),
    untranslated: (r.left ?? []).map(x => ({ ...textOf(x), why: x.why })),
    unfit: (r.unfit ?? []).map(textOf),
  };
  return problems.length ? { type: 'partial', ...found, problems } : { type: 'complete', ...found };
}
