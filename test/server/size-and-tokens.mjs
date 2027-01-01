// A size and tokens in one `set` leave every layer where it is when the page is laid out again, so `mend` has nothing to do.
import assert from 'node:assert/strict';
import { does, json, run } from './program.mjs';
import { near, proof } from './proofs.mjs';
import { layers, project } from './server.mjs';

const token = (name, type, value) => ({ op: 'token', set: 'core', name, type, value }), flex = (id, dir, more) => ({ op: 'layout', id, type: 'flex', layout: { 'layout-flex-dir': dir, ...more } });
const places = async file => Object.fromEntries((await layers(file)).map(l => [l.id, [l.name, l.x, l.y, l.width, l.height]]));

export const sizeAndTokens = () => proof('a size written together with tokens leaves nothing out of place', async () => {
  run(['create', project, 'Sizes']);
  const file = `${project}/Sizes`, kinds = ['row', 'column', 'row-reverse', 'grid', 'none'], names = [];
  const pieces = (to, x, y) => [
    { op: 'rectangle', to, name: 'square', x: x + 5, y: y + 5, width: 20, height: 20, constraints: { h: 'right', v: 'scale' } },
    { op: 'text', to, as: `${to}t`, name: 'words', text: 'Some words that need several lines', fontSize: '14', x: x + 30, y: y + 5, width: 80 }, { op: 'set', id: `${to}t`, growType: 'auto-height' },
    { op: 'board', to, as: `${to}b`, name: 'inside', x: x + 120, y: y + 5, width: 30, height: 30 }, flex(`${to}b`, 'row', { 'layout-align-items': 'center', 'layout-justify-content': 'center' }), { op: 'rectangle', to: `${to}b`, name: 'dot', width: 10, height: 10 },
  ];
  does(file, [{ op: 'token-set', name: 'core', on: true }, token('size.wide', 'sizing', '260'), token('size.high', 'sizing', '140'), token('space.gap', 'spacing', '9'), token('space.pad', 'spacing', '13'),
    ...kinds.flatMap((kind, i) => {
      const as = `$k${i}`, name = `Box ${kind}`, y = i * 500; names.push(name, `Copy ${kind}`);
      return [
        { op: 'board', page: 'Page 1', as, name, x: 0, y, width: 200, height: 100 },
        ...(kind === 'none' ? [] : [kind === 'grid' ? { op: 'layout', id: as, type: 'grid' } : flex(as, kind, { 'layout-align-items': 'center', 'layout-justify-content': 'space-between' })]), ...pieces(as, 0, y),
        ...(kind === 'none' ? [] : [{ op: 'set', id: `${as}b`, layout: { 'layout-item-h-sizing': 'fill', 'layout-item-v-sizing': 'fill' } }]), { op: 'component', id: as, as: `${as}c` },
        // a copy in a board that hugs it
        { op: 'board', page: 'Page 1', as: `${as}o`, name: `Around ${kind}`, x: 600, y, width: 300, height: 200 }, flex(`${as}o`, 'column', { 'layout-align-items': 'end' }), { op: 'set', id: `${as}o`, layout: { 'layout-item-h-sizing': 'auto', 'layout-item-v-sizing': 'auto' } },
        { op: 'copy', component: `${as}c`, to: `${as}o`, name: `Copy ${kind}` }, { op: 'rectangle', to: `${as}o`, name: 'after', width: 40, height: 10 },
      ];
    })]);
  const copies = async () => (await layers(file)).filter(l => names.includes(l.name) && l.name.startsWith('Copy'));
  for (const [change, size] of [
    [{ width: 260, height: 140, tokens: { 'size.wide': ['width'], 'size.high': ['height'] } }, [260, 140]],
    [{ width: 300, height: 160, tokens: { 'space.gap': ['row-gap', 'column-gap'], 'space.pad': ['p1', 'p2', 'p3', 'p4'] } }, [300, 160]],
    [{ width: 240, tokens: { 'size.high': ['height'], 'space.gap': ['p2', 'p4'] } }, [240, 140]],
  ]) {
    const spaces = Object.keys(change.tokens).some(name => name.startsWith('space')), chosen = (await copies()).filter(l => l.layout || !spaces);
    assert.equal(does(file, chosen.map(l => ({ op: 'set', id: l.id, ...change }))).type, 'saved');
    for (const { id } of chosen) { const now = (await copies()).find(l => l.id === id); near(now.width, size[0]); near(now.height, size[1]); }
    const after = await places(file);
    json(['mend', file]); // with nothing out of place it leaves all as it is
    const again = await places(file);
    for (const [id, [name, ...box]] of Object.entries(after)) box.forEach((value, i) => assert.ok(Math.abs(value - again[id][i + 1]) < 0.02, `${name} was at ${box}, and laid out again it is at ${again[id].slice(1)}`));
  }
});

export const oneSide = () => proof('the width of a board that hugs what it has inside leaves its height, and the token of it', async () => {
  run(['create', project, 'One side']);
  const file = `${project}/One side`, called = async name => (await layers(file)).find(l => l.name === name);
  does(file, [{ op: 'token-set', name: 'core', on: true }, token('size.high', 'sizing', '40'),
    { op: 'board', page: 'Page 1', as: '$hugs', name: 'Hugs', x: 0, y: 0, width: 300, height: 100 }, flex('$hugs', 'column'), { op: 'set', id: '$hugs', layout: { 'layout-item-v-sizing': 'auto' } },
    { op: 'board', to: '$hugs', as: '$in', name: 'piece', width: 100, height: 40 }, { op: 'set', id: '$in', tokens: { 'size.high': ['height'] } }]);
  const piece = (await called('piece')).id;
  does(file, [{ op: 'set', id: (await called('Hugs')).id, width: 260 }, { op: 'set', id: piece, width: 80 }]);
  assert.equal((await called('piece')).appliedTokens?.height, 'size.high');
  does(file, [{ op: 'set', id: piece, height: 90 }]);
  const now = await called('Hugs'); assert.deepEqual([now.layoutItemVSizing, Math.round(now.width), Math.round(now.height)], ['auto', 260, 90]);
});
