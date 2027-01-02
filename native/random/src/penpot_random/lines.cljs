;; The lines of a path, as bytes and as the list that files had before: the functions of Penpot that are asked, and the rounds that ask them.
(ns penpot-random.lines
  (:require
   [app.common.geom.matrix :as gmt]
   [app.common.geom.point :as gpt]
   [app.common.types.path :as path]
   [app.common.types.path.segment :as segment]
   [penpot-random.choose :refer [below chance one-of]]))

(def functions
  {"path-data" path/content
   "transform-content" (fn [content m] (path/transform-content content (apply gmt/matrix m)))
   "move-content" (fn [content x y] (path/move-content content (gpt/point x y)))
   "content-close?" (fn [a b] (boolean (segment/content-close? a b)))
   "same-content?" (fn [a b] (= a b))
   "update-geometry" (fn [content turned]
                       (let [s (path/update-geometry (cond-> {:type :path} turned (assoc :flip-x true)) content)]
                         [(:content s) (mapv (juxt :x :y) (:points s)) (mapv #(get (:selrect s) %) [:x :y :width :height])]))})

(defn- number [] (if (chance 3) (one-of [1e10 -1e10 2147483647 0]) (/ (- (below 200000) 100000) (one-of [1 10 100 1000 7]))))
(defn- place [] {:x (number) :y (number)})
(defn- line []
  (let [what (below 10)]
    (cond (< what 2) {:command :move-to :params (place)}
          (< what 6) {:command :line-to :params (place)}
          (< what 9) {:command :curve-to :params (merge (place) (if (chance 85) {:c1x (number) :c1y (number) :c2x (number) :c2y (number)} (one-of [{} {:c1x (number) :c1y (number)}])))}
          :else (if (chance 50) {:command :close-path} {:command :close-path :params {}}))))
(defn- lines [] (case (below 25) 0 nil 1 [] (into [{:command :move-to :params (place)}] (repeatedly (below 7) line))))
(defn- near "The same lines, some a little further." [lines]
  (mapv (fn [l] (if (and (chance 15) (:params l)) (update l :params (fn [p] (into {} (map (fn [[k v]] [k (+ v (one-of [0.0005 0.002 1]))])) p))) l)) lines))
(defn- any-form [lines] (if (chance 40) (path/content lines) lines))

(defn ask "[function arguments] of one round." []
  (let [a (lines) b (one-of [a (near a) (near a) (lines)]) one (any-form a) other (any-form b)]
    [["path-data" [one]] ["transform-content" [one [(number) (number) (number) (number) (number) (number)]]] ["move-content" [one (one-of [0 (number)]) (one-of [0 (number)])]]
     ["content-close?" [one other]] ["same-content?" [one other]] ["same-content?" [one (path/content a)]] ["update-geometry" [one (chance 50)]]]))
