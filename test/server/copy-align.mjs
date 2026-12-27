// Penpot forgets that a person aligned a text of a copy, and its update gives it the alignment of the component without a word.
import assert from 'node:assert/strict';
import { does, run } from './program.mjs';
import { proof } from './proofs.mjs';
import { layers, project } from './server.mjs';

const paragraph = text => text.content.children[0].children[0];

export const copyAlign = () => proof('an update keeps the alignment of the texts of the copies', async () => {
  run(['create', project, 'Fields']); run(['create', project, 'Uses fields']);
  const lib = `${project}/Fields`, uses = `${project}/Uses fields`;
  does(lib, [
    { op: 'board', page: 'Page 1', as: '$field', name: 'Field', width: 200, height: 40, fills: ['#ffffff'] },
    { op: 'layout', id: '$field', type: 'flex', layout: { 'layout-flex-dir': 'row' } },
    { op: 'text', to: '$field', as: '$value', name: 'value', text: '10.00', fontSize: '14' }, { op: 'component', id: '$field', as: '$f' },
  ]);
  run(['publish', lib]); run(['link', uses, lib]);
  does(uses, [{ op: 'copy', component: 'Field', library: 'Fields', page: 'Page 1', name: 'price', x: 0, y: 0 }, { op: 'copy', component: 'Field', library: 'Fields', page: 'Page 1', name: 'code', x: 0, y: 100 }]);
  const value = async (file, of) => { const all = await layers(file), box = of && all.find(l => l.name === of); return all.find(l => l.name === 'value' && (!of || l.parentId === box.id)) };
  does(uses, [{ op: 'set', id: (await value(uses, 'price')).id, align: 'right' }]);
  assert.equal(paragraph(await value(uses, 'price')).textAlign, 'right', 'a person aligns it');
  does(lib, [{ op: 'set', id: (await value(lib)).id, fontSize: '18' }]); // and with it, the files that use it take it
  const now = paragraph(await value(uses, 'price'));
  assert.equal(now.textAlign, 'right', 'after the update');
  assert.equal(now.children[0].fontSize, '18', 'what changed in the component reaches it');
  assert.equal(paragraph(await value(uses, 'code')).textAlign, 'left');
});
