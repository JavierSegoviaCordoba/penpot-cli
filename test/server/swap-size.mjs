// A picture in a frame without layout has the size of its place, also when it is swapped for one of another size, and its drawing goes with it.
import assert from 'node:assert/strict';
import { does, run } from './program.mjs';
import { near, proof } from './proofs.mjs';
import { layer, layers, project } from './server.mjs';

export const swapSize = () => proof('a piece that is swapped in a board without layout has the size and the edges of its place', async () => {
  run(['create', project, 'Posters']);
  const file = `${project}/Posters`, scale = { constraints: { h: 'scale', v: 'scale' } }, edges = { constraints: { h: 'leftright', v: 'topbottom' } };
  const poster = (name, as, x, width, height) => [
    { op: 'board', page: 'Page 1', as, name, x, y: 0, width, height, fills: ['#ffffff'] },
    { op: 'rectangle', to: as, name: `${name} sky`, x, y: 0, width, height, fills: ['#336699'], ...scale },
    { op: 'component', id: as, as: `${as}c` },
  ];
  does(file, [
    ...poster('Beach', '$beach', 0, 200, 100), ...poster('Forest', '$forest', 300, 300, 100),
    { op: 'board', page: 'Page 1', as: '$frame', name: 'Frame', x: 0, y: 300, width: 100, height: 60, fills: ['#eeeeee'] },
    { op: 'copy', component: 'Beach', to: '$frame', as: '$one', name: 'one', x: 0, y: 300 }, { op: 'set', id: '$one', width: 100, height: 60, ...edges },
  ]);
  await does(file, [{ op: 'swap', id: (await layer(file, 'one')).id, component: 'Forest' }]);
  const all = await layers(file), frame = all.find(l => l.name === 'Frame'), inside = all.filter(l => l.parentId === frame.id);
  assert.equal(inside.length, 1);
  const [now] = inside, sky = all.find(l => l.parentId === now.id);
  near(now.width, 100); near(now.height, 60); near(now.x, 0); near(now.y, 300);
  assert.deepEqual([now.constraintsH, now.constraintsV], ['leftright', 'topbottom']);
  near(sky.width, 100); near(sky.height, 60);
});
