(ns penpot-cli.numbers
  "The renderer counts with 32 bits, so a box of 143 comes back as 142.99998. The engine of the texts rounds the width of a paragraph DOWN to a whole pixel
  before it breaks the lines: 142.99998 is 142, and a text that needs 142.46 goes to two lines. So a size or a place that is a whole number but for that
  rounding is written, and given to the renderer, as the whole number."
  (:require
   [app.common.geom.matrix :as gmt]))

(defn clean [v]
  (if (number? v)
    (let [r (js/Math.round v)] (if (and (not (== r v)) (< (js/Math.abs (- v r)) 0.001)) r v))
    v))

(defn- clean-in [m ks]
  (reduce (fn [m k] (let [v (get m k) c (clean v)] (if (identical? v c) m (assoc m k c)))) m ks))

(defn clean-shape
  "The same layer when it has nothing to round; a turned one stays as it is."
  [{:keys [selrect points transform] :as shape}]
  (if (or (nil? selrect) (and transform (not (gmt/unit? transform))))
    shape
    (let [s (clean-in selrect [:x :y :width :height :x1 :y1 :x2 :y2])
          p (when (seq points) (mapv #(clean-in % [:x :y]) points))]
      (cond-> (clean-in shape [:x :y :width :height])
        (not (identical? s selrect)) (assoc :selrect s)
        (and p (not (every? true? (map identical? p points)))) (assoc :points p)))))
