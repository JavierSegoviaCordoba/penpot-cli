;; The cells of a grid when its columns, its rows, its cells and its layers change. The ids of the new cells are numbered, so that they are the same here and there.
(ns penpot-random.cells
  (:require
   [app.common.types.shape.layout :as ctl]
   [app.common.uuid :as uuid]
   [penpot-random.choose :refer [below chance id one-of]]
   [penpot-random.layout :as layout]))

(defn- numbered "`f` with new ids that always are the same ones." [f]
  (let [last (volatile! 0)]
    (with-redefs [uuid/next #(uuid/uuid (str "00000000-0000-8000-8000-" (.padStart (.toString (+ 4096 (vswap! last inc)) 16) 12 "0")))] (f))))

(defn- cell-of [grid at] (let [cells (vec (vals (:layout-grid-cells grid)))] (when (seq cells) (nth cells (mod at (count cells))))))

(defn- change [grid objects [kind & [a b c d e]]]
  (let [cell (when (= kind "place") (cell-of grid a))]
    (case kind
      "add" (if (= a :row) (ctl/add-grid-row grid b c) (ctl/add-grid-column grid b c))
      "remove" (if (= a :row) (ctl/remove-grid-row grid b objects) (ctl/remove-grid-column grid b objects))
      "move" (if (= a :row) (ctl/reorder-grid-row grid b c d) (ctl/reorder-grid-column grid b c d))
      "push" (ctl/push-into-cell grid a b c)
      "place" (-> grid (ctl/resize-cell-area (:row cell) (:column cell) b c d e) (ctl/assign-cells objects))
      "assign" (ctl/assign-cells grid objects)
      "positions" (ctl/assign-cell-positions grid objects)
      "order" (ctl/reorder-grid-children grid)
      "by-index" (assoc grid :found (let [cell (ctl/get-cell-by-index grid a)] [(:row cell) (:column cell)])))))

(def functions {"change-grid" (fn [grid layers changes]
                                (let [objects (into {} (map (juxt :id identity)) layers)]
                                  (select-keys (numbered (fn [] (reduce #(change %1 objects %2) grid changes)))
                                               [:layout-grid-cells :layout-grid-rows :layout-grid-columns :shapes :found])))})

(defn- asked [grid]
  (let [kind (one-of [:row :column]) tracks (count (get grid (if (= kind :row) :layout-grid-rows :layout-grid-columns))) at #(below (max 1 tracks))]
    (case (below (if (pos? tracks) 12 6))
      0 ["assign"] 1 ["positions"] 2 ["order"] 3 ["by-index" (below 5)]
      4 ["add" kind (layout/track) (when (chance 60) (below (inc tracks)))]
      5 ["push" (vec (repeatedly (inc (below (if (chance 80) 1 3))) #(id (+ 2 (below 7))))) (inc (below 4)) (inc (below 4))]
      (6 7) ["remove" kind (at)]
      (8 9) ["move" kind (at) (at) (chance 70)]
      ["place" (below 9) (inc (below 4)) (inc (below 4)) (inc (below 3)) (inc (below 3))])))

(defn ask "[function arguments] of one round." []
  (let [inside (mapv id (range 2 (+ 2 (below 8))))
        ;; Some layers have no cell, and some cells have a layer that is not there any more.
        grid (layout/grid {:id (id 1) :type :frame :shapes inside})
        grid (cond-> grid (and (seq inside) (chance 40)) (update :shapes subvec (below (count inside))) (chance 10) (dissoc :layout-grid-dir))
        layers (mapv (fn [id] (cond-> {:id id :type :rect} (chance 15) (assoc :layout-item-absolute true))) inside)
        placed (update grid :layout-grid-cells update-vals #(cond-> % (chance 30) (assoc :position (one-of [:manual :manual :area])) (chance 10) (assoc :area-name "here")))]
    ;; The changes are chosen one after the other, each one for the grid that the ones before it leave.
    (loop [changes [] grid placed left (inc (below 5)) objects (into {} (map (juxt :id identity)) layers)]
      (if (zero? left)
        [["change-grid" [placed layers changes]]]
        (let [one (asked grid) next (try (numbered #(change grid objects one)) (catch :default _ nil))]
          (recur (conj changes one) next (if next (dec left) 0) objects))))))
