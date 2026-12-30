// A drawing made smaller keeps the thickness of its lines in Penpot: the thin roof of a house of 100 is a blot in one of 20.
import assert from 'node:assert/strict';
import { does, json, run } from './program.mjs';
import { near, proof } from './proofs.mjs';
import { layer, layers, project } from './server.mjs';

export const drawingLines = () => proof('the lines of a drawing go with its size: swap, update and fixes', async () => {
  run(['create', project, 'Drawings']); run(['create', project, 'Uses drawings']);
  const lib = `${project}/Drawings`, uses = `${project}/Uses drawings`;
  const line = [{ strokeColor: '#112233', strokeWidth: 10 }], stretched = { constraints: { h: 'scale', v: 'scale' } };
  const drawing = (name, as, x) => [
    { op: 'board', page: 'Page 1', as, name, x, y: 0, width: 100, height: 100, fills: ['#ffffff'] },
    { op: 'path', to: as, as: `${as}1`, d: `M${x + 10} 90 L ${x + 50} 10 L ${x + 90} 90`, name: `${name} roof`, strokes: line, ...stretched },
    { op: 'path', to: as, as: `${as}2`, d: `M${x + 5} 95 L ${x + 95} 95 L ${x + 95} 98`, name: `${name} floor`, strokes: line, ...stretched },
    { op: 'group', ids: [`${as}1`, `${as}2`], name: `${name} drawing`, as: `${as}g` }, { op: 'set', id: `${as}g`, ...stretched },
    { op: 'component', id: as, as: `${as}c` },
  ];
  does(lib, [
    ...drawing('House', '$house', 0), ...drawing('Tower', '$tower', 200),
    { op: 'board', page: 'Page 1', as: '$card', name: 'Card', x: 0, y: 200, width: 20, height: 20, fills: ['#eeeeee'] },
    { op: 'layout', id: '$card', type: 'flex', layout: { 'layout-flex-dir': 'row' } }, { op: 'copy', component: 'House', to: '$card', as: '$photo', name: 'photo' },
    { op: 'set', id: '$photo', layout: { 'layout-item-h-sizing': 'fill', 'layout-item-v-sizing': 'fill' } },
    { op: 'component', id: '$card', as: '$cardc' },
  ]);
  const width = async (file, name, inside) => (await layers(file)).filter(l => l.name === name && Math.abs(l.selrect.width - inside) < 1).map(l => l.strokes[0].strokeWidth);
  // resized by a person or by an operation: it is a fault with one right answer
  assert.deepEqual(await width(lib, 'House roof', 16), [10]);
  const found = json(['fixes', lib], { code: 5 }).faults.filter(f => f.id.includes('line-width'));
  assert.deepEqual([found.length, found[0].repair.fix], [1, 'Use a line of 2']);
  // the colour of the line comes from a token: it stays after the fix
  does(lib, [{ op: 'token-set', name: 'core', on: true }, { op: 'token', set: 'core', name: 'color.roof', type: 'color', value: '#112233' }]);
  const small = async () => (await layers(lib)).find(l => l.name === 'House roof' && Math.abs(l.selrect.width - 16) < 1);
  does(lib, [{ op: 'set', id: (await small()).id, tokens: { 'color.roof': ['stroke-color'] } }]);
  run(['fix', lib, '--only', found[0].id]);
  assert.deepEqual(await width(lib, 'House roof', 16), [2]);
  assert.equal((await small()).appliedTokens.strokeColor, 'color.roof');
  run(['publish', lib]); run(['link', uses, lib]);

  does(uses, [{ op: 'copy', component: 'Card', library: 'Drawings', page: 'Page 1', name: 'trip', x: 0, y: 0 }]);
  does(uses, [{ op: 'swap', id: (await layer(uses, 'photo')).id, component: 'Tower', library: 'Drawings' }]);
  const tower = async () => { const [w] = await width(uses, 'Tower roof', 16); return w };
  near(await tower(), 2);
  does(lib, [{ op: 'set', id: (await layers(lib)).find(l => l.name === 'Tower' && l.mainInstance).id, fills: ['#ffeecc'] }]);
  run(['update', uses]);
  near(await tower(), 2);
  assert.deepEqual(json(['fixes', uses], { code: 5 }).faults.filter(f => f.id.includes('line-width')), []);
});
