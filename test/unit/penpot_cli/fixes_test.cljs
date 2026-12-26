(ns penpot-cli.fixes-test
  (:require
   [cljs.test :refer [deftest is]]
   [penpot-cli.fixes :as fixes]))

(def ^:private a "3f1c0000-0000-8000-8000-00000040cbdd")
(def ^:private b "3f1c0000-0000-8000-8000-0000009a40ee")

(deftest an-id-is-the-name-of-the-fault-or-takes-the-end-of-its-layer
  (let [[one two three] (fixes/with-ids [{:base "panel-dot-color" :layer-id a} {:base "panel-dot-color" :layer-id b} {:base "panel-dot-corners" :layer-id a}])]
    (is (= "panel-dot-color-40cbdd" (:id one)))
    (is (= "panel-dot-color-9a40ee" (:id two)))
    (is (= "panel-dot-color" (:short one) (:short two)) "the short one says which faults it could be")
    (is (= "panel-dot-corners" (:id three)) "alone it keeps the short one")
    (is (= "panel-dot-corners-40cbdd" (:long three)) "and the long one is always accepted")))
