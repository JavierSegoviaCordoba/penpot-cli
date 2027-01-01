// A layer that is new at the start of a component pushes down a drawing that nobody touched, in copies whose text has more lines than the one of the component.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { does, folder, run } from './program.mjs';
import { proof } from './proofs.mjs';
import { layers, project } from './server.mjs';

const layout = (id, direction, more) => ({ op: 'layout', id, type: 'flex', layout: { 'layout-flex-dir': direction, 'layout-gap': { 'row-gap': 16, 'column-gap': 16 }, ...more } });
const sizes = (id, width, height) => ({ op: 'set', id, layout: { ...(width && { 'layout-item-h-sizing': width }), ...(height && { 'layout-item-v-sizing': height }) } });

export const newFirstLayer = () => proof('a new layer at the start of a component leaves each drawing in its box', async () => {
  for (const name of ['Passes', 'Travel']) run(['create', project, name]);
  const library = `${project}/Passes`, travel = `${project}/Travel`;
  run(['publish', library]); run(['link', travel, library]);
  fs.writeFileSync(path.join(folder, 'squares.svg'), '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 160" width="160" height="160"><path d="M0 0h60v60h-60z"/><path d="M100 100h60v60h-60z"/></svg>');
  const screen = (name, x, width) => [
    { op: 'board', page: 'Page 1', as: `$${name}`, name, x, y: 1200, width, height: 844 }, layout(`$${name}`, 'column'), sizes(`$${name}`, null, 'auto'),
    { op: 'copy', component: 'Pass', to: `$${name}`, as: `$${name}pass`, name: 'pass' }, sizes(`$${name}pass`, 'fill'),
  ];
  does(library, [
    { op: 'board', page: 'Page 1', as: '$pass', name: 'Pass', x: 0, y: 0, width: 800, height: 500 }, layout('$pass', 'column'), sizes('$pass', null, 'auto'),
    { op: 'text', to: '$pass', as: '$words', name: 'words', fontSize: '20', text: 'Show this code at the entrance of the museum, and keep it until the end of the visit' }, sizes('$words', 'fill'),
    { op: 'board', to: '$pass', as: '$row', name: 'row', width: 800, height: 200 }, layout('$row', 'row', { 'layout-justify-content': 'center' }), sizes('$row', 'fill', 'auto'),
    { op: 'board', to: '$row', as: '$code', name: 'code', width: 200, height: 200, fills: ['#ffffff'] }, { op: 'svg', svg: 'squares.svg', to: '$code', as: '$pattern', name: 'pattern' },
    { op: 'set', id: '$pattern', parentX: 20, parentY: 20, constraints: { h: 'center', v: 'center' } }, { op: 'component', id: '$pass' },
    ...screen('own', 0, 390),
  ]);
  does(travel, [...screen('phone', 0, 390), ...screen('small', 500, 320), ...screen('wide', 1000, 800)]);
  // somebody gave another size to the box or to its row, and then the one of before: for Penpot their place is of the copy from then on
  const touch = async (file, name, piece, sizes) => {
    const all = await layers(file), byId = new Map(all.map(l => [l.id, l])), within = l => l.name === name || (l.parentId !== l.id && byId.has(l.parentId) && within(byId.get(l.parentId)));
    for (const size of sizes) does(file, [{ op: 'set', id: all.find(l => l.name === piece && l.shapeRef && within(l)).id, ...size }]);
  };
  const again = [{ width: 210, height: 210 }, { width: 200, height: 200 }];
  await touch(travel, 'phone', 'code', again); await touch(travel, 'small', 'row', [{ height: 210 }, { height: 200 }]); await touch(library, 'own', 'code', again);

  const look = async () => (await Promise.all([library, travel].map(async file => {
    const all = await layers(file), byId = new Map(all.map(l => [l.id, l]));
    return all.filter(l => l.name === 'pattern' && l.shapeRef).map(l => { const code = byId.get(l.parentId), squares = l.shapes.map(id => byId.get(id)); return { at: ['x', 'y'].map(k => Math.round(l.selrect[k] - code.selrect[k])), squares: squares.map(s => Math.round(s.selrect.y - code.selrect.y)).sort((a, b) => a - b), top: code.selrect.y }; });
  }))).flat();
  const before = await look(); assert.equal(before.length, 4);
  const pass = (await layers(library)).find(l => l.name === 'Pass' && l.mainInstance).id;
  does(library, [{ op: 'board', to: pass, index: 0, name: 'badge', width: 120, height: 44, fills: ['#3355ff'] }]);
  const now = await look();
  assert.deepEqual(now.map(({ at, squares }) => [at, squares]), before.map(({ at, squares }) => [at, squares]), 'each drawing is where it was in its box');
  assert.deepEqual(now.map((x, i) => Math.round(x.top - before[i].top)), [60, 60, 60, 60], 'its box went down with the new layer');
});
