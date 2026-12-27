// `picture --language`: the words come from the extension that keeps them, and what a person is told. No server is asked.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import test from 'node:test';
import { about, textsIn } from '../../cli/extensions/languages.mjs';
import { checked } from '../../cli/extensions/shape.mjs';

const base = { api: 1, version: '1.0.0', summary: 'Words', read: async ({ page }) => page('return 1') };
const words = checked({ ...base, name: 'words', translations: { languages: read => Object.keys(read), texts: (read, language) => [{ id: 'a', runs: [{ text: read[language], like: 0 }] }, { id: 'b', left: 'without a translation' }] } });
const notes = checked({ ...base, name: 'notes' });
const c = read => ({ ask: async request => { assert.equal(request.dry, true, 'reading never writes'); return { returned: read }; } });

test('the texts are the ones of the extension that has that language', async () => {
  const [said, left] = await textsIn(c({ en: 'Pay now', es: 'Pagar ahora' }), [notes, words], 'file', 'es');
  assert.equal(said.runs[0].text, 'Pagar ahora');
  assert.equal(left.left, 'without a translation');
});

test('a language that there is not, or nobody that keeps them, is refused', async () => {
  await assert.rejects(textsIn(c({ en: '', es: '' }), [words], 'file', 'fr'), /no language "fr"; there are: en, es/);
  await assert.rejects(textsIn(c(null), [words], 'file', 'fr'), /it has none/);
  await assert.rejects(textsIn(c({}), [notes], 'file', 'es'), /no extension keeps translations; there are: notes/);
  await assert.rejects(textsIn(c({}), [], 'file', 'es'), /no extension keeps translations\. /);
});

test('an extension with half of its translations is not right', () => {
  assert.throws(() => checked({ ...base, name: 'half', translations: { languages: () => [] } }), /`languages` and `texts`/);
  assert.throws(() => checked({ ...base, read: undefined, name: 'blind', translations: words.translations }), /no `read`/);
});

test('it says what stays as it is and what does not fit', () => {
  const answer = { left: [{ board: 'Payment', words: 'Do you\nneed help?', why: 'without a translation' }], unfit: [{ board: 'Payment', words: 'Pagar ahora' }] };
  assert.deepEqual(about(answer, 'es'), [
    '1 texts stay as they are, without words in "es":', '  Payment > "Do you need help?": without a translation',
    '1 texts do not fit in "es":', '  Payment > "Pagar ahora"',
  ]);
  assert.deepEqual(about({}, undefined), []);
});

test('it does not go with a folder with a design', () => {
  const design = path.join(import.meta.dirname, '..', 'fixtures', 'design');
  const r = spawnSync(process.execPath, [path.join(import.meta.dirname, '..', '..', 'cli', 'main.mjs'), 'picture', 'Design', 'button', '--language', 'es', '--design', design], { encoding: 'utf8' });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /does not go with --design/);
});
