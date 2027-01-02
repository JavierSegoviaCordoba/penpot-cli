;; Booleans of invented layers: the functions of Penpot that are asked, and the rounds that ask them.
(ns penpot-random.boolean
  (:require
   [app.common.geom.matrix :as gmt]
   [app.common.geom.point :as gpt]
   [app.common.geom.shapes :as gsh]
   [app.common.math :as mth]
   [app.common.types.path :as path]
   [app.common.types.path.bool :as bool]
   [app.common.types.path.segment :as segment]
   [app.common.types.shape :as cts]
   [app.common.uuid :as uuid]
   [penpot-random.choose :refer [below chance id one-of]]))

(defn- outline "The lines, the corners and the size that the first layer gets from the other ones." [shapes]
  (let [s (path/update-bool-shape (first shapes) (into {} (map (juxt :id identity)) shapes))]
    [(:content s) (mapv (juxt :x :y) (:points s)) (mapv #(get (:selrect s) %) [:x :y :width :height :x1 :y1 :x2 :y2])]))

(defn- plain [content] (mapv (fn [{:keys [command params prev]}] [(name command) (:x prev) (:y prev) (:x params) (:y params) (:c1x params) (:c1y params) (:c2x params) (:c2y params)]) content))
(defn- segments [plain] (mapv (fn [[c px py x y c1x c1y c2x c2y]] (cond-> {:command (keyword c) :params (cond-> {:x x :y y} c1x (assoc :c1x c1x :c1y c1y :c2x c2x :c2y c2y))} px (assoc :prev (gpt/point px py)))) plain))
(defn- repeated [content] (plain (bool/remove-duplicated-segments (segments content))))
(defn- cut [a b] (let [f #(bool/add-previous (bool/close-paths %)) a (f a) b (f b)] (mapv plain (bool/content-intersect-split a b (segment/content->selrect a) (segment/content->selrect b)))))
(def functions {"cut" cut "without-repeated" repeated "update-bool-shape" outline "sine-cosine" (fn [v] [(mth/sin v) (mth/cos v) (mth/cubicroot v)])})

;; Few places, so that there are many borders, corners and lines that fall on another one.
(defn- place [] (case (below 6) (0 1 2) (* 10 (below 11)) 3 (below 100) 4 (/ (below 1000) 10) 5 (/ (below 1000000) 9973)))
(defn- size [] (case (below 12) 0 0.01 1 1 (inc (place))))
(defn- line [] (if (chance 65) {:command :line-to :params {:x (place) :y (place)}}
                   {:command :curve-to :params {:x (place) :y (place) :c1x (place) :c1y (place) :c2x (place) :c2y (place)}}))
(defn- piece "A start, some lines, and at times one that goes back to it or a close." []
  (let [start {:x (place) :y (place)}]
    (concat [{:command :move-to :params start}] (repeatedly (below 6) line)
            (case (below 4) 0 [{:command :line-to :params start}] 1 [{:command :close-path :params {}}]
                  2 [{:command :line-to :params start} {:command :close-path :params {}}] []))))

(defn- turned [s]
  (cond-> s
    (chance 20) (gsh/apply-transform (gmt/rotate-matrix (one-of [90 45 180 30 -12.5 270 0.001 (below 360)]) (gsh/shape->center s)))
    (chance 10) (assoc :flip-x true) (chance 10) (assoc :flip-y true)))

(defn- of-kind [kind]
  (if (= kind :path)
    (let [content (path/content (vec (mapcat (fn [_] (piece)) (range (if (chance 3) 0 (inc (below 3)))))))]
      (path/update-geometry (cts/setup-shape {:type :path :content content :x 0 :y 0 :width 100 :height 100}) content))
    (turned (cond-> (cts/setup-shape {:type kind :x (place) :y (place) :width (size) :height (size)})
              (and (not= kind :circle) (chance 50)) (merge (if (chance 50) (let [r (place)] {:r1 r :r2 r :r3 r :r4 r}) {:r1 (place) :r2 (place) :r3 (place) :r4 (place)}))))))

(defn- broken "Seldom, a layer with a place that is not a number." [s]
  (cond (not (chance 2)) s
        (= :path (:type s)) (assoc s :content (path/content [{:command :move-to :params {:x 0 :y 0}} {:command :line-to :params {:x ##NaN :y 10}} {:command :line-to :params {:x 20 :y 0}}]))
        :else (-> s (assoc :x ##NaN) (assoc-in [:selrect :x] ##NaN))))

(defn- joined [n inside]
  (assoc (turned (cts/setup-shape {:type :bool :x 0 :y 0 :width 100 :height 100}))
         :id (id n) :parent-id uuid/zero :frame-id uuid/zero :shapes (mapv id inside) :bool-type (one-of [:union :difference :intersection :exclude])))

(defn- layers "A boolean, its layers and, at times, a group or another boolean with more." []
  (let [inside (range 2 (+ 2 (if (chance 5) (below 2) (+ 2 (below 3))))) nested (when (and (seq inside) (chance 25)) (range 6 (+ 6 (below 4))))
        layer (fn [n parent] (cond-> (assoc (broken (of-kind (one-of [:path :path :rect :circle :rect :image]))) :id (id n) :parent-id (id parent) :frame-id uuid/zero) (chance 5) (assoc :hidden true)))]
    (-> [(joined 1 inside)]
        (into (map #(layer % 1)) inside)
        (cond-> nested (-> (assoc 1 (cond-> (assoc (joined 2 nested) :parent-id (id 1)) (chance 50) (-> (assoc :type (one-of [:group :frame])) (dissoc :bool-type))))
                           (into (map #(layer % 2)) nested))))))

(defn- lines "Many that are almost the same, or the other way around." []
  (let [near (fn [v] (+ v (* (- (below 7) 3) 0.0004))) some-place #(near (one-of [0 0.001 0.002 1 2]))]
    (vec (repeatedly (below 40) #(vec (concat ["line-to"] (repeatedly 4 some-place) [nil nil nil nil]))))))

(defn ask "[function arguments] of one round." []
  [["update-bool-shape" [(layers)]]
   ["cut" [(path/content (vec (piece))) (path/content (vec (piece)))]]
   ["without-repeated" [(lines)]]
   ["sine-cosine" [(* (one-of [1 -1]) (one-of [(/ (below 1000000) 99991) (* js/Math.PI (/ (below 360) 180)) (/ (below 1000000) 97)]))]]])
