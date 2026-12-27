// A margin of one side only, without its kind said: the renderer of the page uses the four sides, and the old engine only two.
import { does, run } from './program.mjs';
import { near, proof } from './proofs.mjs';
import { layer, project } from './server.mjs';

export const oneSideMargin = () => proof('a token of a size leaves a layer with a margin of one side where it is', async () => {
  run(['create', project, 'Notices']);
  const file = `${project}/Notices`, across = { 'layout-item-h-sizing': 'fill', 'layout-item-v-sizing': 'auto' };
  does(file, [
    { op: 'token-set', name: 'core', on: true },
    { op: 'token', set: 'core', name: 'size.picture', type: 'sizing', value: '80' },
    { op: 'theme', name: 'Mode/Day', sets: ['core'], on: true },
    { op: 'board', page: 'Page 1', as: '$notice', name: 'Notice', width: 300, height: 400 },
    { op: 'layout', id: '$notice', type: 'flex', layout: { 'layout-flex-dir': 'column' } },
    { op: 'board', to: '$notice', as: '$head', name: 'head', width: 300, height: 60 },
    { op: 'layout', id: '$head', type: 'flex', layout: { 'layout-flex-dir': 'row', 'layout-align-items': 'end' } },
    { op: 'set', id: '$head', layout: across },
    { op: 'rectangle', to: '$head', name: 'title', width: 100, height: 60, fills: ['#112233'] },
    { op: 'rectangle', to: '$head', as: '$badge', name: 'badge', width: 20, height: 20, fills: ['#cc2222'] },
    { op: 'set', id: '$badge', layout: { 'layout-item-margin': { m3: 8 } } },
    { op: 'rectangle', to: '$notice', name: 'picture', width: 300, height: 120, fills: ['#cccccc'] },
  ]);
  const top = async () => (await layer(file, 'badge')).selrect.y - (await layer(file, 'head')).selrect.y;
  near(await top(), 32);
  does(file, [{ op: 'set', id: (await layer(file, 'picture')).id, tokens: { 'size.picture': ['height'] } }]);
  near((await layer(file, 'picture')).selrect.height, 80);
  near(await top(), 32);
});
