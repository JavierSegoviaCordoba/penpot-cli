;; Moving and resizing layers, with their constraints: the functions of Penpot that are asked, and the rounds that ask them.
(ns penpot-random.geometry
  (:require
   [app.common.geom.matrix :as gmt]
   [app.common.geom.modifiers :as gm]
   [app.common.geom.point :as gpt]
   [app.common.geom.shapes :as gsh]
   [app.common.geom.shapes.points :as gpo]
   [app.common.types.modifiers :as ctm]
   [app.common.types.shape :as cts]
   [app.common.uuid :as uuid]
   [penpot-random.choose :refer [below chance id one-of]]))

(defn of-matrix [m] (when m (mapv #(get m %) [:a :b :c :d :e :f])))
(defn- of-points [points] (mapv (juxt :x :y) points))
(defn- of-shape [s]
  [(of-points (:points s)) (mapv #(get (:selrect s) %) [:x :y :width :height :x1 :y1 :x2 :y2]) (of-matrix (:transform s)) (of-matrix (:transform-inverse s))
   (:flip-x s) (:flip-y s) (:rotation s)])

(defn modifiers "[what of-parent x y [origin-x origin-y transform inverse]], one after the other." [steps]
  (reduce (fn [m [what parent? x y [ox oy t i]]]
            (let [by (gpt/point x y)]
              (case what
                "move"   ((if parent? ctm/move-parent ctm/move) m by)
                "resize" (let [f (if parent? ctm/resize-parent ctm/resize)] (if t (f m by (gpt/point ox oy) t i) (f m by (gpt/point ox oy)))))))
          (ctm/empty) steps))
(defn- of-modifiers [m] [(boolean (ctm/empty? m)) (boolean (ctm/child-modifiers? m)) (boolean (ctm/only-move? m)) (of-matrix (ctm/modifiers->transform m))
                         (of-matrix (ctm/modifiers->transform (ctm/select-child m))) (of-matrix (ctm/modifiers->transform (ctm/select-parent m)))])

(defn- follow "The matrix of each layer, in the order of the page, when the first one changes." [shapes steps]
  (let [tree (gm/set-objects-modifiers {(:id (first shapes)) {:modifiers (modifiers steps)}} (into {} (map (juxt :id identity)) shapes))]
    (mapv (fn [s] (some-> (get-in tree [(:id s) :modifiers]) ctm/modifiers->transform of-matrix)) shapes)))

(defn- turn [angle x y] (of-matrix (ctm/modifiers->transform (ctm/rotation (ctm/empty) (gpt/point x y) angle))))
(defn- angle [ax ay bx by] (gpt/angle-with-other (gpt/point ax ay) (gpt/point bx by)))

(def functions
  {"turn" turn "angle-with-other" angle
   "modifiers" (fn [a b] (of-modifiers (ctm/add-modifiers (modifiers a) (modifiers b))))
   "parent-coords-bounds" (fn [child parent] (of-points (gpo/parent-coords-bounds child parent)))
   "transform-shape" (fn [s steps] (of-shape (gsh/transform-shape s (modifiers steps))))
   "calc-child-modifiers" (fn [parent child steps after] (of-modifiers (gsh/calc-child-modifiers parent child (modifiers steps) false (:points child) (:points parent) (delay after))))
   "set-objects-modifiers" follow})

(defn- number [] (case (below 5) 0 (below 400) 1 (- (below 400)) 2 (/ (- (below 40000) 20000) 100) 3 (/ (below 1000000) 3001) 4 (/ (below 4000) 10)))
(defn- size [] (case (below 12) 0 0.01 1 1 (+ 1 (js/Math.abs (number)))))
(defn- ratio [] (case (below 8) 0 1 1 2 2 0.5 3 (- (/ (inc (below 300)) 100)) (/ (inc (below 30000)) 7001)))
(defn- turned "At times with a turn, or as if it had been mirrored." [s]
  (cond-> s
    (chance 40) (gsh/apply-transform (gmt/rotate-matrix (one-of [90 45 180 30 -12.5 270 0.001 (below 360)]) (gsh/shape->center s)))
    (chance 10) (gsh/transform-shape (ctm/resize (ctm/empty) (gpt/point (one-of [-1 1 0.7]) (one-of [-1 1])) (gpt/point (number) (number))))))
(defn layer [n parent frame kind]
  (turned (cond-> (cts/setup-shape {:type kind :x (number) :y (number) :width (size) :height (size)})
            true (assoc :id (id n) :parent-id parent :frame-id frame)
            (chance 70) (assoc :constraints-h (one-of [:left :right :leftright :center :scale])) (chance 70) (assoc :constraints-v (one-of [:top :bottom :topbottom :center :scale]))
            (chance 5) (assoc :hidden true) (chance 10) (assoc :layout-item-absolute true))))
(defn with-id [s id] (assoc s :id id))
(defn steps [s n]
  (vec (repeatedly (below (inc n))
                   #(if (chance 40) ["move" (chance 20) (number) (number) nil]
                        (let [p (if (chance 70) (first (:points s)) (gpt/point (number) (number)))]
                          ["resize" (chance 20) (ratio) (ratio) [(:x p) (:y p) (when (chance 70) (:transform s)) (:transform-inverse s)]])))))

(defn- page "A board, a group in it with two layers, and another layer. Each one knows its children." []
  (let [[a b c d e] (map id [1 2 3 4 5])]
    [(assoc (layer 1 uuid/zero uuid/zero (one-of [:frame :group])) :shapes [b e])
     (assoc (layer 2 a a (one-of [:frame :group])) :shapes [c d])
     (layer 3 b (one-of [a b]) :rect) (layer 4 b (one-of [a b]) :rect) (layer 5 a a :rect)]))

(defn ask "[function arguments] of one round." []
  (let [parent (cond-> (layer 1 uuid/zero uuid/zero :frame) (chance 15) (assoc :layout (one-of [:flex :grid])))
        child (layer 2 (id 1) (one-of [(id 1) (id 3)]) :rect) after (one-of [(turned parent) (layer 1 uuid/zero uuid/zero :frame) (gsh/transform-shape parent (modifiers (steps parent 1)))])
        shapes (page)]
    [["turn" [(number) (number) (number)]] ["angle-with-other" [(number) (number) (number) (number)]]
     ["modifiers" [(steps parent 3) (steps child 3)]]
     ["parent-coords-bounds" [(:points child) (:points parent)]]
     ["transform-shape" [child (steps child 3)]]
     ["calc-child-modifiers" [parent child (steps parent 2) (:points after)]]
     ["set-objects-modifiers" [shapes (steps (first shapes) 2)]]]))
