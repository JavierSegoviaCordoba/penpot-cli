// What is inside of a nested copy goes with it when something above grows, also when that copy has a size of its own and its drawing is not at the place of its component.
import assert from 'node:assert/strict';
import { does, run } from './program.mjs';
import { proof } from './proofs.mjs';
import { layers, project } from './server.mjs';

const column = (id, more) => ({ op: 'layout', id, type: 'flex', layout: { 'layout-flex-dir': 'column', ...more } }), hugs = id => ({ op: 'set', id, layout: { 'layout-item-v-sizing': 'auto' } });

export const ownPlaces = () => proof('a drawing with a place of its own in a nested copy goes with its frame', async () => {
  for (const name of ['Codes', 'Phones']) run(['create', project, name]);
  const library = `${project}/Codes`, phones = `${project}/Phones`;
  run(['publish', library]); run(['link', phones, library]);
  const phone = (name, x) => [{ op: 'board', page: 'Page 1', as: `$${name}`, name, x, y: 1000, width: 390, height: 844 }, column(`$${name}`), hugs(`$${name}`), { op: 'copy', component: 'Ticket', to: `$${name}`, name: 'ticket' }];
  does(library, [
    { op: 'board', page: 'Page 1', as: '$code', name: 'Code', x: 0, y: 0, width: 200, height: 200 },
    { op: 'path', to: '$code', d: 'M20 20 L 180 20 L 180 180 L 20 180 Z', name: 'pattern', fills: ['#111111'], constraints: { h: 'center', v: 'center' } }, { op: 'component', id: '$code', as: '$codes' },
    { op: 'board', page: 'Page 1', as: '$ticket', name: 'Ticket', x: 400, y: 0, width: 390, height: 500 }, column('$ticket', { 'layout-align-items': 'center' }), hugs('$ticket'),
    { op: 'board', to: '$ticket', name: 'above', width: 300, height: 80 }, { op: 'copy', component: '$codes', to: '$ticket', name: 'code' }, { op: 'component', id: '$ticket' }, ...phone('own', 0),
  ]);
  does(phones, [...phone('plain', 0), ...phone('own', 500)]);

  const inside = async (file, board) => {
    const byId = new Map((await layers(file)).map(l => [l.id, l])), phoneBoard = [...byId.values()].find(l => l.name === board), ticket = byId.get(phoneBoard.shapes[0]);
    const code = ticket.shapes.map(id => byId.get(id)).find(l => l.name === 'code'), pattern = byId.get(code.shapes[0]);
    return { code, place: ['x', 'y'].map(k => Math.round(pattern.selrect[k] - code.selrect[k])), top: Math.round(code.selrect.y - ticket.selrect.y) };
  };
  const all = [[phones, 'own', [30, 30]], [library, 'own', [30, 30]], [phones, 'plain', [20, 20]]];
  for (const [file, board] of all.slice(0, 2)) does(file, [{ op: 'set', id: (await inside(file, board)).code.id, width: 220, height: 220 }]);
  const above = (await layers(library)).find(l => l.name === 'above' && !l.shapeRef).id;
  for (const height of [20, 140]) {
    does(library, [{ op: 'set', id: above, height }]);
    for (const [file, board, place] of all) { const now = await inside(file, board); assert.deepEqual([now.place, now.top], [place, height], `${board} in ${file.split('/')[1]}, with ${height} above`); }
  }
});
