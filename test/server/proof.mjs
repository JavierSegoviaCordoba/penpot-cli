// Every kind of write, against a real Penpot: node test/server/proof.mjs (npm run test:server)
// It makes a project of its own in the server of `penpot-cli login`, with invented files, and deletes it at the end (KEEP=1 leaves it there).
import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { WebSocket } from 'undici';
import { png } from './png.mjs';
import { clean, does, folder, json, leave, list, offline, outcomeOf, plain, run, runAsync } from './program.mjs';
import { copyAlign } from './copy-align.mjs';
import { cutWrites } from './cut-writes.mjs';
import { drawingLines } from './drawing-lines.mjs';
import { duplicatePage } from './duplicate-page.mjs';
import { keptOnSwitch } from './kept-on-switch.mjs';
import { newFirstLayer } from './new-first-layer.mjs';
import { oneSideMargin } from './one-side-margin.mjs';
import { ownPlaces } from './own-places.mjs';
import { placeCorners } from './place-corners.mjs';
import { pluginData } from './plugin-data.mjs';
import { oneSide, sizeAndTokens } from './size-and-tokens.mjs';
import { swapSize } from './swap-size.mjs';
import { finish, near, NotTried, proof } from './proofs.mjs';
import { deleteProject, download, ids, layer, layers, library, more, project, revisions, saved, screens, server, who } from './server.mjs';

try {
  await proof('three files, a library and its links', async () => {
    run(['create', project, 'Library', '--new-project']);
    for (const name of ['Screens', 'More screens']) run(['create', project, name]);
    run(['publish', library]);
    for (const file of [screens, more]) run(['link', file, library]);
  });

  await proof('tokens, a theme, components and variants in the library', async () => {
    const r = does(library, [
      { op: 'token-set', name: 'core', on: true },
      { op: 'token', set: 'core', name: 'color.primary', type: 'color', value: '#2255cc' },
      { op: 'token', set: 'core', name: 'color.surface', type: 'color', value: '#ffffff' },
      { op: 'token', set: 'core', name: 'space.md', type: 'spacing', value: '16' },
      { op: 'token', set: 'core', name: 'radius.md', type: 'borderRadius', value: '8' },
      { op: 'token-set', name: 'dark' },
      { op: 'token', set: 'dark', name: 'color.surface', type: 'color', value: '#101820' },
      { op: 'theme', name: 'Mode/Day', sets: ['core'], on: true },
      { op: 'theme', name: 'Mode/Night', sets: ['core', 'dark'] },
      { op: 'board', page: 'Page 1', as: '$button', name: 'Button', width: 120, height: 40, fills: ['#2255cc'] },
      { op: 'layout', id: '$button', type: 'flex', layout: { 'layout-flex-dir': 'row', 'layout-align-items': 'center', 'layout-justify-content': 'center' } },
      { op: 'set', id: '$button', tokens: { 'color.primary': ['fill'], 'space.md': ['p2', 'p4'], 'radius.md': ['r1', 'r2', 'r3', 'r4'] } },
      { op: 'text', to: '$button', as: '$label', name: 'Label', text: 'Button', fontSize: '16', fills: ['#ffffff'] },
      { op: 'set', id: '$button', layout: { 'layout-item-h-sizing': 'auto', 'layout-item-v-sizing': 'auto' } },
      { op: 'component', id: '$button', as: '$b' },
      { op: 'to-variants', component: '$b', as: '$set' },
      { op: 'property', id: '$set', rename: [0, 'State'] },
      { op: 'property', component: '$b', value: { State: 'Normal' } },
      { op: 'property', component: '$set.second', value: { State: 'Pressed' } },
      { op: 'set', id: '$set.second.main', opacity: 0.6 },
      { op: 'board', page: 'Page 1', as: '$card', name: 'Card', x: 400, y: 0, width: 300, height: 120 },
      { op: 'layout', id: '$card', type: 'flex', layout: { 'layout-flex-dir': 'column', 'layout-gap': { 'row-gap': 8, 'column-gap': 8 } } },
      { op: 'set', id: '$card', tokens: { 'color.surface': ['fill'], 'space.md': ['p1', 'p2', 'p3', 'p4'], 'radius.md': ['r1', 'r2', 'r3', 'r4'] } },
      { op: 'text', to: '$card', name: 'Title', text: 'Title', fontSize: '20', fills: ['#112233'] },
      { op: 'rectangle', to: '$card', name: 'Line @own: width', width: 200, height: 2, fills: ['#cccccc'] },
      { op: 'component', id: '$card', as: '$c' },
    ]);
    assert.equal(r.type, 'saved');
    assert.deepEqual(json(['components', library]).components.map(c => c.name).sort(), ['Button', 'Button', 'Card']);
    assert.equal((await layer(library, 'Card')).r1, 8);
  });

  await proof('screens with copies of the library', async () => {
    for (const [file, name] of [[screens, 'Checkout'], [more, 'Receipt']]) {
      does(file, [
        { op: 'tokens-from', library: 'Library' },
        { op: 'board', page: 'Page 1', as: '$screen', name, width: 360, height: 640, fills: ['#f4f4f4'] },
        { op: 'layout', id: '$screen', type: 'flex', layout: { 'layout-flex-dir': 'column', 'layout-gap': { 'row-gap': 16, 'column-gap': 16 } } },
        { op: 'copy', component: 'Card', to: '$screen', name: 'First card' },
        { op: 'copy', component: 'Card', to: '$screen', name: 'Second card' },
        { op: 'copy', component: 'Button', props: { State: 'Normal' }, to: '$screen', name: 'Pay' },
      ]);
    }
    assert.equal((await layers(screens)).filter(l => l.componentRoot).length, 3);
    run(['check', screens]);
  });

  await proof('the tokens asked for are there after the last operation', async () => {
    const icon = ['width', 'height'], board = as => [
      { op: 'board', page: 'Page 1', as, name: 'Notes / note', x: 2400, y: as === '$n1' ? 0 : 200, width: 300, height: 60 }, { op: 'layout', id: as, type: 'flex', layout: { 'layout-flex-dir': 'row' } },
      { op: 'set', id: as, tokens: { 'space.icon': ['p1', 'p2', 'p3', 'p4'] }, layout: { 'layout-item-v-sizing': 'auto' } },
      { op: 'copy', component: '$dot', to: as, as: `${as}i`, name: 'icon' }, { op: 'set', id: `${as}i`, tokens: { 'size.icon': icon } },
      { op: 'board', to: as, as: `${as}c`, name: 'close', width: 20, height: 20 }, { op: 'layout', id: `${as}c`, type: 'flex', layout: { 'layout-flex-dir': 'row' } },
      { op: 'set', id: `${as}c`, tokens: { 'size.icon': icon } }, { op: 'copy', component: '$dot', to: `${as}c`, as: `${as}x`, name: 'x' }, { op: 'set', id: `${as}x`, tokens: { 'size.icon': icon } }];
    does(library, [
      { op: 'token', set: 'core', name: 'size.icon', type: 'sizing', value: '20' }, { op: 'token', set: 'core', name: 'space.icon', type: 'spacing', value: '12' },
      { op: 'board', page: 'Page 1', as: '$d', name: 'Icons / dot', x: 2400, y: 400, width: 24, height: 24, proportionLock: true }, { op: 'component', id: '$d', as: '$dot' },
      ...board('$n1'), ...board('$n2'), { op: 'component', id: '$n1', as: '$c1' }, { op: 'component', id: '$n2', as: '$c2' }, { op: 'combine', components: ['$c1', '$c2'], as: '$notes' }]);
    const small = (await layers(library)).filter(l => ['icon', 'close', 'x'].includes(l.name));
    assert.equal(small.length, 6);
    for (const l of small) { assert.deepEqual([l.name, l.appliedTokens?.width, l.appliedTokens?.height], [l.name, 'size.icon', 'size.icon']); near(l.width, 20); near(l.height, 20) }
  });

  await proof('the height of a board leaves what is inside its tokens', async () => {
    run(['create', project, 'Tall']); const file = `${project}/Tall`, column = id => ({ op: 'layout', id, type: 'flex', layout: { 'layout-flex-dir': 'column' } });
    does(file, [
      { op: 'token-set', name: 'core', on: true }, { op: 'token', set: 'core', name: 'size.line', type: 'sizing', value: '1' }, { op: 'token', set: 'core', name: 'size.action', type: 'sizing', value: '48.1' },
      { op: 'board', page: 'Page 1', as: '$row', name: 'Row', x: 600.3, y: 0.7, width: 200, height: 60 }, column('$row'),
      { op: 'board', to: '$row', as: '$line', name: 'line', width: 200, height: 1 }, { op: 'board', to: '$row', as: '$action', name: 'action', width: 80, height: 48.1 },
      { op: 'set', id: '$line', tokens: { 'size.line': ['height'] }, layout: { 'layout-item-h-sizing': 'fill' } }, { op: 'set', id: '$action', tokens: { 'size.action': ['height'] } }, { op: 'component', id: '$row', as: '$r' },
      { op: 'board', page: 'Page 1', as: '$screen', name: 'Screen', x: 0.1, y: 1200.3, width: 400, height: 300 }, column('$screen'),
      { op: 'board', to: '$screen', as: '$body', name: 'body', width: 400, height: 200 }, column('$body'), { op: 'set', id: '$body', layout: { 'layout-item-h-sizing': 'fill', 'layout-item-v-sizing': 'fill' } },
      { op: 'copy', component: '$r', to: '$body', name: 'row' },
    ]);
    does(file, [{ op: 'set', id: (await layer(file, 'Screen')).id, height: 500 }]);
    const inside = (await layers(file)).filter(l => ['line', 'action'].includes(l.name));
    assert.equal(inside.length, 4);
    for (const l of inside) assert.equal(l.appliedTokens?.height, `size.${l.name}`, `${l.name}, ${l.height} high`);
    near((await layer(file, 'Screen')).height, 500);
  });

  await oneSideMargin();

  await proof('a new variant has the values of the one that it copies, and the ones asked', async () => {
    const file = more;
    const values = () => json(['components', file]).components.filter(c => c.name === 'Chips / chip').map(c => Object.values(c.variant).join()).sort();
    does(file, [{ op: 'board', page: 'Page 1', as: '$x', name: 'Chips / chip', x: 1600, y: 0, width: 50, height: 50 }, { op: 'component', id: '$x', as: '$xc' },
      { op: 'to-variants', component: '$xc', as: '$xs' }, { op: 'property', id: '$xs', rename: [0, 'State'] }, { op: 'property', id: '$xs', add: 'Size' },
      { op: 'property', component: '$xc', value: { State: 'On', Size: 'Small' } }, { op: 'property', component: '$xs.second', value: { State: 'Off', Size: 'Small' } },
      { op: 'add-variant', component: '$xc', props: { Size: 'Large' } }]);
    assert.deepEqual(values(), ['Off,Small', 'On,Large', 'On,Small']);
    const one = json(['components', file]).components.find(c => c.name === 'Chips / chip' && Object.values(c.variant).join() === 'On,Large');
    assert.match(JSON.stringify(does(file, [{ op: 'add-variant', component: one.id, props: { Size: 'Small' } }], { code: 2 })), /variant with those values already/);
  });

  await proof('a text, by the name of its layer', async () => {
    const before = await layer(screens, 'Pay');
    run(['text', screens, 'Checkout > Pay > Label', 'Pay 20 euros now']);
    assert.ok((await layer(screens, 'Pay')).width > before.width, 'the button hugs its text');
    assert.match(run(['find', screens, 'euros']), /Pay 20 euros now/);
    assert.match(run(['text', screens, 'Title', 'Which one'], { code: 1 }), /can be 2 layers[\s\S]*(First|Second) card > Title[\s\S]*(First|Second) card > Title/);
  });

  await proof('hide, show, size, token', async () => {
    run(['hide', screens, 'Second card']);
    assert.equal((await layer(screens, 'Second card')).hidden, true);
    run(['show', screens, 'Second card']);
    run(['size', screens, 'Checkout', '400x700']);
    near((await layer(screens, 'Checkout')).width, 400);
    run(['token', screens, 'Checkout', 'color.surface', 'fill']);
    assert.equal((await layer(screens, 'Checkout')).appliedTokens.fill, 'color.surface');
  });

  await proof('--dry writes nothing', async () => {
    const before = await revisions();
    assert.match(run(['text', screens, 'Checkout > Pay > Label', 'Other words', '--dry']), /^DRY RUN: it can be written/);
    assert.deepEqual(await revisions(), before);
  });

  await proof('another variant and another component keep the content', async () => {
    run(['switch', screens, 'Checkout > Pay', 'State=Pressed']);
    assert.equal((await layer(screens, 'Pay')).opacity, 0.6);
    assert.match(run(['find', screens, 'euros']), /Pay 20 euros now/);
    run(['swap', screens, 'Second card', 'Button', 'State=Normal']);
    assert.match(run(['tree', screens, 'Checkout']), /= Button State=Normal/);
  });

  await proof('reset puts back the look and keeps the content', async () => {
    const card = await layer(screens, 'First card'), title = (await layers(screens)).find(l => l.name === 'Title' && l.parentId === card.id);
    does(screens, [{ op: 'set', id: title.id, text: 'Jane Doe', fontSize: '31' }, { op: 'set', id: card.id, corners: 3 }]);
    run(['check', screens], { code: 5 });
    run(['reset', screens, 'odd']);
    run(['check', screens]);
    assert.equal((await layer(screens, 'First card')).r1, 8);
    assert.match(run(['find', screens, 'Jane']), /Jane Doe/);
  });

  await proof('groups, masks, booleans, paths, drawings, pictures and grids', async () => {
    fs.writeFileSync(path.join(folder, 'grey.png'), png(12, 8));
    fs.writeFileSync(path.join(folder, 'arrow.svg'), '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="M6 15L12 9L18 15" fill="none" stroke="#224466" stroke-width="2"/></svg>');
    does(more, [
      { op: 'new-page', name: 'Drawings', as: '$page' },
      { op: 'board', page: 'Drawings', as: '$all', name: 'All', width: 600, height: 400 },
      ...['a', 'b', 'c', 'd'].map((n, i) => ({ op: i % 2 ? 'ellipse' : 'rectangle', to: '$all', as: `$${n}`, name: n, x: 10 + i * 20, y: 10, width: 30, height: 30, fills: ['#33aa55'] })),
      { op: 'mask', ids: ['$a', '$b'], name: 'Mask' },
      { op: 'boolean', ids: ['$c', '$d'], type: 'difference', name: 'Cut' },
      { op: 'path', to: '$all', d: 'M10 100 L 60 100 L 35 150 Z', name: 'Triangle' },
      { op: 'svg', svg: 'arrow.svg', to: '$all', name: 'Arrow' },
      { op: 'rectangle', to: '$all', name: 'Photo', x: 200, y: 10, width: 60, height: 40, fills: [{ image: 'grey.png' }] },
      { op: 'board', to: '$all', as: '$grid', name: 'Grid', x: 300, y: 10, width: 200, height: 100 },
      { op: 'layout', id: '$grid', type: 'grid' },
      { op: 'track', id: '$grid', kind: 'column', do: 'add', type: 'flex', value: 1 },
      { op: 'rectangle', to: '$grid', name: 'In the grid', width: 20, height: 20 },
    ]);
    const names = (await layers(more)).map(l => `${l.type} ${l.name}`);
    for (const name of ['group Mask', 'bool Cut', 'path Triangle', 'frame Grid', 'rect In the grid']) assert.ok(names.includes(name), `there is no ${name}`);
    run(['check', more]);
  });

  await proof('pictures of a board, with another theme', async () => {
    const [day] = json(['picture', screens, 'Checkout', '--out', 'pictures']).pictures;
    assert.deepEqual([...fs.readFileSync(day.path).subarray(0, 4)], [137, 80, 78, 71]);
    const [night] = json(['picture', screens, 'Checkout', '--out', 'night', '--theme', 'Mode/Night']).pictures;
    assert.ok(!fs.readFileSync(day.path).equals(fs.readFileSync(night.path)), 'the theme changes nothing');
  });

  await proof('the update leaves a swapped piece as its place says: hidden, filling it and with its size', async () => {
    run(['create', project, 'Chips']); run(['create', project, 'Uses chips']);
    const lib = `${project}/Chips`, uses = `${project}/Uses chips`, row = id => ({ op: 'layout', id, type: 'flex', layout: { 'layout-flex-dir': 'row' } });
    const chip = (extra, library) => [
      { op: 'board', ...extra, as: '$chip', width: 200, height: 40, fills: ['#dddddd'] }, row('$chip'),
      { op: 'copy', component: 'Check', ...library, to: '$chip', as: '$icon', name: 'icon' }, { op: 'set', id: '$icon', width: 16, height: 16, hidden: true },
      { op: 'copy', component: 'Check', ...library, to: '$chip', as: '$bar', name: 'bar' }, { op: 'set', id: '$bar', layout: { 'layout-item-h-sizing': 'fill' } }];
    does(lib, [
      { op: 'board', page: 'Page 1', as: '$check', name: 'Check', x: 0, y: 0, width: 24, height: 24, fills: ['#eeeeee'] }, { op: 'component', id: '$check', as: '$k' },
      ...chip({ page: 'Page 1', name: 'Chip', x: 0, y: 100 }), { op: 'component', id: '$chip', as: '$c' },
    ]);
    run(['publish', lib]); run(['link', uses, lib]);
    does(uses, [{ op: 'copy', component: 'Chip', library: 'Chips', page: 'Page 1', name: 'status', x: 0, y: 0 }]);
    does(uses, [{ op: 'detach', id: (await layer(uses, 'status')).id }]);
    // the pieces come in with the mark of having been swapped
    does(uses, [{ op: 'replace', id: (await layer(uses, 'status')).id, component: 'Chip', library: 'Chips' }]);
    const pieces = async () => (await layers(uses)).filter(l => ['icon', 'bar', 'Check'].includes(l.name));
    const seen = async () => (await pieces()).map(l => [l.name, !!l.hidden, l.layoutItemHSizing ?? 'fix', Math.round(l.width), Math.round(l.height)]).sort();
    const before = await seen();
    does(lib, [{ op: 'set', id: (await layers(lib)).find(l => l.name === 'Check' && l.mainInstance).id, corners: 7 }]);
    run(['update', uses]);
    assert.deepEqual(await seen(), before);
    assert.ok((await pieces()).every(l => l.r1 === 7), 'what changed in the component reaches it');
    run(['check', uses]);
  });

  await proof('the update leaves a swapped piece the tokens of its margin', async () => {
    run(['create', project, 'Margins']); run(['create', project, 'Uses margins']);
    const lib = `${project}/Margins`, uses = `${project}/Uses margins`;
    does(lib, [
      { op: 'token-set', name: 'core', on: true }, { op: 'token', set: 'core', name: 'space.xs', type: 'spacing', value: '4' },
      { op: 'board', page: 'Page 1', as: '$one', name: 'One', x: 0, y: 0, width: 24, height: 24, fills: ['#eeeeee'] }, { op: 'component', id: '$one', as: '$k1' },
      { op: 'board', page: 'Page 1', as: '$two', name: 'Two', x: 50, y: 0, width: 24, height: 24, fills: ['#cccccc'] }, { op: 'component', id: '$two', as: '$k2' },
      { op: 'board', page: 'Page 1', as: '$row', name: 'Row', x: 0, y: 100, width: 200, height: 40, fills: ['#dddddd'] }, { op: 'layout', id: '$row', type: 'flex', layout: { 'layout-flex-dir': 'row' } },
      { op: 'copy', component: 'One', to: '$row', as: '$status', name: 'status' }, { op: 'set', id: '$status', tokens: { 'space.xs': ['m1'] } }, { op: 'component', id: '$row', as: '$r' },
    ]);
    run(['publish', lib]); run(['link', uses, lib]);
    does(uses, [{ op: 'copy', component: 'Row', library: 'Margins', page: 'Page 1', name: 'line', x: 0, y: 0 }]);
    does(uses, [{ op: 'swap', id: (await layer(uses, 'status')).id, component: 'Two', library: 'Margins' }]);
    // the swap leaves the piece the name of its place
    const piece = async () => (await layers(uses)).find(l => l.name === 'status');
    const margin = async () => { const s = await piece(); return [s.layoutItemMargin?.m1 ?? 0, s.appliedTokens?.m1 ?? null]; };
    assert.deepEqual(await margin(), [4, 'space.xs'], 'after the swap');
    does(lib, [{ op: 'set', id: (await layers(lib)).find(l => l.name === 'Two' && l.mainInstance).id, corners: 7 }]);
    run(['update', uses]);
    assert.deepEqual(await margin(), [4, 'space.xs'], 'after the update');
    assert.equal((await piece()).r1, 7, 'what changed in the component reaches it');
  });

  await placeCorners();

  await swapSize();

  await keptOnSwitch();

  await duplicatePage();

  await sizeAndTokens();

  await oneSide();

  await ownPlaces();

  await newFirstLayer();

  await pluginData();

  await copyAlign();

  await drawingLines();

  await proof('a piece drawn by hand gives its place to a copy of its component, with all that it has', async () => {
    run(['create', project, 'Lists']);
    const file = `${project}/Lists`, column = id => ({ op: 'layout', id, type: 'flex', layout: { 'layout-flex-dir': 'column' } });
    const list_ = (name, extra, rows) => [
      { op: 'board', ...extra, as: '$list', name, width: 200, height: 100, fills: ['#ffffff'] }, column('$list'),
      { op: 'board', to: '$list', as: '$rows', name: 'rows[]', width: 200, height: 100 }, column('$rows'),
      ...rows.map((n, i) => ({ op: 'copy', component: 'Row', to: '$rows', as: `$r${i}`, name: n })),
    ];
    does(file, [
      { op: 'board', page: 'Page 1', as: '$row', name: 'Row', width: 200, height: 30, fills: ['#eeeeee'] }, column('$row'),
      { op: 'text', to: '$row', name: 'Label', text: 'Label', fontSize: '16' },
      { op: 'component', id: '$row', as: '$c' },
      ...list_('List', { page: 'Page 1', x: 300, y: 0 }, ['row 1', 'row 2', 'row 3']),
      { op: 'set', id: '$r2', hidden: true },
      { op: 'set', id: '$list', width: 260 }, ...['$list', '$rows'].map(id => ({ op: 'set', id, layout: { 'layout-item-v-sizing': 'auto' } })),
      { op: 'component', id: '$list', as: '$l' },
      { op: 'board', page: 'Page 1', as: '$home', name: 'Home', x: 700, y: 0, width: 400, height: 400 }, column('$home'),
      { op: 'text', to: '$home', name: 'Before', text: 'Before', fontSize: '16' },
      ...list_('trips @navigate: Home', { to: '$home' }, ['first @data', 'second']),
      { op: 'set', id: '$list', layout: { 'layout-item-h-sizing': 'fill' } },
      { op: 'text', to: '$home', name: 'After', text: 'After', fontSize: '16' },
    ]);
    const label = async (row, words) => { const all = await layers(file), r = all.find(l => l.name === row); does(file, [{ op: 'set', id: all.find(l => l.name === 'Label' && l.parentId === r.id).id, text: words }, { op: 'link', id: r.id, action: { type: 'navigate-to', destination: all.find(l => l.name === 'Home').id } }]); };
    await label('first @data', 'Jane Doe'); await label('second', 'John Doe');
    const loose = await layer(file, 'trips @navigate: Home'), seen = async () => { const all = await layers(file), home = all.find(l => l.name === 'Home'), at = Object.fromEntries(all.map(l => [l.id, l])); return { home, at, now: home.shapes.map(i => at[i]) }; };
    const before = await seen();
    assert.equal(does(file, [{ op: 'replace', id: loose.id, component: 'List' }]).type, 'saved');
    const { at, now } = await seen(), copy = now.find(l => l.name === loose.name), rows = at[copy.shapes[0]].shapes.map(i => at[i]).reverse();
    assert.deepEqual(now.map(l => l.name), before.now.map(l => l.name), 'it is in the same place');
    assert.ok(copy.componentRoot && copy.id !== loose.id && copy.layoutItemHSizing === 'fill');
    near(copy.width, loose.width);
    assert.deepEqual(rows.map(r => [r.name, !!r.hidden, !!r.componentRoot, r.interactions?.length ?? 0]).slice(0, 2), [['first @data', false, false, 1], ['second', false, false, 1]]);
    assert.ok(rows.length === 3 && rows[2].hidden, 'the row that is left over is hidden');
    assert.match(run(['find', file, 'Jane Doe']), /Jane Doe/);
    run(['check', file]);
    // what changes in the components still reaches it
    const main = async name => (await layers(file)).find(l => l.name === name && l.mainInstance);
    does(file, [{ op: 'set', id: (await main('List')).id, corners: 9 }, { op: 'set', id: (await main('Row')).id, corners: 5 }]);
    const after = await seen(); assert.deepEqual([after.at[copy.id].r1, ...rows.map(r => after.at[r.id].r1)], [9, 5, 5, 5]);
    // the place can be chosen
    does(file, list_('one', { to: after.home.id }, ['last']));
    does(file, [{ op: 'replace', id: (await layer(file, 'one')).id, component: 'List', into: { [(await layer(file, 'last')).id]: 'row 3' } }]);
    const chosen = await seen(), one = chosen.now.find(l => l.name === 'one');
    assert.deepEqual(chosen.at[one.shapes[0]].shapes.map(i => [chosen.at[i].name, !!chosen.at[i].hidden]).reverse(), [['row 1', true], ['row 2', true], ['last', false]]);
    // it hugs what is seen, also when the width is fixed and another one
    near(chosen.at[one.id].height, 30); near(chosen.at[one.id].width, 200); assert.equal(chosen.at[one.id].layoutItemVSizing, 'auto');
    // a component with a path keeps its whole name when it is made a set of variants
    does(file, [{ op: 'board', page: 'Page 1', as: '$x', name: 'Cards / card', x: 1200, y: 0, width: 50, height: 50 }, { op: 'component', id: '$x', as: '$xc' }, { op: 'to-variants', component: '$xc', as: '$xs' }]);
    assert.equal(json(['components', file]).components.filter(c => c.name === 'Cards / card').length, 2);
    // four rows do not go in three places: nothing is written
    does(file, list_('many', { to: after.home.id }, ['a', 'b', 'c', 'd']));
    assert.match(JSON.stringify(does(file, [{ op: 'replace', id: (await layer(file, 'many')).id, component: 'List' }], { code: 2 })), /no place for the copy .*d.*it has 3 of them/);
    assert.match(JSON.stringify(does(file, [{ op: 'replace', id: copy.id, component: 'List' }], { code: 2 })), /is a copy already/);
  });

  const card = (await layers(library)).find(l => l.name === 'Card' && l.mainInstance);
  const corners = async () => { const all = []; for (const f of [library, screens, more]) all.push(...(await layers(f)).filter(l => l.componentId === card.componentId).map(l => l.r1)); return all; };
  const everywhere = async value => { const all = await corners(); assert.ok(all.length >= 4 && all.every(v => v === value), `corners are ${all.join()}, not ${value}`); };

  await proof('a change in the library reaches its files in the same write', async () => {
    does(library, [{ op: 'set', id: card.id, corners: 21 }]);
    await everywhere(21);
    const { type, files, notLooked = [] } = json(['status', '--all', '--project', project], { code: [0, 5] }), without = notLooked.map(x => x.file.name);
    assert.deepEqual(files, [], 'none is behind');
    // these two never have a theme on: the values of their tokens cannot be looked at, and that is said
    assert.deepEqual(without.filter(name => !['Uses photos', 'Uses margins'].includes(name)), []);
    assert.equal(type, without.length ? 'partial' : 'complete');
  });

  for (const [n, code] of [[1, 2], [2, 3], [3, 3]]) {
    await proof(`the server refuses file ${n} of 3: the library and its files stay as before`, async () => {
      does(library, [{ op: 'set', id: card.id, corners: 22 }], { code, breaks: `refuse:${n}` });
      await everywhere(21);
    });
  }
  run(['stop']);

  await cutWrites();

  await proof('a token of the library reaches its files', async () => {
    does(library, [{ op: 'token', set: 'core', name: 'space.md', value: '20' }]);
    const l = (await layers(screens)).find(x => x.name === 'First card');
    assert.equal(l.layoutPadding.p1, 20);
    run(['check', screens]);
  });

  await proof('a token with another name keeps the layers that have it', async () => {
    does(library, [{ op: 'token', set: 'core', name: 'space.md', rename: 'spacing.md' }]);
    does(screens, [{ op: 'repoint-tokens', renames: { 'space.md': 'spacing.md' } }]);
    for (const [file, name] of [[library, 'Card'], [screens, 'First card']]) {
      const kept = JSON.stringify(await layer(file, name));
      assert.ok(kept.includes('spacing.md') && !kept.includes('space.md'), kept);
    }
    run(['check', screens]);
  });

  await proof('a file that somebody has open is not written', async () => {
    if (!who.session) throw new NotTried('it needs a `login` with a password');
    const socket = new WebSocket(`${saved.url.replace(/^http/, 'ws')}/ws/notifications?session-id=${randomUUID()}`, { headers: { cookie: who.session } });
    await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = () => reject(new Error('the notifications do not answer')); });
    socket.send(JSON.stringify(['^ ', '~:type', '~:subscribe-file', '~:file-id', `~u${ids[screens]}`, '~:version', 'x']));
    await new Promise(resolve => setTimeout(resolve, 1000));
    try {
      const { code, out } = await runAsync(['do', library, list('operations.json', [{ op: 'set', id: card.id, corners: 23 }]), '--json']);
      assert.equal(code, 2); assert.match(out, /open/);
      await everywhere(21);
    } finally { socket.close(); await new Promise(resolve => setTimeout(resolve, 1500)); }
  });

  await proof('a job of several files, one bad piece, resume and undo', async () => {
    const title = (await layers(more)).find(l => l.name === 'Title');
    const job = list('job.json', { name: 'both', allow: ['texts'], pieces: [
      { piece: 'card', file: library, do: 'ops', ops: [{ op: 'set', id: card.id, corners: 24 }] },
      { piece: 'title', file: more, do: 'edit', edits: [{ id: randomUUID(), text: 'John Doe' }] },
    ] });
    const bad = json(['run', job], { code: 2 });
    assert.deepEqual([bad.type, ...bad.pieces.filter(p => !p.automatic).map(p => p.end.type)], ['job-not-written', 'good', 'bad']);
    await everywhere(21);
    const good = json(['resume', bad.job, '--fix', list('fix.json', { title: { edits: { 1: { id: title.id, text: 'John Doe' } } } })]);
    await everywhere(24);
    assert.match(run(['find', more, 'John']), /John Doe/);
    run(['undo', good.job]);
    await everywhere(21);
    assert.match(run(['find', more, 'John']), /0 layers/);
    assert.match(run(['history', '--last', '3']), /UNDONE/);
  });

  await proof('seven changes, the third fails: nothing is written or, if it is asked for, what does not need it', async () => {
    const boards = Array.from({ length: 3 }, (_, i) => `Seven ${i + 1}`);
    does(more, [{ op: 'new-page', name: 'Seven', as: '$page' }, ...boards.flatMap((name, i) => [
      { op: 'board', page: 'Seven', as: `$${i}`, name, x: i * 200, y: 0, width: 100, height: 100 }, { op: 'rectangle', to: `$${i}`, name: `${name} box`, x: i * 200 + 10, y: 10, width: 8, height: 8 }])]);
    const named = async name => (await layers(more)).find(l => l.name === name), [one, two, three] = await Promise.all([1, 2, 3].map(n => named(`Seven ${n} box`)));
    const file = list('seven.json', { name: 'seven', pieces: [
      { piece: 'first', file: more, do: 'ops', ops: [{ op: 'set', id: one.id, opacity: 0.5 }] },
      { piece: 'second', file: screens, do: 'ops', ops: [{ op: 'new-page', name: 'Second' }, { op: 'board', page: 'Second', name: 'Second board', width: 100, height: 100 }] },
      { piece: 'third', file: more, do: 'ops', ops: [{ op: 'set', id: two.id, opacity: 0.5 }, { op: 'move', id: two.parentId, to: two.parentId }] }, // inside itself
      { piece: 'same layer', file: more, do: 'ops', ops: [{ op: 'set', id: two.id, opacity: 0.4 }] },
      { piece: 'other board', file: more, do: 'ops', ops: [{ op: 'set', id: three.id, opacity: 0.5 }] },
      { piece: 'new layer', file: more, do: 'ops', ops: [{ op: 'rectangle', to: two.parentId, as: '$new', name: 'Seven new', x: 210, y: 30, width: 8, height: 8 }] },
      { piece: 'uses its name', file: more, do: 'ops', ops: [{ op: 'set', id: '$new', opacity: 0.5 }] },
    ] });
    const opacity = async n => (await named(`Seven ${n} box`)).opacity ?? 1;
    const seen = async () => [await opacity(1), await opacity(2), await opacity(3), Boolean(await named('Seven new')), (await layers(screens)).some(l => l.name === 'Second board')];
    const states = r => Object.fromEntries(r.pieces.filter(p => !p.automatic).map(p => [p.name, p.end.type])), before = [1, 1, 1, false, false];
    const none = states(json(['run', file], { code: 2 }));
    assert.deepEqual([none.third, none['same layer']], ['bad', 'not-tried']);
    assert.deepEqual(await seen(), before);
    assert.ok(json(['run', file, '--independent', '--dry'], { code: 6 }).leftOut.some(x => x.piece === 'third'));
    assert.deepEqual(await seen(), before);
    const part = json(['run', file, '--independent'], { code: 6 });
    assert.equal(part.type, 'partly-saved');
    assert.deepEqual(states(part), { first: 'good', second: 'good', third: 'bad', 'same layer': 'not-tried', 'new layer': 'not-tried', 'uses its name': 'not-tried', 'other board': 'good' });
    assert.deepEqual(await seen(), [0.5, 1, 0.5, false, true]);
    run(['undo', part.job]);
    assert.deepEqual(await seen(), before);
  });

  await proof('the words of a copy go with another component only when that is said', async () => {
    const roots = async () => new Set((await layers(screens)).filter(l => l.componentRoot).map(l => l.id));
    const before = await roots();
    does(screens, [{ op: 'copy', component: 'Card', to: (await layer(screens, 'Checkout')).id, name: 'Spare card' }]);
    run(['text', screens, 'Checkout > Spare card > Title', 'John Doe']);
    assert.match(run(['swap', screens, 'Checkout > Spare card', 'Button', 'State=Normal'], { code: 2 }), /its words go with the new component/);
    assert.match(run(['find', screens, 'John Doe']), /John Doe/);
    run(['swap', screens, 'Checkout > Spare card', 'Button', 'State=Normal', '--allow', 'content:John Doe']);
    assert.match(run(['find', screens, 'John Doe']), /0 layers/);
    // the spare copy goes, whatever its name is now
    const spare = [...await roots()].filter(id => !before.has(id));
    assert.equal(spare.length, 1);
    does(screens, [{ op: 'remove', id: spare[0] }]);
    run(['check', screens]);
  });

  await proof('a big save goes in parts of whole boards, all or nothing', async () => {
    const boards = Array.from({ length: 6 }, (_, i) => `Part ${i + 1}`);
    does(more, [{ op: 'new-page', name: 'Boards', as: '$boards' }, ...boards.flatMap((name, i) => [
      { op: 'board', page: 'Boards', as: `$${i}`, name, x: i * 120, y: 0, width: 100, height: 100 },
      ...Array.from({ length: 5 }, (_, n) => ({ op: 'rectangle', to: `$${i}`, name: `${name} ${n}`, x: i * 120 + n * 10, y: 10, width: 8, height: 8, fills: ['#33aa55'] })),
    ])]);
    const mine = async () => (await layers(more)).filter(l => l.type === 'rect' && l.name.startsWith('Part ')), change = async opacity => (await mine()).map(l => ({ op: 'set', id: l.id, opacity }));
    const all = async value => { const seen = (await mine()).map(l => l.opacity ?? 1); assert.equal(seen.length, 30); assert.ok(seen.every(v => v === value), `opacities are ${seen.join()}, not ${value}`); };
    const { parts } = does(more, await change(0.5), { mb: '0.002' }).files[0];
    assert.ok(parts > 1, 'it went in one');
    await all(0.5);
    assert.equal(does(more, await change(0.7), { mb: '0.002', breaks: 'refuse-part:1.2', code: 3 }).type, 'rolled-back');
    await all(0.5);
    // A board that is bigger than one save can be is cut by what it has inside.
    const cut = does(more, await change(0.9), { mb: '0.0008' }).files[0].parts;
    assert.ok(cut > boards.length, `${cut} parts for ${boards.length} boards`);
    await all(0.9);
    assert.equal(does(more, await change(0.7), { mb: '0.0008', breaks: 'refuse-part:1.4', code: 3 }).type, 'rolled-back');
    await all(0.9);
    // The limits only say where to cut: one change that is bigger goes alone, and a file that cannot be cut goes whole.
    assert.equal(does(more, await change(0.8), { mb: '0.0002' }).type, 'saved');
    await all(0.8);
    const { type, files: [whole], notes } = does(more, await change(0.6), { mb: '0.0002', breaks: 'no-cut:1' });
    assert.equal(type, 'saved'); assert.equal(whole.parts, 1, 'it was cut'); assert.match(notes.join(), /went whole/);
    await all(0.6);
    run(['stop']);
  });

  await proof('what is not right is refused and nothing is written', async () => {
    const before = await revisions(), id = (await layer(screens, 'Checkout')).id, copy = (await layer(screens, 'First card')).id;
    for (const operations of [
      [], [{ op: 'explode', id }], [{ op: 'set', id, colour: '#fff' }], [{ op: 'set', id, fills: ['red'] }], [{ op: 'set', id, opacity: 3 }], [{ op: 'set', id: randomUUID(), opacity: 1 }],
      [{ op: 'set', id, tokens: { 'no.token': ['fill'] } }], [{ op: 'rectangle', to: copy, name: 'x' }], [{ op: 'move', id, to: id }], [{ op: 'copy', component: 'Nothing', to: id }],
      [{ op: 'set', id, opacity: 0.5 }, { op: 'set', id, opacity: 9 }],
    ]) assert.equal(does(screens, operations, { code: 2 }).type, 'nothing-written');
    assert.match(run(['status', '--all', '--project', 'no such project'], { code: 1 }), /there is no project/);
    assert.match(run(['tree', `${project}/Nothing`], { code: 1 }), /there is no file/);
    assert.deepEqual(await revisions(), before);
  });

  await proof('versions: save, change, restore', async () => {
    run(['save', screens, 'before the change']);
    run(['size', screens, 'Checkout', '500x']);
    const { id } = json(['versions', screens]).versions.find(v => v.name === 'before the change');
    run(['restore', screens, id]);
    near((await layer(screens, 'Checkout')).width, 400);
  });

  await proof('what looks different since a version, and only that', async () => {
    const at = path.join(folder, 'differences'), diff = (code, from, ...rest) => json(['diff', screens, ...rest, '--from', from, '--out', at], { code });
    does(screens, ['Moved', 'Renamed', 'Painted', 'Hidden'].map((name, i) => ({ op: 'board', page: 'Page 1', name, x: 2000 + 200 * i, y: 0, width: 100, height: 60, fills: ['#336699'] })));
    for (const file of [screens, more]) run(['save', file, 'as I left it']);
    let r = diff(0, 'as I left it');
    assert.deepEqual([r.surprises, r.expected, r.painted, r.equal], [[], [], 0, r.boards]);
    const [moved, renamed, painted, hidden] = await Promise.all(['Moved', 'Renamed', 'Painted', 'Hidden'].map(name => layer(screens, name)));
    does(screens, [{ op: 'set', id: moved.id, x: 5000.3, y: 700 }, { op: 'set', id: renamed.id, name: 'Another name' }, { op: 'set', id: painted.id, fills: ['#336698'] }, { op: 'set', id: hidden.id, hidden: true }, { op: 'board', page: 'Page 1', name: 'Made after', x: 3000, y: 0, width: 50, height: 50, fills: ['#ffffff'] }]);
    r = diff(5, 'as I left it', more);
    const [of, other] = r.files, found = Object.fromEntries(r.surprises.map(b => [b.board.name, b]));
    assert.deepEqual(Object.fromEntries(r.surprises.map(b => [b.board.name, b.type])), { Painted: 'changed', Hidden: 'removed', 'Made after': 'added' });
    assert.deepEqual([found.Painted.pixels, found.Painted.most, found.Painted.box], [6000, 1, { x: 0, y: 0, width: 100, height: 60 }]);
    assert.deepEqual(found.Painted.layers.map(x => [x.id, x.changes]), [[painted.id, ['fills']]]);
    assert.deepEqual([r.surprises.every(b => b.file.id === of.file.id), other.equal], [true, other.boards]);
    const pictures = r.surprises.flatMap(b => (b.type === 'changed' ? [b.before, b.after] : [b.picture])), there = fs.readdirSync(at, { recursive: true }).filter(x => x.endsWith('.png'));
    assert.deepEqual([pictures.length, there.length, pictures.every(x => fs.existsSync(x))], [4, 4, true]);
    assert.match(run(['diff', screens, more, '--from', 'a version of nobody'], { code: 1 }), /has no version/);
    assert.match(run(['diff', screens], { code: 1 }), /--from/);
    does(screens, [moved, renamed, painted, hidden].map(x => ({ op: 'remove', id: x.id })));
  });

  await proof('only what was not expected fails a comparison', async () => {
    const at = path.join(folder, 'expected'), diff = (code, ...expect) => json(['diff', screens, '--from', 'before the pictures', '--expect', expect.join(','), '--out', at], { code });
    does(screens, ['Framed', 'Aside'].map((name, i) => ({ op: 'board', page: 'Page 1', name, x: 2000 + 300 * i, y: 500, width: 200, height: 100, fills: ['#ffffff'] })));
    const [framed, aside] = await Promise.all(['Framed', 'Aside'].map(name => layer(screens, name)));
    does(screens, [{ op: 'rectangle', to: framed.id, name: 'Inside', x: 2010, y: 510, width: 50, height: 50, fills: ['#336699'] }]);
    const inside = await layer(screens, 'Inside');
    // with a shadow the picture is bigger than the board, and it still has to be known where each pixel is
    does(screens, [{ op: 'set', id: framed.id, shadows: [{ style: 'drop-shadow', offsetX: 0, offsetY: 8, blur: 16, spread: 0, color: { color: '#000000', opacity: 0.3 } }] }]);
    run(['save', screens, 'before the pictures']);
    does(screens, [{ op: 'set', id: inside.id, fills: ['#993366'] }]);
    let r = diff(0, `layer:${inside.id}`);
    assert.deepEqual([r.surprises, r.expected.map(b => b.board.name), r.rules[0].layers], [[], ['Framed'], 1]);
    does(screens, [{ op: 'set', id: aside.id, fills: ['#eeeeee'] }]);
    r = diff(5, `layer:${inside.id}`, 'layer:no such name');
    assert.deepEqual([r.surprises.map(b => b.board.name), r.expected.map(b => b.board.name), r.rules[1].layers], [['Aside'], ['Framed'], 0]);
    assert.deepEqual(diff(0, `layer:${inside.id}`, `layer:${aside.id}`).surprises, []);
    // only one screen
    r = json(['diff', screens, '--from', 'before the pictures', '--board', 'Framed', '--expect', `layer:${inside.id}`, '--out', at]);
    assert.deepEqual([r.boards, r.surprises, r.others > 0], [1, [], true]);
    assert.match(run(['diff', screens, '--from', 'before the pictures', '--board', 'No screen', '--out', at], { code: 1 }), /there is no board/);
    does(screens, [{ op: 'rectangle', to: aside.id, name: 'Inside', x: 2310, y: 510, width: 10, height: 10, fills: ['#000000'] }]);
    assert.match(run(['diff', screens, '--from', 'before the pictures', '--expect', 'layer:Inside', '--out', at], { code: 1 }), /can be 2 of them, say its id/);
    does(screens, [{ op: 'set', id: inside.id, x: 2100 }]);
    r = diff(5, `layer:${inside.id}`, `board:${aside.id}`);
    assert.deepEqual(r.surprises.find(b => b.board.name === 'Framed').unexpected.map(x => [x.id, x.changes]), [[inside.id, ['place and size']]]);
    assert.deepEqual(diff(0, `layer:${inside.id}+box`, `board:${aside.id}`).surprises, []);
    // a layer may be expected, and what it paints far from its box is not
    does(screens, [{ op: 'board', to: framed.id, name: 'Holder', x: 2060, y: 560, width: 20, height: 20, fills: [], clip: false }]);
    const holder = await layer(screens, 'Holder');
    does(screens, [{ op: 'rectangle', to: holder.id, name: 'Dot', x: 2062, y: 562, width: 10, height: 10, fills: ['#000000'] }]);
    run(['save', screens, 'before the dot']);
    const dot = await layer(screens, 'Dot');
    does(screens, [{ op: 'set', id: dot.id, x: 2180 }]);
    r = json(['diff', screens, '--from', 'before the dot', '--expect', `layer:${holder.id}`, '--out', at], { code: 5 });
    assert.match(r.surprises[0].why.join(), /different out of the expected layers/);
    does(screens, [framed, aside].map(x => ({ op: 'remove', id: x.id })));
  });

  await proof('the components that changed in a library are expected, and only their copies', async () => {
    const at = path.join(folder, 'updated');
    does(library, [{ op: 'board', page: 'Page 1', as: '$m', name: 'Mark', x: 3000, y: 900, width: 40, height: 40, fills: ['#00aa00'] }, { op: 'component', id: '$m' }]);
    does(screens, [{ op: 'board', page: 'Page 1', as: '$s', name: 'Marked', x: 4000, y: 500, width: 100, height: 100, fills: ['#ffffff'] }, { op: 'copy', component: 'Mark', to: '$s', as: '$k' }, { op: 'set', id: '$k', x: 4030, y: 530 }]);
    run(['update', screens]);
    run(['save', screens, 'before the library']);
    const mark = await layer(library, 'Mark');
    does(library, [{ op: 'set', id: mark.id, fills: ['#aa0000'] }]);
    run(['update', screens]);
    const diff = (code, ...more) => json(['diff', screens, '--from', 'before the library', '--board', 'Marked', '--out', at, ...more], { code });
    diff(5);
    const r = diff(0, '--expect', 'library');
    assert.deepEqual([r.components.map(c => c.name), r.notes, r.surprises, r.expected.length], [['Mark'], [], [], 1]);
  });

  await proof('rename, export, unlink', async () => {
    run(['export', screens, 'screens.penpot']);
    assert.equal(fs.readFileSync(path.join(folder, 'screens.penpot')).toString('latin1', 0, 2), 'PK');
    run(['create', project, 'Empty']);
    run(['rename', `${project}/Empty`, 'Still empty']);
    run(['link', `${project}/Still empty`, library]);
    run(['unlink', `${project}/Still empty`, library]);
    assert.match(run(['files', project]), /Still empty/);
  });

  // --- what Penpot ignores, and the lines of a layer
  await proof('what Penpot takes or not: a layer inside itself, a weight it does not have, the sides of a line', async () => {
    run(['create', project, 'Lines']);
    const file = `${project}/Lines`;
    does(file, [
      { op: 'board', page: 'Page 1', as: '$b', name: 'Box', width: 100, height: 100 },
      { op: 'rectangle', to: '$b', name: 'Frame', width: 20, height: 20, strokes: [{ strokeColor: '#112233', strokeWidth: 3 }] },
      { op: 'text', to: '$b', name: 'Words', text: 'John Doe', fontSize: '16' },
    ]);
    const [box, words, frame] = await Promise.all(['Box', 'Words', 'Frame'].map(n => layer(file, n)));
    assert.match(JSON.stringify(does(file, [{ op: 'move', id: box.id, to: box.id }], { code: 2 })), /Penpot has not put Box in Box/);
    assert.match(JSON.stringify(does(file, [{ op: 'set', id: words.id, fontWeight: '123456' }], { code: 2 })), /not supported/);
    // a thickness for each side is Penpot's own and wins over the one thickness: asked for one, the sides go
    assert.equal(does(file, [{ op: 'set', id: frame.id, strokes: [{ strokeColor: '#445566', strokeWidth: 5, strokeWidthTop: 1, strokeWidthLeft: 2 }] }]).type, 'saved');
    const [line] = (await layer(file, 'Frame')).strokes;
    assert.deepEqual([line.strokeWidth, line.strokeWidthTop, line.strokeWidthLeft, line.strokeWidthRight, line.strokeWidthBottom], [5, 5, 5, 5, 5]);
  });

  // --- faults of the design: fixes, fix, undo and tag
  const mend = `${project}/Mend`, mend2 = `${project}/Mend 2`;
  const dots = async (file, name) => (await layers(file)).filter(l => l.name === name);
  await proof('fixes: a fix for a token of the layer, a fix to ask, faults for a person', async () => {
    for (const name of ['Mend', 'Mend 2']) run(['create', project, name]);
    for (const file of [mend, mend2]) {
      does(file, [
        { op: 'token-set', name: 'core', on: true },
        { op: 'token', set: 'core', name: 'color.brand', type: 'color', value: '#aa3300' },
        { op: 'token', set: 'core', name: 'color.one', type: 'color', value: '#00aa55' },
        { op: 'token', set: 'core', name: 'color.two', type: 'color', value: '#00AA55' },
        { op: 'token', set: 'core', name: 'radius.md', type: 'borderRadius', value: '8' },
        { op: 'theme', name: 'Mode/Day', sets: ['core'], on: true },
        { op: 'board', page: 'Page 1', as: '$panel', name: 'Panel', width: 300, height: 200, fills: ['#ffffff'] },
        { op: 'rectangle', to: '$panel', name: 'Brand dot', width: 20, height: 20, fills: ['#aa3300'] },
        { op: 'rectangle', to: '$panel', name: 'Green dot', width: 20, height: 20, fills: ['#00aa55'] },
        { op: 'rectangle', to: '$panel', as: '$a', name: 'Round dot', width: 20, height: 20, fills: ['#123456'] },
        { op: 'rectangle', to: '$panel', as: '$b', name: 'Round dot', x: 40, width: 20, height: 20, fills: ['#123456'] },
        { op: 'set', id: '$a', tokens: { 'radius.md': ['r1', 'r2', 'r3', 'r4'] } },
        { op: 'set', id: '$b', tokens: { 'radius.md': ['r1', 'r2', 'r3', 'r4'] } },
        // a drawing: its colours are its own, also when one is the colour of a token
        { op: 'path', to: '$panel', d: 'M10 100 L 60 100 L 35 150 Z', name: 'Triangle', fills: ['#aa3300'] },
      ]);
      // The value of a layer that is not its token's any more: only the server can be told, the page does not do it
      const file_ = await server('get-file', { id: ids[file] ??= json(['files']).files.find(f => `${f.project}/${f.name}` === file).id });
      const page = Object.keys(file_.data.pagesIndex)[0];
      await server('update-file', { id: file_.id, revn: file_.revn, vern: file_.vern, sessionId: randomUUID(), changes: (await dots(file, 'Round dot')).map(l => ({ id: l.id, pageId: page, type: 'mod-obj', operations: ['r1', 'r2', 'r3', 'r4'].map(attr => ({ type: 'set', attr, val: 3 })) })) });
    }
    const { faults } = json(['fixes', mend], { code: 5 });
    const by = name => faults.filter(f => f.layer.path.endsWith(name));
    const round = by('Round dot').filter(f => /corners/.test(f.id));
    assert.equal(round.length, 2);
    assert.ok(round.every(f => /^panel-round-dot-corners-[0-9a-f]{6}$/.test(f.id) && f.repair.type === 'sure' && f.repair.fix === 'Use radius.md'), 'two with the same id take the end of the id of their layer');
    const [brand] = by('Brand dot');
    assert.deepEqual([brand.id, brand.repair.fix, brand.repair.type], ['panel-brand-dot-color', 'Use color.brand', 'proposed']);
    const [green] = by('Green dot');
    assert.ok(green.repair.type === 'by-hand' && /color.one, color.two/.test(green.problem), 'two tokens with the colour: a person decides');
    assert.ok(by('Triangle').length === 0, 'the inside of a drawing is not looked at');
    assert.ok(faults.some(f => f.repair.type === 'by-hand' && /Round dot/.test(f.layer.path) && /#123456/.test(f.problem)), 'a colour that no token has');
    assert.match(run(['fixes', mend], { code: 5 }), /ASK +panel-brand-dot-color[\s\S]*FIX +panel-round-dot-corners-/);
    // the files of a folder say the same, with no account and no server
    const dir = await download([mend, mend2]);
    try {
      const folderFaults = outcomeOf(offline(['fixes', 'Mend', '--design', dir, '--json'], 5)).faults;
      assert.deepEqual(folderFaults.map(f => [f.id, f.repair]), faults.map(f => [f.id, f.repair]));
    } finally { leave(dir); }
  });

  await proof('fix: only what has one right answer, --only for the rest, nothing if anything is wrong', async () => {
    const nothing = (...args) => run(['fix', mend, ...args], { code: 2 });
    assert.match(nothing('--only', 'no-such-fault'), /there is no fault "no-such-fault"/);
    assert.match(nothing('--only', 'panel-green-dot-color'), /has no fix, a person decides/);
    assert.match(nothing('--only', 'panel-round-dot-corners'), /can be 2 faults/);
    // --dry looks and writes nothing
    assert.equal(json(['fix', mend, '--dry']).type, 'dry-run');
    assert.equal((await layer(mend, 'Brand dot')).appliedTokens?.fill, undefined);
    // a folder that is not the file any more
    const dir = await download([mend]);
    try {
      does(mend, [{ op: 'set', id: (await layer(mend, 'Green dot')).id, opacity: 0.9 }]);
      assert.match(run(['fix', '--design', dir], { code: 2 }), /has changed since it was downloaded/);
      assert.equal((await dots(mend, 'Round dot'))[0].r1, 3);
    } finally { leave(dir); }
    // two files are one job: if the server refuses the second one, the first goes back
    assert.equal(json(['fix', mend, mend2], { code: 3, breaks: 'refuse:2' }).type, 'rolled-back');
    run(['stop']); // it was started to fail
    for (const file of [mend, mend2]) assert.ok((await dots(file, 'Round dot')).every(l => l.r1 === 3), `${file} changed`);
    // without --only: the sure ones, in both files; the one to ask is left and said
    const r = json(['fix', mend, mend2]);
    assert.equal(r.type, 'saved');
    assert.equal(r.fixed.length, 4);
    assert.equal(r.left.length, 2);
    assert.ok(r.left.every(id => /^panel-brand-dot-color-[0-9a-f]{6}$/.test(id)), 'the same fault in two files has two long ids');
    for (const file of [mend, mend2]) {
      assert.ok((await dots(file, 'Round dot')).every(l => l.r1 === 8 && l.appliedTokens.r1 === 'radius.md'));
      assert.equal((await layer(file, 'Brand dot')).appliedTokens?.fill, undefined, 'a token that only an equal value proposes is not written');
    }
    assert.match(run(['fix', mend, mend2]), /2 fixes left for you to choose[\s\S]*--only <id>/);
    // with --only: a person chose it
    assert.equal(json(['fix', mend, '--only', 'panel-brand-dot-color']).type, 'saved');
    assert.equal((await layer(mend, 'Brand dot')).appliedTokens.fill, 'color.brand');
    assert.equal((await layer(mend2, 'Brand dot')).appliedTokens?.fill, undefined);
    // undo: with no job it is the last one, and it puts back the file that changed
    run(['undo']);
    assert.equal((await layer(mend, 'Brand dot')).appliedTokens?.fill, undefined);
    const mine = json(['history', '--last', '6']).jobs.filter(j => j.end.type === 'saved' && /^[0-9]+-[0-9]+-fix$/.test(j.id));
    assert.equal(mine.length, 1, JSON.stringify(json(['history', '--last', '6']).jobs.map(j => [j.id, j.end])));
    run(['undo', mine[0].id]);
    for (const file of [mend, mend2]) assert.ok((await dots(file, 'Round dot')).every(l => l.r1 === 3), `${file} was not put back`);
  });

  await proof('tag: a name in all the files or in none', async () => {
    const labels = async file => json(['versions', file]).versions.map(v => v.name);
    run(['tag', 'release 1', mend, mend2]);
    for (const file of [mend, mend2]) assert.ok((await labels(file)).includes('release 1'));
    assert.match(run(['tag', 'release 1', mend, mend2], { code: 2 }), /release 1/);
    run(['save', mend2, 'only here']);
    assert.match(run(['tag', 'only here', mend, mend2], { code: 2 }), /only here/);
    assert.ok(!(await labels(mend)).includes('only here'), 'the file that did not have the name got it');
    assert.match(run(['tag', 'release 2', mend, mend2, '--dry']), /DRY RUN/);
    assert.ok(!(await labels(mend)).includes('release 2'));
    // the second file fails: the first one does not keep it
    assert.equal(json(['tag', 'release 3', mend, mend2], { code: 3, breaks: 'refuse-tag:2' }).type, 'rolled-back');
    for (const file of [mend, mend2]) assert.ok(!(await labels(file)).includes('release 3'), `${file} kept release 3`);
    run(['stop']);
  });

  await proof('a design in a folder: the same as the server, with no account, and it says what is missing', async () => {
    const files = [mend, library, more], dir = await download(files);
    try {
      run(['fonts', dir]); // the fonts of the files: the layout of a text needs them
      const folderOf = name => name.split('/').pop();
      for (const [file, command, code = 0] of [[mend, ['tree']], [mend, ['find', 'dot']], [mend, ['layer', 'Brand dot']], [mend, ['tokens']], [more, ['check']], [library, ['components']], [library, ['tokens']]]) {
        const [verb, ...rest] = command;
        const there = plain(run([verb, file, ...rest], { code })), here = plain(offline([verb, folderOf(file), ...rest, '--design', dir], code));
        // JSON keeps the tokens of a set by groups, and not which one of another group goes between them
        const same = text => verb === 'tokens' ? text.split('\n').sort().join('\n') : text;
        assert.equal(same(here), same(there), `${command.join(' ')} of ${folderOf(file)} is not the same in the folder`);
      }
      // a file that is written again is read again
      assert.match(offline(['find', 'Mend', 'Brand dot', '--design', dir]), /1 layers?\b/);
      const where = path.join(dir, `${ids[mend]}.json`);
      fs.writeFileSync(where, fs.readFileSync(where, 'utf8').replaceAll('Brand dot', 'Brand disc'));
      assert.match(offline(['find', 'Mend', 'Brand disc', '--design', dir]), /Brand disc/);
      // what is not there is said
      assert.match(offline(['tree', 'Mend', '--design', path.join(dir, 'nothing')], 1), /files\.json/);
      assert.match(offline(['picture', 'More screens', 'All', '--design', dir, '--out', 'pictures'], 1), /images/);
    } finally { leave(dir); }
  });

  // The program keeps a few files in memory. The library of a job that changes it lives only in the job, and every file must still find its components there.
  await proof('a library that changes, with more files than stay in memory', async () => {
    const names = Array.from({ length: 8 }, (_, i) => `Many ${i + 1}`), files = names.map(name => `${project}/${name}`);
    does(library, [
      { op: 'token', set: 'core', name: 'size.tall', type: 'sizing', value: '64' },
      { op: 'board', page: 'Page 1', as: '$tile', name: 'Tile', x: 800, y: 0, width: 200, height: 40, fills: ['#ffffff'] },
      { op: 'component', id: '$tile', as: '$t' },
    ]);
    const tile = (await layer(library, 'Tile')).id, copies = [];
    for (const [i, file] of files.entries()) {
      run(['create', project, names[i]]);
      run(['link', file, library]);
      does(file, [{ op: 'tokens-from', library: 'Library' }, { op: 'copy', component: 'Tile', page: 'Page 1', as: '$mine', name: 'Mine', tokens: { 'size.tall': ['height'] } }]);
      copies.push(await layer(file, 'Mine'));
      assert.equal(copies[i].appliedTokens.height, 'size.tall');
    }
    const job = (corners, named) => list('many.json', { name: 'many', verify: 'must', pieces: [
      { piece: 'library', file: library, do: 'ops', ops: [{ op: 'set', id: tile, corners }] },
      ...files.slice(0, named).map((file, i) => ({ piece: names[i], file, do: 'reset', resets: [copies[i].id] })),
    ] });
    const seen = async () => (await Promise.all(files.map(file => layer(file, 'Mine')))).map(l => [l.r1 ?? 0, Math.round(l.height * 100) / 100, l.appliedTokens?.height ?? '']);
    const everyOne = value => files.map(() => value);
    // One file is named and the library brings the other seven, where a copy is not like its component: refused.
    assert.match(run(['run', job(12, 1)], { code: 2 }), /NOT RIGHT Many 8/);
    assert.deepEqual(await seen(), everyOne([0, 64, 'size.tall']));
    // All of them are named.
    run(['run', job(12, 8), '--dry']);
    run(['run', job(12, 8)]);
    assert.deepEqual(await seen(), everyOne([12, 40, '']));
    // One is named and the other seven are right.
    does(files[0], [{ op: 'set', id: copies[0].id, tokens: { 'size.tall': ['height'] } }]);
    run(['run', job(20, 1), '--dry']);
    run(['run', job(20, 1)]);
    assert.deepEqual(await seen(), everyOne([20, 40, '']));
  });

  await proof('at the end every copy is like its component', async () => { for (const file of [screens, more]) run(['check', file]); });
} finally {
  clean();
  if (!process.env.KEEP) await deleteProject();
}
finish();
