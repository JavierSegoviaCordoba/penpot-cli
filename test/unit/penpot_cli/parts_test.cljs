(ns penpot-cli.parts-test
  (:require
   [app.common.files.changes :as ch]
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.example :refer [after file id layer page-id set-of]]
   [penpot-cli.history :as history]
   [penpot-cli.parts :as parts]))

(defn- everything [f] [(set-of f :one {:opacity 0.5}) (set-of f :two {:opacity 0.5}) (set-of f :first {:name "First"}) (set-of f :three {:opacity 0.5}) (set-of f :main-child {:opacity 0.5})])

(deftest a-board-is-never-cut
  (let [f (file) changes (everything f) data (apply after f changes) units (parts/units (:data f) data changes)
        in (fn [x] (first (keep-indexed (fn [i u] (when (some #(= (id x) (:id %)) (:changes u)) i)) units)))]
    (is (= (count changes) (count (mapcat :changes units))))
    (is (= (in :first) (in :one)))
    (is (= 4 (count (into #{} (map in) [:one :two :three :main-child]))))))

(deftest the-parts-together-are-the-whole
  (let [f (file) changes (everything f) data (apply after f changes) cut (parts/split (:data f) data changes 1) seen (parts/check f data cut {(:id f) f})]
    (is (= 4 (count cut)))
    (is (empty? (:bad seen)))
    (is (history/exact? (:data seen) data))
    (testing "what is small goes in one"
      (is (= 1 (count (parts/split (:data f) data changes 1e6)))))))

(deftest a-layer-that-changes-its-board-joins-both
  (let [f (file) move {:type :mov-objects :page-id (page-id f) :parent-id (id :second) :shapes [(id :one)] :index 0}
        changes [move (set-of f :two {:opacity 0.5}) (set-of f :first {:name "First"})]
        data (apply after f changes) cut (parts/split (:data f) data changes 1)]
    (is (= (id :second) (:parent-id (layer data f :one))))
    (is (history/exact? (reduce #(ch/process-changes %1 %2 false) (:data f) cut) data))
    (is (empty? (:bad (parts/check f data cut {(:id f) f}))))))
