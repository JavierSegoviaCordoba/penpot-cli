;; A layer with anything that can use a colour or a typography.
(ns penpot-random.layers
  (:require
   [app.common.types.shape :as cts]
   [penpot-random.choose :refer [chance id one-of times]]
   [penpot-random.paints :refer [any-fills any-strokes grid shadow]]
   [penpot-random.texts :refer [content]]))

(defn shape []
  (-> (cond-> {:id (id 9) :name "John" :type (one-of [:frame :text :text :text :rect])}
        (chance 90) (assoc :fills (any-fills)) (chance 80) (assoc :strokes (any-strokes)) (chance 60) (assoc :shadow (times 0 3 shadow))
        (chance 60) (assoc :grids (times 0 3 grid)) (chance 80) (assoc :content (content)))
      (cts/map->Shape)))
