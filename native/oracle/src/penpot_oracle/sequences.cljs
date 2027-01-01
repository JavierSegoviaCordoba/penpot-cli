;; The changes of each layer, and of the children of each parent, in their order: what has to be the same when two engines walk the layers in another order.
(ns penpot-oracle.sequences
  (:require
   [penpot-oracle.plain :refer [plain differences]]))

(defn- container [{:keys [page-id component-id]}] (if page-id [:page page-id] [:component component-id]))

(defn- operations
  "The attributes that are set, by name, each with its operations; another kind of operation stays in its place between them."
  [ops]
  (mapv (fn [part] (if (= :set (:type (first part))) (update-vals (group-by :attr part) (fn [l] (mapv #(dissoc % :attr :type) l))) (vec part)))
        (partition-by #(if (= :set (:type %)) :set %) ops)))

(defn- steps "[[what container id] change]: whose change it is." [parents {:keys [type id parent-id shapes] :as change}]
  (let [place (container change)]
    (case type
      :mod-obj     [[[:layer place id] (update change :operations operations)]]
      :add-obj     [[[:children place parent-id] change]]
      :del-obj     [[[:children place (get parents id)] change]]
      :mov-objects (for [p (distinct (cons parent-id (map parents shapes)))] [[:children place p] change])
      :reg-objects [[[:measured place nil] (set shapes)]]
      [[[:other place nil] change]])))

(defn by-layer "{[what container id] its changes}. `data`: the file before them." [data redo]
  (loop [redo (seq redo) result {}
         parents (into {} (mapcat (fn [c] (map (juxt :id :parent-id) (vals (:objects c))))) (concat (vals (:pages-index data)) (vals (:components data))))]
    (if-let [{:keys [type id parent-id shapes] :as change} (first redo)]
      (recur (next redo)
             (reduce (fn [r [[what :as k] v]] (if (= :measured what) (update r k (fnil into #{}) v) (update r k (fnil conj []) v))) result (steps parents change))
             (case type :add-obj (assoc parents id parent-id) :mov-objects (into parents (map #(vector % parent-id)) shapes) parents))
      result)))

(defn differences-of
  "[{:kind :at [container id] :attr :path :expected :actual :near}]: :changes, or :measured when the groups that are measured again are not the same."
  [data expected actual names]
  (let [a (plain (by-layer data expected) {}) b (plain (by-layer data actual) names)]
    (for [[what place id :as k] (distinct (concat (keys a) (keys b))) d (differences (get a k) (get b k))]
      (merge (select-keys d [:expected :actual :near])
             {:kind (if (= :measured what) :measured :changes) :at [place id] :attr (or (first (filter keyword? (drop 1 (remove #{:operations} (:path d))))) what) :path (:path d)}))))
