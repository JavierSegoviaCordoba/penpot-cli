import assert from 'node:assert/strict';
import test from 'node:test';
import { newest, order, refs, target } from '../../scripts/changes/versions.mjs';

const sha = digit => digit.repeat(40);
const text = [[sha('1'), 'refs/heads/main'], [sha('2'), 'refs/tags/3.9.0'], [sha('3'), 'refs/tags/3.10.0'], [sha('4'), 'refs/tags/3.10.0^{}'], [sha('5'), 'refs/tags/3.11.0-RC1'], [sha('6'), 'refs/tags/old-thing']].map(x => x.join('\t')).join('\n');

test('the newest release is by number, and not a candidate', () => {
  assert.equal(newest(refs(text)), '3.10.0');
  assert.ok(order('3.9.0', '3.10.0') < 0);
});

test('an annotated tag is the commit that it is about', () => assert.equal(refs(text).get('3.10.0'), sha('4')));

test('the version to look at', () => {
  const found = refs(text), pinned = version => ({ version, commit: sha('9') });
  assert.deepEqual(target(found, pinned('3.9.0')), { version: '3.10.0', commit: sha('4') });
  assert.deepEqual(target(found, pinned('3.11.0-RC1')), pinned('3.11.0-RC1'), 'never an older one');
  assert.deepEqual(target(found, pinned('3.10.0-RC2')), { version: '3.10.0', commit: sha('4') });
  assert.deepEqual(target(found, pinned('3.9.0'), 'main'), { version: 'main', commit: sha('1') });
  assert.throws(() => target(found, pinned('3.9.0'), '9.9.9'), /no version "9\.9\.9"/);
  assert.throws(() => target(new Map(), pinned('3.9.0')), /no release/);
});
