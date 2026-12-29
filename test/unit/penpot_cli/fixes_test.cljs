(ns penpot-cli.fixes-test
  (:require
   [app.common.uuid :as uuid]
   [cljs.test :refer [deftest is]]
   [penpot-cli.example :as example]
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

(defn- with [file label attrs] (assoc file :data (example/after file (example/set-of file label attrs))))
(defn- copied "The label of the layer inside of the copy." [file] (first (get-in file [:data :pages-index (example/page-id file) :objects (example/id :copy) :shapes])))

(deftest a-layer-of-a-copy-that-follows-nothing-is-said
  (let [file (example/file) inside (copied file)
        gone (assoc-in file [:data :pages-index (example/page-id file) :objects inside :shape-ref] (uuid/next))
        [fault & more] (fixes/faults gone "Shop" {} [] nil)]
    (is (empty? (fixes/faults file "Shop" {} [] nil)))
    (is (nil? more))
    (is (= (str inside) (:layer-id fault)))
    (is (re-find #"does not have this piece anymore" (:problem fault)))
    (is (nil? (:fix fault)) "it is not a copy of another component: a person looks at it")))

(deftest a-token-that-a-copy-lost-is-put-back-only-with-the-same-value
  (let [file  (example/file) id (copied file) width (get-in file [:data :pages-index (example/page-id file) :objects id :selrect :width])
        found [{:kind :own :attr :token-width :id (str id) :want "size.md" :what "token-width is nil"}]
        fix   (fn [value] (:fix (first (fixes/faults file "Shop" {} found {"size.md" {:type :sizing :resolved-value value}}))))]
    (is (= "Use size.md" (fix width)))
    (is (nil? (fix (+ width 8))) "it would change how it looks: a person decides")))

(deftest a-number-without-a-token-is-said-and-one-token-with-that-value-is-only-proposed
  (let [file    (with (example/file) :copy {:r1 6 :r2 6 :r3 6 :r4 6})
        main    (with (example/file) :main {:r1 6 :r2 6 :r3 6 :r4 6})
        of      (fn [file tokens] (filter #(re-find #"A number without a token" (:problem %)) (fixes/faults file "Shop" {} [] tokens)))
        radius  (fn [& names] (into {} (map (fn [n] [n {:type :border-radius :resolved-value 6}])) names))
        [one]   (of main (radius "radius.sm"))
        [two]   (of main (radius "radius.sm" "radius.field"))]
    (is (= "Use radius.sm" (:fix one)))
    (is (:ask one) "a number can be equal by chance")
    (is (nil? (:fix two)) "a person says which one")
    (is (empty? (of main {"space.sm" {:type :spacing :resolved-value 6}})) "the design has no tokens of corners")
    (is (empty? (of file (radius "radius.sm"))) "what a copy has is of its component")))
