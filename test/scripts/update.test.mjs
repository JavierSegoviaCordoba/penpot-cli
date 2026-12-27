import assert from 'node:assert/strict';
import test from 'node:test';
import { wholeCommit } from '../../scripts/update/commits.mjs';
import { exact, plan } from '../../scripts/update/plan.mjs';

const sha = digit => digit.repeat(40), layer = digit => `sha256:${digit.repeat(64)}`;
const texts = {
  'scripts/penpot/pins.mjs': `export const penpot = { version: '1.0.0', commit: '${sha('1')}' };
export const image = { layer: '${layer('1')}' };
export const libraries = [
  { to: 'one', url: 'https://github.com/example/one', commit: '${sha('2')}', paths: ['/src/'] },
  { to: 'two', url: 'https://github.com/example/one-more', commit: '${sha('3')}', paths: ['/src/'] },
];\n`,
  'shadow-cljs.edn': ';; The ones of Penpot 1.0.0.\n[[same "1.0"]\n [org.example/same "1.0"]]\n',
  'package.json': '{ "dependencies": { "left": "1.0.0", "right": "github:example/right#1.0.0" } }\n',
  'README.md': 'It needs Penpot 1.0.0. Node 24.\n',
  NOTICE: 'Penpot 1.0.0 and penpotapp/exporter 1.0.0. It\n',
};
const to = { version: '1.1.0', commit: sha('a') }, read = file => texts[file];
const ask = (file, name, version, more) => ({ file, name, now: version, wants: { version }, ...more });

test('all that is only a number is written, and nothing else', () => {
  const asks = [
    ask('scripts/penpot/pins.mjs', 'example/one', sha('b'), { url: 'https://github.com/example/one' }),
    ask('shadow-cljs.edn', 'same/same', '1.1'), ask('package.json', 'left', '^1.2.0'), ask('package.json', 'right', 'example/right#1.1.0'),
  ];
  const { files, left } = plan({ to, image: { layer: layer('c') }, asks, read });
  assert.deepEqual(left, []);
  const swaps = {
    'scripts/penpot/pins.mjs': [["'1.0.0'", "'1.1.0'"], [sha('1'), sha('a')], [layer('1'), layer('c')], [sha('2'), sha('b')]],
    'shadow-cljs.edn': [['Penpot 1.0.0', 'Penpot 1.1.0'], ['[same "1.0"]', '[same "1.1"]']],
    'package.json': [['"left": "1.0.0"', '"left": "1.2.0"'], ['right#1.0.0', 'right#1.1.0']],
    'README.md': [['1.0.0', '1.1.0']], NOTICE: [['Penpot 1.0.0', 'Penpot 1.1.0'], ['exporter 1.0.0', 'exporter 1.1.0']],
  };
  for (const [file, list] of Object.entries(swaps)) assert.equal(files.get(file), list.reduce((text, [a, b]) => text.replace(a, b), texts[file]), file);
});

test('a second time there is nothing to write', () => {
  const image = { layer: layer('c') }, { files } = plan({ to, image, asks: [], read });
  const again = plan({ to, image, asks: [], read: file => files.get(file) ?? texts[file] });
  assert.deepEqual([again.files.size, again.written, again.left], [0, [], []]);
});

test('what cannot be known is left and said, and the rest is written', () => {
  const asks = [ask('package.json', 'left', '>=1 <3'), { ...ask('scripts/penpot/pins.mjs', 'example/one', 'abc1234'), wants: { version: null } }];
  const { files, left } = plan({ to, image: { why: 'it is not published' }, asks, read });
  assert.deepEqual(left.map(line => line.split(':')[0]), ['scripts/penpot/pins.mjs', 'package.json', 'scripts/penpot/pins.mjs']);
  assert.match(left[0], /it is not published/);
  assert.ok(files.get('scripts/penpot/pins.mjs').includes(layer('1')));
});

test('a file that is written in another way is an error, not a silent no', () => {
  assert.throws(() => plan({ to, image: { layer: layer('c') }, asks: [], read: file => (file === 'README.md' ? 'It needs a Penpot.' : texts[file]) }), /written by hand/);
});

test('the version for what Penpot asks for', () => {
  for (const [asked, version] of [['1.2.3', '1.2.3'], ['^1.2.3', '1.2.3'], ['2022.04.11-16', '2022.04.11-16'], ['x/y#1.0', 'github:x/y#1.0'], ['1.x', null], ['>=1 <3', null], ['*', null], [null, null]]) assert.equal(exact(asked), version, asked);
});

test('a whole commit, from its first digits', () => {
  const found = new Map([['v1', sha('1')], ['v2', `abc1234${'0'.repeat(33)}`], ['main', `abc1234${'0'.repeat(33)}`], ['other', `abd${'0'.repeat(37)}`]]);
  assert.equal(wholeCommit(found, { version: sha('9') }), sha('9'));
  assert.equal(wholeCommit(found, { version: 'abc1234', tag: 'v2' }), `abc1234${'0'.repeat(33)}`);
  assert.equal(wholeCommit(found, { version: 'abc1234' }), `abc1234${'0'.repeat(33)}`);
  for (const version of ['ab', 'fff0000']) assert.equal(wholeCommit(found, { version }), null, version);
});
