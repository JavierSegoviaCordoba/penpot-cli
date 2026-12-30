// A write that is cut, or whose answer is lost, against a real server: at the end all of it is there or nothing is, and that is what is said.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { does, folder, json, run } from './program.mjs';
import { proof } from './proofs.mjs';
import { layer, layers, screens } from './server.mjs';

const script = code => { fs.writeFileSync(path.join(folder, 'script.js'), code); return ['script', screens, 'script.js']; };

export async function cutWrites() {
  let id;
  const opacity = async () => (await layer(screens, 'Cut here')).opacity ?? 1;
  const change = (value, breaks, code) => does(screens, [{ op: 'set', id, opacity: value }], { breaks, code });

  await proof('a write whose answer is lost is saved, and it says so', async () => {
    does(screens, [{ op: 'rectangle', page: 'Page 1', name: 'Cut here', x: 3000, y: 0, width: 50, height: 50, fills: ['#33aa55'] }], { breaks: '' });
    id = (await layer(screens, 'Cut here')).id;
    assert.equal(change(0.9, 'lose-answer:1').type, 'saved');
    assert.equal(await opacity(), 0.9);
  });

  for (const cut of ['die-before-write', 'die-while-write', 'die-after-write']) {
    await proof(`the program ends in the middle (${cut}): the file is as before`, async () => {
      // what the server had taken when it was cut says whether it is put back or it was never there
      const { type } = change(0.4, `${cut}:1`, [2, 3]);
      assert.match(type, /^(nothing-written|rolled-back)$/);
      assert.equal(await opacity(), 0.9);
    });
  }

  await proof('a version that comes back is a write as the others: `undo` puts it back', async () => {
    change(0.5, '');
    run(['save', screens, 'here']);
    change(0.6);
    const { versions } = json(['versions', screens]), { type, job } = json(['restore', screens, versions.find(v => v.name === 'here').id]);
    assert.equal(type, 'saved');
    assert.equal(await opacity(), 0.5);
    run(['undo', job]);
    assert.equal(await opacity(), 0.6);
  });

  await proof('a script says what it loses, and does not wait without end', async () => {
    const card = await layer(screens, 'First card'), hide = `(await layer('${card.id}')).hidden = true;`;
    assert.match(JSON.stringify(json(script(hide), { code: 2 })), /it is hidden/);
    assert.equal(json([...script(hide), '--allow', 'hidden']).type, 'saved');
    run(['undo']);
    const title = (await layers(screens)).find(l => l.name === 'Title' && l.parentId === card.id);
    assert.match(JSON.stringify(json(script(`(await layer('${title.id}')).characters = 'Lost words';`), { code: 2 })), /Lost words/);
    const { type, error } = json(script('await penpot.currentFile.saveVersion("never");'), { code: 2 });
    assert.equal(type, 'nothing-written');
    assert.match(error.message, /does not exist here|nothing has happened|not/);
  });
}
