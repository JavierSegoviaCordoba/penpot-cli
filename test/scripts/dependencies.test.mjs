import assert from 'node:assert/strict';
import test from 'node:test';
import { fits, libraries } from '../../scripts/changes/libraries.mjs';
import { newPackages, standIns } from '../../scripts/changes/packages.mjs';
import { version } from './invented.mjs';

const deps = (one, sha, more = '') => `{:deps {org.example/one {:mvn/version "${one}"} ; the "first"
  example/two {:git/tag "v2" :git/sha "${sha}" :git/url "https://github.com/example/two.git"} ${more}}
 :aliases {:dev {:extra-deps {org.example/only-dev {:mvn/version "9"}}}}}`;
const ours = {
  edn: '{:dependencies\n [[org.example/one "1.0.0"]\n  [mine "3"]]\n :builds {:x {:y ["z" "1"]}}}',
  npm: JSON.stringify({ dependencies: { left: '1.2.5', right: 'github:example/right#1.0.0', own: '1.0.0', 'stand-in': 'file:stand-in/x' } }),
  git: [{ url: 'https://github.com/example/two', commit: `abc1234${'0'.repeat(33)}` }],
};
const packages = said => JSON.stringify({ dependencies: said });
const before = version({ 'common/deps.edn': deps('1.0.0', 'abc1234'), 'frontend/package.json': packages({ left: '^1.2.0', right: 'example/right#1.0.0' }) });

test('nothing when the versions are the ones of Penpot', () => assert.deepEqual(libraries(before, before, ours), []));

test('a library with another version, a git one, one that is new and one that is not used any more', () => {
  const after = version({ 'common/deps.edn': deps('1.1.0', 'def5678', 'org.example/three {:mvn/version "3"}'), 'frontend/package.json': packages({ left: '^2.0.0' }) });
  assert.deepEqual(libraries(before, after, ours).map(({ kind, name, now }) => [kind, name, now]), [
    ['changed', 'org.example/one', '1.1.0'], ['changed', 'example/two', 'def5678 (v2)'], ['new', 'org.example/three', '3'], ['changed', 'left', '^2.0.0'], ['gone', 'right', undefined],
  ]);
});

test('a version of ours fits in the one that Penpot asks for', () => {
  for (const [a, b] of [['1.2.3', '1.2.3'], ['1.3.0', '^1.2.3'], ['0.1.4', '^0.1.3'], ['2.0.0-alpha', '2.0.0-alpha']]) assert.ok(fits(a, b), `${a} ${b}`);
  for (const [a, b] of [['1.2.2', '^1.2.3'], ['2.0.0', '^1.2.3'], ['0.2.0', '^0.1.3'], ['1.2.4', '1.2.3'], ['1.1.9', '^1.2.3']]) assert.ok(!fits(a, b), `${a} ${b}`);
});

test('a stand-in without a name that the page uses, and one that nobody requires', () => {
  const page = version({ 'frontend/src/app/a.cljs': '(ns app.a (:require ["@x/keys$default" :as keys] ["@x/words" :as w :refer [cut]]))\n(keys/bind 1)(keys/reset)(w/join)(cut)["not/this" :as z]' });
  const found = standIns(page, new Map([['@x/keys', { default: { bind() {} } }], ['@x/words', { join() {} }], ['@x/old', {}]]));
  assert.deepEqual(found.map(x => [x.kind, x.name, x.file]), [['missing', '@x/keys default.reset', 'stand-in/keys/index.js'], ['missing', '@x/words cut', 'stand-in/words/index.js'], ['gone', '@x/old', 'stand-in/old/index.js']]);
});

test('a package that Penpot did not require before', () => {
  const [a, b] = ['["left" :as l]', '["left/deep" :as d] ["fresh" :as f] ["node:fs" :as fs]'].map(x => version({ 'common/src/app/a.cljs': `(ns app.a (:require ${x}))` }));
  assert.deepEqual(newPackages(a, b, new Set(['left'])).map(x => x.name), ['fresh']);
});
