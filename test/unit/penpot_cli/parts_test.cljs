(ns penpot-cli.parts-test
  (:require
   [app.common.files.changes :as ch]
   [app.common.uuid :as uuid]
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
  (let [f (file) changes (everything f) data (apply after f changes) cut (parts/split (:data f) data changes 1 1e6) seen (parts/check f data cut {(:id f) f})]
    (is (= 4 (count cut)))
    (is (empty? (:bad seen)))
    (is (history/exact? (:data seen) data))
    (testing "what is small goes in one"
      (is (= 1 (count (parts/split (:data f) data changes 1e6 1e6)))))))

(deftest a-layer-that-changes-its-board-joins-both
  (let [f (file) move {:type :mov-objects :page-id (page-id f) :parent-id (id :second) :shapes [(id :one)] :index 0}
        changes [move (set-of f :two {:opacity 0.5}) (set-of f :first {:name "First"})]
        data (apply after f changes) cut (parts/split (:data f) data changes 1 1e6)]
    (is (= (id :second) (:parent-id (layer data f :one))))
    (is (history/exact? (reduce #(ch/process-changes %1 %2 false) (:data f) cut) data))
    (is (empty? (:bad (parts/check f data cut {(:id f) f}))))))

(deftest a-board-too-big-for-one-save-is-cut-by-its-sections
  (let [f        (file)
        page     (page-id f)
        root     (layer (:data f) f :first)
        ids      (vec (repeatedly 6 uuid/next))
        section  (fn [i top] {:type :add-obj :id top :page-id page :frame-id (id :first) :parent-id (id :first) :obj (assoc root :id top :name (str "Section " i) :parent-id (id :first) :frame-id (id :first) :shapes [])})
        inside   (fn [top] (let [k (uuid/next)] {:type :add-obj :id k :page-id page :frame-id top :parent-id top :obj (assoc (layer (:data f) f :one) :id k :name "Inside" :parent-id top :frame-id top)}))
        ;; the board says its size and the order of what it has before the sections are there: the cut puts that at the end
        changes  (-> [] (into (map-indexed section) ids) (into (map inside) ids)
                     (conj (set-of f :first {:name "Bigger" :shapes (into [(id :one)] (rseq ids))}) (set-of f :one {:opacity 0.5})))
        data     (apply after f changes)
        whole    (parts/split (:data f) data changes 1 1e6)
        limit    (/ (reduce + (map :size (parts/units (:data f) data changes))) 3)
        cut      (parts/split (:data f) data changes 1 limit)
        seen     (parts/check f data cut {(:id f) f})
        of       (fn [k] (first (keep-indexed (fn [i l] (when (some #(= k (:id %)) l) i)) cut)))]
    (is (= 1 (count whole)))
    (is (= 8 (count cut)))
    (is (= (count changes) (count (mapcat identity cut))))
    (is (= 7 (of (id :first))))
    (is (empty? (:bad seen)))
    (is (history/exact? (:data seen) data))))
