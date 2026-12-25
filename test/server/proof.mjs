// Every kind of write, against a real Penpot: node test/server/proof.mjs (npm run test:server)
// It makes a project of its own in the server of `penpot-cli login`, with invented files, and deletes it at the end (KEEP=1 leaves it there).
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { deflateSync } from 'node:zlib';
import { WebSocket } from 'undici';
import { account } from '../../cli/account.mjs';

const cli = path.join(import.meta.dirname, '..', '..', 'cli', 'main.mjs');
const project = `penpot-cli proof ${Date.now()}`, folder = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-'));
const library = `${project}/Library`, screens = `${project}/Screens`, more = `${project}/More screens`;

const saved = account(), who = saved.file ? JSON.parse(fs.readFileSync(saved.file, 'utf8')) : { token: process.env.PENPOT_CLI_TOKEN, session: process.env.PENPOT_CLI_SESSION };
/** What the program has no command for, and what it is compared with: the server itself. */
async function server(command, body) {
  const answer = await fetch(`${saved.url}/api/rpc/command/${command}`, { method: 'POST', headers: { 'content-type': 'application/json', accept: 'application/json', ...(who.token ? { authorization: `Token ${who.token}` } : { cookie: who.session }) }, body: JSON.stringify(body) });
  if (!answer.ok) throw new Error(`${command}: ${answer.status} ${(await answer.text()).slice(0, 300)}`);
  return answer.status === 204 ? null : answer.json();
}

/** `breaks` spoils a write on purpose (see write.cljs) and `mb` is the size of the parts of a save; both are taken when the program starts. */
function run(args, { code = 0, breaks, mb } = {}) {
  if (breaks !== undefined || mb) spawnSync(process.execPath, [cli, 'stop']);
  const r = spawnSync(process.execPath, [cli, ...args], { encoding: 'utf8', cwd: folder, env: { ...process.env, PENPOT_CLI_TEST: breaks || '', PENPOT_CLI_MB: mb || '' } });
  assert.equal(r.status, code, `penpot-cli ${args.join(' ')}\n${(r.stdout + r.stderr).slice(0, 1500)}`);
  return r.stdout + r.stderr;
}
const json = (args, options) => JSON.parse(run([...args, '--json'], options));
const near = (value, expected) => assert.ok(Math.abs(value - expected) < 0.001, `${value} is not ${expected}`);
const list = (name, value) => { fs.writeFileSync(path.join(folder, name), JSON.stringify(value)); return name; };
const does = (file, operations, options, ...rest) => json(['do', file, list('operations.json', operations), ...rest], options);
const ids = {};
/** The layers of a file, as the server has them now. */
async function layers(file) {
  ids[file] ??= json(['files']).files.find(f => `${f.project}/${f.name}` === file).id;
  return Object.values((await server('get-file', { id: ids[file] })).data.pagesIndex).flatMap(p => Object.values(p.objects));
}
const layer = async (file, name) => { const found = (await layers(file)).filter(l => l.name === name); assert.equal(found.length, 1, `${found.length} layers "${name}" in ${file}`); return found[0]; };
const revisions = () => Promise.all([library, screens, more].map(async f => { await layers(f); return (await server('get-file', { id: ids[f] })).revn; }));

let wrong = 0, done = 0;
async function proof(name, work) {
  const start = Date.now();
  try { await work(); done += 1; console.log(`ok     ${name} (${((Date.now() - start) / 1000).toFixed(1)} s)`); } catch (error) { wrong += 1; console.log(`WRONG  ${name}\n${error.message}`); }
}

/** A picture of one colour, so that no file of anybody is needed. */
function png(width, height) {
  const table = Array.from({ length: 256 }, (_, n) => { for (let k = 0; k < 8; k += 1) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1; return n >>> 0; });
  const crc = bytes => { let c = 0xffffffff; for (const b of bytes) c = table[(c ^ b) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
  const chunk = (type, bytes) => { const body = Buffer.concat([Buffer.from(type), bytes]), out = Buffer.alloc(body.length + 8); out.writeUInt32BE(bytes.length); body.copy(out, 4); out.writeUInt32BE(crc(body), body.length + 4); return out; };
  const head = Buffer.alloc(13); head.writeUInt32BE(width); head.writeUInt32BE(height, 4); head[8] = 8; head[9] = 2;
  const rows = Buffer.concat(Array.from({ length: height }, () => Buffer.concat([Buffer.from([0]), Buffer.alloc(width * 3, 120)])));
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', deflateSync(rows)), chunk('IEND', Buffer.alloc(0))]);
}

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
    assert.equal(r.state, 'SAVED');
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

  const card = (await layers(library)).find(l => l.name === 'Card' && l.mainInstance);
  const corners = async () => { const all = []; for (const f of [library, screens, more]) all.push(...(await layers(f)).filter(l => l.componentId === card.componentId).map(l => l.r1)); return all; };
  const everywhere = async value => { const all = await corners(); assert.ok(all.length >= 4 && all.every(v => v === value), `corners are ${all.join()}, not ${value}`); };

  await proof('a change in the library reaches its files in the same write', async () => {
    does(library, [{ op: 'set', id: card.id, corners: 21 }]);
    await everywhere(21);
    assert.match(run(['status', '--all', '--project', project]), /UP TO DATE: 2 files, 0 behind/);
  });

  for (const [n, code] of [[1, 2], [2, 3], [3, 3]]) {
    await proof(`the server refuses file ${n} of 3: the library and its files stay as before`, async () => {
      does(library, [{ op: 'set', id: card.id, corners: 22 }], { code, breaks: `refuse:${n}` });
      await everywhere(21);
    });
  }
  run(['stop']);

  await proof('a token of the library reaches its files', async () => {
    does(library, [{ op: 'token', set: 'core', name: 'space.md', value: '20' }]);
    const l = (await layers(screens)).find(x => x.name === 'First card');
    assert.equal(l.layoutPadding.p1, 20);
    run(['check', screens]);
  });

  await proof('a file that somebody has open is not written', async () => {
    if (!who.session) { console.log('       not tried: it needs a `login` with a password'); return; }
    const socket = new WebSocket(`${saved.url.replace(/^http/, 'ws')}/ws/notifications?session-id=${randomUUID()}`, { headers: { cookie: who.session } });
    await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = () => reject(new Error('the notifications do not answer')); });
    socket.send(JSON.stringify(['^ ', '~:type', '~:subscribe-file', '~:file-id', `~u${ids[screens]}`, '~:version', 'x']));
    await new Promise(resolve => setTimeout(resolve, 1000));
    try {
      assert.match(JSON.stringify(does(library, [{ op: 'set', id: card.id, corners: 23 }], { code: 2 })), /open/);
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
    assert.deepEqual(bad.pieces.map(p => p.state), ['good', 'bad']);
    await everywhere(21);
    const good = json(['resume', bad.job, '--fix', list('fix.json', { title: { edits: { 1: { id: title.id, text: 'John Doe' } } } })]);
    await everywhere(24);
    assert.match(run(['find', more, 'John']), /John Doe/);
    run(['undo', good.job]);
    await everywhere(21);
    assert.match(run(['find', more, 'John']), /0 layers/);
    assert.match(run(['history', '--last', '3']), /UNDONE/);
  });

  await proof('the content of a copy, by the names of its layers', async () => {
    const first = await layer(screens, 'First card'), pay = await layer(screens, 'Pay');
    const job = allow => list('content.json', { name: 'content', verify: 'must', allow, pieces: [{ piece: 'copies', file: screens, do: 'reset', resets: [
      { id: first.id, content: [{ layer: 'Title', text: 'John Doe' }] }, { id: pay.id, content: [{ layer: [], values: { State: 'Normal' } }, { layer: 'Label', text: 'Pay 30 euros' }] },
    ] }] });
    // Another variant takes the place and the words that were there go away: refused, until that text is allowed by name.
    assert.match(run(['run', job([])], { code: 2 }), /texts gone with the new component: \["Pay 20 euros now"\]/);
    run(['run', job(['content:Pay 20 euros now'])]);
    const all = await layers(screens);
    assert.ok(all.some(l => l.name === 'Title' && l.parentId === first.id && JSON.stringify(l.content).includes('John Doe')));
    assert.equal((await layer(screens, 'Pay')).opacity ?? 1, 1);
    assert.match(run(['find', screens, 'euros']), /Pay 30 euros/);
    assert.match(run(['run', job([])]), /NOTHING TO CHANGE/);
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
    const { parts } = does(more, await change(0.5), { mb: '0.002' }).written[0];
    assert.ok(parts.length > 1, 'it went in one');
    await all(0.5);
    assert.equal(does(more, await change(0.7), { mb: '0.002', breaks: 'refuse-part:1.2', code: 3 }).state, 'ROLLED BACK');
    await all(0.5);
    run(['stop']);
  });

  await proof('what is not right is refused and nothing is written', async () => {
    const before = await revisions(), id = (await layer(screens, 'Checkout')).id, copy = (await layer(screens, 'First card')).id;
    for (const operations of [
      [], [{ op: 'explode', id }], [{ op: 'set', id, colour: '#fff' }], [{ op: 'set', id, fills: ['red'] }], [{ op: 'set', id, opacity: 3 }], [{ op: 'set', id: randomUUID(), opacity: 1 }],
      [{ op: 'set', id, tokens: { 'no.token': ['fill'] } }], [{ op: 'rectangle', to: copy, name: 'x' }], [{ op: 'move', id, to: id }], [{ op: 'copy', component: 'Nothing', to: id }],
      [{ op: 'set', id, opacity: 0.5 }, { op: 'set', id, opacity: 9 }],
    ]) assert.equal(does(screens, operations, { code: 2 }).state, 'NOTHING WRITTEN');
    assert.match(run(['status', '--all', '--project', 'no such project'], { code: 1 }), /there is no project/);
    assert.match(run(['tree', `${project}/Nothing`], { code: 1 }), /there is no file/);
    assert.deepEqual(await revisions(), before);
  });

  await proof('versions: save, change, restore', async () => {
    run(['save', screens, 'before the change']);
    run(['size', screens, 'Checkout', '500x']);
    const { id } = json(['versions', screens]).versions.find(v => v.label === 'before the change');
    run(['restore', screens, id]);
    near((await layer(screens, 'Checkout')).width, 400);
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
    const seen = async () => (await Promise.all(files.map(file => layer(file, 'Mine')))).map(l => [l.r1 ?? 0, l.height, l.appliedTokens?.height ?? '']);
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
  spawnSync(process.execPath, [cli, 'stop']);
  if (!process.env.KEEP) for (const team of await server('get-teams', {})) for (const p of await server('get-projects', { 'team-id': team.id })) if (p.name === project) await server('delete-project', { id: p.id });
  fs.rmSync(folder, { recursive: true, force: true });
}
console.log(`${done} right, ${wrong} wrong`);
process.exitCode = wrong ? 1 : 0;
