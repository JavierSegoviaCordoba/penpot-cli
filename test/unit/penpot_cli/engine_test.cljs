;; A layer of a copy that is inside a main is measured against its own copy, whatever the order in which the renderer gives the layers.
(ns penpot-cli.engine-test
  (:require
   [app.common.geom.matrix :as gmt]
   [app.common.geom.point :as gpt]
   [app.common.test-helpers.compositions :as tho]
   [app.common.test-helpers.files :as thf]
   [app.common.test-helpers.ids-map :as thi]
   [app.common.types.component :as ctk]
   [cljs.test :refer [deftest is]]
   [penpot-cli.engine :as engine]
   [penpot-page.modifiers :as modifiers]))

(deftest the-marks-do-not-depend-on-the-order-of-the-ids
  (thi/reset-idmap!)
  (let [file    (-> (thf/sample-file :file) (tho/add-nested-component :inner :inner-root :inner-child :outer :outer-root :nested))
        objects (:objects (thf/current-page file))
        child   (first (:shapes (get objects (thi/id :nested))))
        ;; the copy and its layer go 40 down inside the main, which stays
        moves   [[(thi/id :outer-root) (gmt/matrix)] [(thi/id :nested) (gmt/translate-matrix (gpt/point 0 40))] [child (gmt/translate-matrix (gpt/point 0 40))]]
        result  (fn [list] (get (modifiers/calculate-ignore-tree-wasm list objects (modifiers/cached-transform (into {} list))) child))
        orders  (for [a [0 1 2] b [0 1 2] c [0 1 2] :when (= 3 (count (distinct [a b c])))] (apply array-map (mapcat moves [a b c])))]
    (is (ctk/in-component-copy? (get objects child)))
    (is (= #{true false} (into #{} (map result) orders)) "Penpot's function alone says one thing or the other")
    (is (= #{true} (into #{} (map #(result (engine/outer-first % objects))) orders)))))
