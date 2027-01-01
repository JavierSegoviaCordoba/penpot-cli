;; The ids that are in whole files and were not there before, paired by their place: each engine gives its own ones. Unlike pairing.cljs there are no changes
;; to read, only the files as they ended.
(ns penpot-oracle.places
  (:require
   [app.common.uuid :as uuid]))

(defn- containers [data] (concat (map :objects (vals (:pages-index data))) (keep :objects (vals (:components data)))))
(defn- known-ids "Every layer and component of some files." [datas]
  (into #{} (mapcat (fn [d] (concat (keys (:components d)) (keys (:pages-index d)) (mapcat keys (containers d))))) datas))

(defn- places-of
  "{new id, its place}. A layer: the place of its parent, the one of the layer that it follows, its name, and which one of those it is. A component: its main layer."
  [known datas]
  (let [layers (into {} (mapcat (fn [objects] (for [[id s] objects :when (and (not (known id)) (not= id uuid/zero))] [id [s objects]]))) (mapcat containers datas))
        place  (volatile! {})]
    (letfn [(where [id] (cond (nil? id) nil (not (contains? layers id)) id :else (or (get @place id) (let [p (find' id)] (vswap! place assoc id p) p))))
            (same [s] [(where (:shape-ref s)) (:name s) (:type s)])
            (find' [id]
              (let [[s objects] (get layers id) mine (same s)
                    twins (filter #(and (contains? layers %) (= mine (same (get objects %)))) (get-in objects [(:parent-id s) :shapes]))]
                [(where (:parent-id s)) mine (count (take-while #(not= id %) twins))]))]
      (into (into {} (map (fn [id] [id (where id)])) (keys layers))
            (for [d datas [id c] (:components d) :when (not (known id))] [id [:component (where (:main-instance-id c))]])))))

(defn pairs
  "{id of the actual one, id of the expected one}, for files {id data}. Two with the same place are not paired: they stay as a difference."
  [before expected actual]
  (let [known (known-ids (vals before)) want (places-of known (vals expected))
        by-place (into {} (keep (fn [[place l]] (when (= 1 (count l)) [place (ffirst l)]))) (group-by val want))]
    (into {} (keep (fn [[id place]] (when-let [e (get by-place place)] [id e]))) (places-of known (vals actual)))))
