// The corners of a picture are of the frame where it is: another picture in its place has them too.
import assert from 'node:assert/strict';
import { does, run } from './program.mjs';
import { proof } from './proofs.mjs';
import { layer, layers, project } from './server.mjs';

export const placeCorners = () => proof('a piece that is swapped has the corners of its place, and only those', async () => {
  run(['create', project, 'Photos']); run(['create', project, 'Uses photos']);
  const lib = `${project}/Photos`, uses = `${project}/Uses photos`;
  const picture = (name, as, y, corners) => [
    { op: 'board', page: 'Page 1', as, name, x: 0, y, width: 80, height: 40, fills: ['#336699'], ...(corners && { corners }) }, { op: 'component', id: as, as: `${as}c` },
  ];
  does(lib, [
    { op: 'token-set', name: 'core', on: true }, { op: 'token', set: 'core', name: 'radius.md', type: 'borderRadius', value: '10' },
    { op: 'theme', name: 'Mode/Day', sets: ['core'], on: true },
    ...picture('Lake', '$lake', 0), ...picture('Hill', '$hill', 60), ...picture('Coin', '$coin', 120, 20),
    { op: 'board', page: 'Page 1', as: '$card', name: 'Card', x: 200, y: 0, width: 200, height: 120, fills: ['#ffffff'] },
    { op: 'copy', component: 'Lake', to: '$card', as: '$round', name: 'round', x: 200, y: 0 }, { op: 'set', id: '$round', tokens: { 'radius.md': ['r1', 'r2', 'r3', 'r4'] } },
    { op: 'copy', component: 'Lake', to: '$card', name: 'square', x: 200, y: 60 }, { op: 'component', id: '$card', as: '$cardc' },
  ]);
  run(['publish', lib]); run(['link', uses, lib]);
  does(uses, [{ op: 'copy', component: 'Card', library: 'Photos', page: 'Page 1', name: 'trip', x: 0, y: 0 }]);
  const swap = async (name, component) => does(uses, [{ op: 'swap', id: (await layer(uses, name)).id, component, library: 'Photos' }]);
  const corners = async name => { const s = await layer(uses, name); return [s.r1 ?? 0, s.r4 ?? 0, s.appliedTokens?.r1 ?? null] };
  await swap('round', 'Hill'); // the piece keeps the name of its place
  assert.deepEqual(await corners('round'), [10, 10, 'radius.md'], 'the ones of its place');
  await swap('square', 'Coin');
  assert.deepEqual(await corners('square'), [20, 20, null], 'its place says nothing: the ones of its component');
  does(lib, [{ op: 'set', id: (await layers(lib)).find(l => l.name === 'Hill' && l.mainInstance).id, fills: ['#669933'] }]);
  run(['update', uses]);
  assert.deepEqual(await corners('round'), [10, 10, 'radius.md'], 'after an update');
  assert.doesNotMatch(run(['check', uses], { code: 5 }), /round/); // 5: this file has no theme on
});
