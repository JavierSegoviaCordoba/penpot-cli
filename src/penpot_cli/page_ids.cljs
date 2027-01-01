;; Another page with the same layers: each one with an id of its own, and all that names a layer of the page naming the one of the new page.
(ns penpot-cli.page-ids
  (:require
   [app.common.types.shape.layout :as ctl]
   [app.common.uuid :as uuid]
   [clojure.string :as str]))

(defn renamed "A text with the ids of `ids` {old new} in the place of the old ones." [ids text]
  (str/replace text #"[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}" #(str (get ids (uuid/uuid %) %))))

(defn- paired
  "{id in the page, id in its copy}. Penpot gives new ids only to the variants, and leaves every layer in the place that it had."
  [from to]
  (loop [todo [[uuid/zero uuid/zero]] found {}]
    (if-let [[a b] (peek todo)]
      (recur (into (pop todo) (map vector (get-in from [a :shapes]) (get-in to [b :shapes]))) (assoc found a b))
      (dissoc found uuid/zero))))

(defn- data-of [ids kept] (update-vals kept (fn [space] (update-vals space #(renamed ids %)))))
(defn- link-of "Where it goes, and the layer from where the place of an overlay is counted." [ids link] (reduce-kv (fn [l k v] (if-let [new (get ids v)] (assoc l k new) l)) link link))

(defn- layer-of
  "What a copy follows (:shape-ref, its component and the place of a swapped piece) is of its component, and not of this page: it stays."
  [ids {:keys [shapes interactions layout-grid-cells plugin-data] :as layer}]
  (let [new-id #(get ids % %)]
    (cond-> (-> layer (update :id new-id) (update :parent-id new-id) (update :frame-id new-id))
      shapes            (assoc :shapes (mapv new-id shapes))
      interactions      (assoc :interactions (mapv #(link-of ids %) interactions))
      layout-grid-cells (ctl/remap-grid-cells ids)
      plugin-data       (assoc :plugin-data (data-of ids plugin-data)))))

(defn- each-new "The flows or the guides of a page, with ids of their own." [ids place all]
  (into {} (map (fn [one] (let [id (uuid/next)] [id (cond-> (assoc one :id id) (get one place) (update place #(get ids % %)))]))) (vals all)))

(defn with-new-ids
  "`to`: the page that Penpot makes to duplicate `from`, where nearly every layer has the id that it has there."
  [from {:keys [objects flows guides plugin-data comment-thread-positions] :as to}]
  (let [ids (into {} (map (fn [[a b]] [a (if (= a b) (uuid/next) b)])) (paired (:objects from) objects))]
    (cond-> (assoc to :objects (into {} (map (fn [[_ layer]] (let [new (layer-of ids layer)] [(:id new) new]))) objects))
      flows                    (assoc :flows (each-new ids :starting-frame flows))
      guides                   (assoc :guides (each-new ids :frame-id guides))
      plugin-data              (assoc :plugin-data (data-of ids plugin-data))
      comment-thread-positions (assoc :comment-thread-positions (update-vals comment-thread-positions (fn [at] (update at :frame-id #(get ids % %))))))))
