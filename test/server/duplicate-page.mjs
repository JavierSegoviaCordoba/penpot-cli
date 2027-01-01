// A duplicated page has layers of its own: no id of the first page, and all that names a layer of the page names the new one.
import assert from 'node:assert/strict';
import { does, json, run } from './program.mjs';
import { proof } from './proofs.mjs';
import { ids, layers, project, server } from './server.mjs';

const root = '00000000-0000-0000-0000-000000000000', stranger = '3f1c0000-0000-8000-8000-000000000001';

export const duplicatePage = () => proof('a duplicated page has ids of its own, and what names a layer of it names the new one', async () => {
  run(['create', project, 'Two pages']);
  const file = `${project}/Two pages`, board = (name, as, x, more) => ({ op: 'board', page: 'Page 1', as, name, x, y: 0, width: 200, height: 200, ...more });
  does(file, [
    board('Dot', '$dot', 0), { op: 'rectangle', to: '$dot', name: 'ink', x: 2, y: 2, width: 20, height: 20 }, { op: 'component', id: '$dot', as: '$dotc' },
    board('Chip', '$chip', 300), { op: 'copy', component: '$dotc', to: '$chip', name: 'piece' }, { op: 'component', id: '$chip', as: '$chipc' }, { op: 'to-variants', component: '$chipc', as: '$chips' },
    { op: 'copy', component: '$chipc', page: 'Page 1', x: 0, y: 900, name: 'My chip' },
    board('Home', '$home', 1200), board('Detail', '$detail', 1500), { op: 'layout', id: '$detail', type: 'grid' }, { op: 'rectangle', to: '$detail', name: 'In the grid', width: 10, height: 10 },
    { op: 'rectangle', to: '$home', as: '$go', name: 'Go', x: 1210, y: 10, width: 30, height: 30 }, { op: 'link', id: '$go', action: { type: 'navigate-to', destination: '$detail' } },
    { op: 'link', id: '$go', event: 'mouse-enter', action: { type: 'open-overlay', destination: '$detail', relativeTo: '$home', position: 'center' } }, { op: 'link', id: '$home', action: { type: 'navigate-to', destination: '$chips.second.main' } },
  ]);
  const id = (await layers(file)).reduce((all, layer) => ({ ...all, [layer.name]: layer.id }), {}), note = (where, value) => ({ op: 'plugin-data', ...where, namespace: 'notes', key: 'note', value });
  does(file, [note({ id: id.Go }, JSON.stringify({ to: id.Detail, other: stranger })), note({ page: 'Page 1' }, `starts in ${id.Home}`)]);

  assert.equal(does(file, [{ op: 'duplicate-page', page: 'Page 1', name: 'Page 2', as: '$two' }]).type, 'saved');
  const { data } = await server('get-file', { id: ids[file] }), [first, second] = data.pages.map(page => data.pagesIndex[page]);
  const [old, all] = [first, second].map(page => Object.values(page.objects)), called = name => all.find(layer => layer.name === name);
  assert.equal(second.name, 'Page 2'); assert.equal(all.length, old.length);
  assert.deepEqual(Object.keys(second.objects).filter(one => first.objects[one]), [root]);
  for (const layer of all) {
    assert.equal(second.objects[layer.id], layer);
    for (const named of [layer.parentId, layer.frameId, ...(layer.shapes ?? [])]) assert.ok(second.objects[named], `${layer.name} names a layer that is not in its page`);
  }
  const [click, over] = called('Go').interactions;
  assert.deepEqual([click.destination, over.destination, over.relativeTo], [called('Detail').id, called('Detail').id, called('Home').id]);
  assert.equal(second.objects[called('Home').interactions[0].destination].name, 'Chip', 'also a variant, that Penpot makes again by itself');
  assert.deepEqual(Object.values(called('Detail').layoutGridCells).flatMap(cell => cell.shapes), [called('In the grid').id]);
  assert.deepEqual(JSON.parse(called('Go').pluginData.notes.note), { to: called('Detail').id, other: stranger });
  assert.equal(second.pluginData.notes.note, `starts in ${called('Home').id}`);
  // What follows a component goes on following it: a copy, and what was a component is now a copy of it
  assert.equal(called('My chip').componentId, old.find(layer => layer.name === 'My chip').componentId);
  assert.equal(called('Dot').shapeRef, id.Dot); assert.ok(!called('Dot').mainInstance);
  run(['check', file]);
  // An id says one layer again
  does(file, [{ op: 'set', id: called('Go').id, name: 'Go now' }]);
  assert.deepEqual((await layers(file)).filter(layer => layer.name.startsWith('Go')).map(layer => layer.name).sort(), ['Go', 'Go now']);
  assert.equal(json(['undo']).type, 'saved');
});
