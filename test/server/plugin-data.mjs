// What a plugin keeps is written only over what was read.
import assert from 'node:assert/strict';
import { does } from './program.mjs';
import { proof } from './proofs.mjs';
import { layer, screens } from './server.mjs';

const data = (id, value, was) => ({ op: 'plugin-data', id, namespace: 'notes', key: 'note', value, ...(was !== undefined && { was }) });

export const pluginData = () => proof('the data of a plugin is written only over the value that was read', async () => {
  does(screens, [{ op: 'board', page: 'Page 1', as: '$noted', name: 'Noted', x: 3000, y: 0, width: 50, height: 50 }]);
  const { id } = await layer(screens, 'Noted');
  const saved = async () => Object.values((await layer(screens, 'Noted')).pluginData ?? {}).map(kept => Object.values(kept)).flat();
  does(screens, [data(id, 'one', null)]);
  does(screens, [data(id, 'two', 'one')]);
  for (const was of ['one', null]) assert.match(JSON.stringify(does(screens, [data(id, 'three', was)], { code: 2 })), /has another value than the one that was read/);
  assert.deepEqual(await saved(), ['two']);
  does(screens, [data(id, null, 'two')]);
  assert.deepEqual((await layer(screens, 'Noted')).pluginData ?? {}, {}, 'nothing of the plugin is left, not even its name');
});
