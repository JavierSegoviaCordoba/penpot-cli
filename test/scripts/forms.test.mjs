import assert from 'node:assert/strict';
import test from 'node:test';
import { alike, forms, named, plain } from '../../scripts/penpot/forms.mjs';

test('the forms of a file, with brackets inside of texts, characters and comments', () => {
  const text = '(ns a)\n; (not this\n(def ^:private open "(")\n(defn- close [x] ; )\n  (= x \\)))\n(mf/defc panel [] nil)';
  assert.deepEqual(forms(text).map(f => f.name), [undefined, 'open', 'close', 'panel']);
  assert.equal(forms(text)[1].form, '(def ^:private open "(")');
});

test('the names inside of a platform, the methods of a server and the ones of a protocol', () => {
  const text = '#?(:clj (defn a [] 1) :cljs (defn a [] 2))\n(sv/defmethod ::get-thing {} [])\n(defprotocol IBox (weight [_] "How much."))\n(defmethod paint :red [] 1)\n(defmethod paint :blue [] 2)';
  const all = named(text);
  assert.deepEqual([...all.keys()], ['a', '::get-thing', 'IBox', 'weight', 'paint']);
  assert.match(all.get('a'), /1[^]*2/);
  assert.match(all.get('paint'), /:red[^]*:blue/);
});

test('a comment or a space is not a change; a letter of a text is', () => {
  assert.equal(plain('(def a ; one\n   [1,  2])'), plain('(def a [1 2])'));
  assert.notEqual(plain('(def a "x  y")'), plain('(def a "x y")'));
  assert.notEqual(plain('(def a "; x")'), plain('(def a "; y")'));
});

test('how alike two forms are', () => {
  assert.equal(alike('(a b c)', '(a b c)'), 1);
  assert.equal(alike('(a b)', '(c d)'), 0);
});
