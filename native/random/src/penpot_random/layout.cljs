;; Boards with a flex layout or a grid, one inside of another, when some of their layers change.
(ns penpot-random.layout
  (:require
   [app.common.geom.matrix :as gmt]
   [app.common.geom.modifiers :as gm]
   [app.common.types.modifiers :as ctm]
   [app.common.uuid :as uuid]
   [penpot-random.choose :refer [below chance id one-of shuffled]]
   [penpot-random.geometry :as geometry]))

(defn- follow "The matrix of each layer, in the order of the page, when the ones of `changes`, {place steps}, change." [shapes changes]
  (let [tree (into {} (map (fn [[at steps]] [(:id (nth shapes at)) {:modifiers (geometry/modifiers steps)}])) changes)
        tree (gm/set-objects-modifiers tree (into {} (map (juxt :id identity)) shapes))]
    (mapv (fn [s] (some-> (get-in tree [(:id s) :modifiers]) ctm/modifiers->transform geometry/of-matrix)) shapes)))

(def functions {"set-layout-modifiers" follow})

(defn- length [] (case (below 6) 0 0 1 (below 10) 2 (/ (below 3000) 100) 3 (/ (below 9000) 701) (below 40)))
(defn- hex [n] (id (.toString n 16)))
(defn- cell-id [n] (uuid/uuid (str "000000" (.toString (+ 16 n) 16) "-1111-4000-8000-0000000000" (.toString (+ 16 n) 16))))

(defn- sizing [] (one-of [:fix :fix :fill :fill :auto nil]))
(defn- item "What a layer says of its place in the layout of its parent." [s]
  (cond-> (assoc s :layout-item-h-sizing (sizing) :layout-item-v-sizing (sizing))
    (chance 30) (assoc :layout-item-margin {:m1 (length) :m2 (length) :m3 (length) :m4 (length)} :layout-item-margin-type (one-of [:simple :multiple nil]))
    (chance 15) (assoc :layout-item-min-w (* 3 (length))) (chance 15) (assoc :layout-item-max-w (* 6 (length)))
    (chance 15) (assoc :layout-item-min-h (* 3 (length))) (chance 15) (assoc :layout-item-max-h (* 6 (length)))
    (chance 20) (assoc :layout-item-align-self (one-of [:start :center :end :stretch]))))

(defn- spaces [s]
  (cond-> s
    (chance 60) (assoc :layout-gap (one-of [{:row-gap (length) :column-gap (length)} {:row-gap (length)} {:column-gap (length)}]))
    (chance 60) (assoc :layout-padding {:p1 (length) :p2 (length) :p3 (length) :p4 (length)} :layout-padding-type (one-of [:simple :multiple nil]))))
(def contents [:start :center :end :space-between :space-around :space-evenly :stretch nil])

(defn- flex [s]
  (spaces (assoc s :layout :flex :layout-flex-dir (one-of [:row :column :row :column :row-reverse :column-reverse]) :layout-wrap-type (one-of [:nowrap :wrap])
                 :layout-justify-content (one-of contents) :layout-align-content (one-of contents) :layout-align-items (one-of [:start :center :end :stretch nil]))))

(defn- track []
  (case (below 5) 0 {:type :fixed :value (* 3 (length))} 1 {:type :percent :value (below 110)} 2 {:type :auto} 3 {:type :auto :value nil}
        {:type :flex :value (one-of [1 1 1 2 0.5 3 0])}))
(defn- cells "Without any that is over another one, and seldom out of the grid." [columns rows shapes]
  (loop [free (vec (for [r (range rows) c (range columns)] [r c])) shapes (shuffled shapes) n 0 out {}]
    (if (empty? free) out
        (let [[r c] (first free) fits (fn [h w] (every? (set free) (for [y (range h) x (range w)] [(+ r y) (+ c x)])))
              [h w] (or (first (filter #(apply fits %) (repeatedly 3 (fn [] [(inc (below 3)) (inc (below 3))])))) [1 1])
              taken (set (for [y (range h) x (range w)] [(+ r y) (+ c x)]))
              some (case (below 12) 0 0 1 2 1) out? (chance 1)]
          (recur (vec (remove taken free)) (drop some shapes) (inc n)
                 (assoc out (cell-id n)
                        {:id (cell-id n) :row (inc r) :column (inc c) :row-span (if out? 4 h) :column-span w :position :auto :shapes (vec (take some shapes))
                         :align-self (one-of [:auto :auto nil :start :center :end :stretch]) :justify-self (one-of [:auto :auto nil :start :center :end :stretch])}))))))
(defn- grid [s]
  (let [side #(if (chance 2) 0 (inc (below (if (> (count (:shapes s)) 5) 5 3)))) columns (side) rows (side)]
    (spaces (assoc s :layout :grid :layout-grid-dir (one-of [:row :column]) :layout-grid-columns (vec (repeatedly columns track)) :layout-grid-rows (vec (repeatedly rows track))
                   :layout-grid-cells (cells columns rows (:shapes s))
                   :layout-justify-content (one-of contents) :layout-align-content (one-of contents)
                   :layout-align-items (one-of [:start :center :end :stretch nil]) :layout-justify-items (one-of [:start :center :end :stretch nil])))))

(defn- broken "Seldom, a layer without a place." [s]
  (if (chance 2) (-> s (assoc-in [:selrect :x] ##NaN) (assoc :points (mapv #(assoc % :x ##NaN) (:points s)))) s))

(defn- straight "Most of the layers are not turned, as in a real page." [n parent frame kind]
  (let [s (geometry/layer n parent frame kind)] (if (or (chance 15) (gmt/unit? (:transform s))) s (recur n parent frame kind))))

(defn- page "The root and some layers, each one inside of one that came before." []
  (let [total (+ 2 (below (one-of [4 8 13])))
        kinds (into [:frame] (repeatedly (dec total) #(one-of [:frame :frame :rect :rect :rect :rect :group])))
        parents (reduce (fn [found at] (conj found (let [boxes (filter #(not= :rect (nth kinds %)) (range at))] (if (chance 50) 0 (nth boxes (below (count boxes)))))))
                        [nil] (range 1 total))
        frame-of (fn frame-of [at] (cond (nil? at) uuid/zero (= :frame (nth kinds at)) (hex (inc at)) :else (frame-of (nth parents at))))
        layers (map (fn [at]
                      (let [parent (nth parents at) kind (nth kinds at)
                            s (geometry/with-id (straight 1 (if parent (hex (inc parent)) uuid/zero) (frame-of parent) kind) (hex (inc at)))
                            s (broken (item s))
                            s (if (= kind :rect) s (assoc s :shapes (into [] (keep #(when (= at (nth parents %)) (hex (inc %)))) (range 1 total))))]
                        (if (= kind :frame) (case (below 5) 0 s (1 2) (flex s) (grid s)) s)))
                    (range total))]
    (into [(assoc (geometry/with-id (geometry/layer 1 uuid/zero uuid/zero :frame) uuid/zero) :shapes [(hex 1)])] layers)))

(defn ask "[function arguments] of one round." []
  (let [shapes (page) at #(inc (if (chance 50) 0 (below (dec (count shapes)))))]
    [["set-layout-modifiers" [shapes (into {} (repeatedly (inc (below 2)) #(let [at (at)] [at (geometry/steps (nth shapes at) 2)])))]]]))
