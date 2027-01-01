// What a copy says of itself is still there with another variant or another component: names, tokens, sizes, words, the data of plugins and the order.
import assert from 'node:assert/strict';
import { chips, inside } from './chips.mjs';
import { does, run } from './program.mjs';
import { near, proof } from './proofs.mjs';
import { layers, layer } from './server.mjs';

const note = (id, value) => ({ op: 'plugin-data', id, namespace: 'notes', key: 'note', value });
const noteOf = shape => shape.pluginData?.notes?.note;
const tokens = shape => shape.appliedTokens ?? {};

/** A copy on the page with a change of each kind in its pieces. */
async function dressed(file, name) {
  does(file, [{ op: 'copy', component: 'Chips / chip', props: { State: 'Off', Size: 'S' }, page: 'Page 1', x: 600, y: 400, name }]);
  const { all } = await inside(file, name), icon = piece => all[piece].id, glyph = piece => all[`${piece} > glyph`].id;
  does(file, [
    { op: 'set', id: icon('first'), name: 'favourite', tokens: { 'size.icon': ['width', 'height'] } }, { op: 'set', id: glyph('first'), tokens: { 'color.accent': ['stroke-color'] } },
    // the same values as in the component: only the token says that they are of the copy
    { op: 'set', id: icon('second'), tokens: { 'size.same': ['width', 'height'] } }, { op: 'set', id: glyph('second'), tokens: { 'color.same': ['stroke-color'] } },
    { op: 'set', id: icon('label'), text: 'Chosen by Jane Doe' },
    note(all[name].id, 'the chip'), note(icon('first'), JSON.stringify({ beside: icon('label') })), note(glyph('first'), 'its drawing'), note(icon('label'), 'its words'),
  ]);
}

async function isDressed(file, name) {
  const { all, order } = await inside(file, name);
  assert.deepEqual(order, ['favourite', 'second', 'third', 'label']);
  assert.deepEqual([tokens(all.favourite), tokens(all.second)], [{ width: 'size.icon', height: 'size.icon' }, { width: 'size.same', height: 'size.same' }]);
  assert.deepEqual([tokens(all['favourite > glyph']), tokens(all['second > glyph'])], [{ strokeColor: 'color.accent' }, { strokeColor: 'color.same' }]);
  assert.equal(all['favourite > glyph'].strokes[0].strokeColor, '#cc3300');
  near(all.favourite.width, 20); assert.ok(Math.abs(all['favourite > glyph'].width - 16 * 20 / 24) < 0.01, `the drawing is ${all['favourite > glyph'].width} wide in an icon of 20`);
  assert.match(JSON.stringify(all.label.content), /Chosen by Jane Doe/);
  assert.deepEqual([all[name], all['favourite > glyph'], all.label].map(noteOf), ['the chip', 'its drawing', 'its words']);
  assert.deepEqual(JSON.parse(noteOf(all.favourite)), { beside: all.label.id }, 'the note names the layer that is there now');
  return all;
}

export async function keptOnSwitch() {
  let file;
  await proof('another variant keeps what the copy says of each piece, also through one where it does not fit', async () => {
    file = await chips('Chips that change'); await dressed(file, 'dressed');
    // Penpot goes from Off to On by way of the variant most like it, On and S, that has other words
    const before = (await inside(file, 'dressed')).all;
    run(['switch', file, 'dressed', 'State=On,Size=L']);
    const all = await isDressed(file, 'dressed');
    assert.equal(all.dressed.id, before.dressed.id); assert.notEqual(all.label.id, before.label.id);
    assert.equal(all.dressed.fills[0].fillColor, '#aaccee', 'the look of the variant is the one of the component');
    run(['switch', file, 'dressed', 'State=Off,Size=S']); await isDressed(file, 'dressed');
  });

  await proof('another icon keeps the name, the size, the colour and the data of its place', async () => {
    const { all } = await inside(file, 'dressed');
    does(file, [{ op: 'swap', id: all.favourite.id, component: 'Icons / moon' }, { op: 'swap', id: all.third.id, component: 'Icons / sun' }]);
    const now = (await inside(file, 'dressed')).all;
    assert.equal(now.favourite.id, all.favourite.id); assert.notEqual(now.favourite.componentId, all.favourite.componentId);
    near(now.favourite.width, 20); assert.deepEqual(tokens(now.favourite), { width: 'size.icon', height: 'size.icon' });
    assert.deepEqual(tokens(now['favourite > glyph']), { strokeColor: 'color.accent' });
    assert.deepEqual([now.favourite, now['favourite > glyph']].map(noteOf).map(Boolean), [true, true]);
    assert.ok(now.third, 'the name of its place, that nobody had written in the copy');
  });

  await proof('the swapped pieces of a copy are in their order after a change of variant', async () => {
    const before = (await inside(file, 'dressed')).all;
    run(['switch', file, 'dressed', 'State=On,Size=L']);
    const { all, order } = await inside(file, 'dressed');
    assert.deepEqual(order, ['favourite', 'second', 'third', 'label']);
    for (const piece of ['favourite', 'third']) assert.equal(all[piece].componentId, before[piece].componentId);
  });

  await proof('a variant with other words has its own, and it is said', async () => {
    does(file, [{ op: 'copy', component: 'Chips / chip', props: { State: 'Off', Size: 'S' }, page: 'Page 1', x: 600, y: 800, name: 'other words' }]);
    does(file, [{ op: 'set', id: (await inside(file, 'other words')).all.label.id, text: 'Mine' }]);
    assert.match(run(['switch', file, 'other words', 'State=On'], { code: 2 }), /its words go with the new component: "Mine"/);
  });

  await proof('the pieces of a grid have a cell, and stay in it when one of them changes', async () => {
    const pieces = [1, 2, 3].map(n => ({ op: 'copy', component: 'Chips / chip', props: { State: 'Off', Size: 'S' }, to: '$grid', name: `cell ${n}` }));
    const track = kind => ({ op: 'track', id: '$grid', kind, do: 'add', type: 'flex', value: 1 });
    does(file, [{ op: 'board', page: 'Page 1', as: '$grid', name: 'Grid of chips', x: 0, y: 1200, width: 900, height: 200 }, { op: 'layout', id: '$grid', type: 'grid' }, track('column'), track('column'), track('column'), track('row'), ...pieces]);
    const cells = async () => { const all = await layers(file), grid = await layer(file, 'Grid of chips'); return Object.values(grid.layoutGridCells).map(c => [c.column, ...c.shapes.map(id => all.find(l => l.id === id).name)]).sort(); };
    const right = [[1, 'cell 1'], [2, 'cell 2'], [3, 'cell 3']];
    assert.deepEqual(await cells(), right); near((await layer(file, 'cell 3')).x, 600);
    run(['switch', file, 'cell 2', 'State=On,Size=L']);
    assert.deepEqual(await cells(), right);
    assert.deepEqual((await inside(file, 'Grid of chips')).order, ['cell 1', 'cell 2', 'cell 3']);
  });
}
