import assert from 'node:assert/strict';
import test from 'node:test';
import { byHand, copied } from '../../scripts/changes/originals.mjs';
import { used } from '../../scripts/changes/used.mjs';
import { short, version } from './invented.mjs';

const paint = 'frontend/src/app/main/paint.cljs';
const body = '[shape color] (let [old (:fill shape)] (if (= old color) shape (assoc shape :fill color :old old)))';
const before = version({
  [paint]: `(ns app.main.paint)\n(defn same [] 1)\n(defn other [] 1)\n(defn give ${body})\n(defn away ${body.replace('assoc', 'merge')})\n(defn lost [] (println "bye"))`,
  'common/src/app/common/box.cljc': '(ns app.common.box)\n(dm/export app.nothing/x)\n(defn wide [b] (:w b))\n(defn tall [b] (:h b))',
  'common/src/app/common/all.cljc': '(ns app.common.all (:require [app.common.box :as box]))\n(dm/export box/wide)',
});
const after = version({
  [paint]: `(ns app.main.paint)\n;; new comment\n(defn same []\n  1)\n(defn other [] 2)\n(defn put ${body})`,
  'common/src/app/common/moved.cljc': `(ns app.common.moved)\n(defn away ${body.replace('assoc', 'merge')})`,
  'common/src/app/common/box.cljc': '(ns app.common.box)\n(defn wide [b] (:width b))\n(defn tall [b] (:h b))',
  'common/src/app/common/all.cljc': '(ns app.common.all (:require [app.common.box :as box]))\n(dm/export box/wide)',
});

test('a copied form: the same, changed, renamed, in another file, gone', () => {
  const found = copied(before, after, [{ to: 'copy.cljs', from: [[paint, ['same', 'other', 'give', 'away', 'lost']]] }]);
  assert.deepEqual(short(found), [['changed', 'other'], ['renamed', 'give', 'put'], ['moved', 'away', 'common/src/app/common/moved.cljc'], ['gone', 'lost']]);
  assert.equal(found[0].ours, 'copy.cljs');
});

test('what is done by hand says which of ours has to be read again', () => {
  const found = byHand(before, after, [{ file: 'src/a.cljs', names: ['mine'], from: [[paint, ['other', 'never']]] }, { file: 'b.edn', from: [['frontend/none.edn'], [paint]] }]);
  assert.deepEqual(found.map(x => [x.kind, x.name, x.ours]), [['changed', 'other', 'src/a.cljs (mine)'], ['unknown', 'never', 'src/a.cljs (mine)'], ['changed', 'paint.cljs', 'b.edn']]);
});

test('only what is called by name is looked at, also through the namespace that gives it', () => {
  const sources = [['src/a.cljs', '(ns a (:require [app.common.all :as all] [app.common.box :as-alias b]))\n(all/wide 1) ::b/tall (b/tall 2)'], ['src/b.cljs', '(ns b (:require [app.common.box :refer [wide]]))']];
  const found = used(before, after, sources);
  assert.deepEqual(found, [{ kind: 'changed', name: 'wide', file: 'common/src/app/common/box.cljc', ours: 'src/a.cljs, src/b.cljs' }]);
  assert.deepEqual(short(used(before, after, [['c', '[app.common.box :as x] (x/deep 1)']])), [['unknown', 'deep']], 'never in silence');
});
