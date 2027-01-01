;; Each engine gives its own ids to the layers that it adds. Here they are paired by the place that they have.
(ns penpot-oracle.pairing)

(defn- places-of
  "{new id, its place}: the place of its parent, the layer that it copies and which one of those it is."
  [known? redo]
  (:places
   (reduce (fn [{:keys [places] :as m} {:keys [type id parent-id obj]}]
             (if (or (not= :add-obj type) (known? id) (contains? places id)) m
                 (let [k [(get places parent-id parent-id) (:shape-ref obj)] n (get-in m [:seen k] 0)]
                   (-> m (assoc-in [:places id] (conj k n)) (assoc-in [:seen k] (inc n))))))
           {:places {} :seen {}} redo)))

(defn pairs "{id of the actual one, id of the expected one}. One without a pair keeps its own." [data expected actual]
  (let [known?   (into #{} (mapcat #(keys (:objects %))) (concat (vals (:pages-index data)) (vals (:components data))))
        by-place (into {} (map (fn [[id place]] [place id])) (places-of known? expected))]
    (into {} (keep (fn [[id place]] (when-let [e (get by-place place)] [id e]))) (places-of known? actual))))
