;; Which boards of a file look different from the ones of a version of it: the pixels say it, not the layers. A board is painted in both unless nothing that a
;; picture has can be different in it.
(ns penpot-cli.changed
  (:require
   ["./pixels.js" :refer [compare]]
   ["node:fs" :as fs]
   [app.common.files.helpers :as cfh]
   [app.common.geom.point :as gpt]
   [app.common.geom.shapes :as gsh]
   [app.common.uuid :as uuid]
   [penpot-cli.files :as files]
   [penpot-cli.history :as history]
   [penpot-cli.log :as log]
   [penpot-cli.looking :as looking]
   [penpot-cli.server :as server]
   [promesa.core :as p]))

;; --- what the layers say

(def ^:private unseen
  "What a layer has for the page and for its component, that the renderer never gets. All the rest is taken for something that is seen."
  #{:name :modified-at :plugin-data :interactions :applied-tokens :touched :shape-ref :component-id :component-file :component-root :main-instance :variant-id :variant-name :variant-error})
(def ^:private place #{:x :y :width :height :selrect :points :transform :transform-inverse :position-data})

(defn boards "What is seen on the pages of a file, each board or loose layer on its own: id -> where it is." [data]
  (into {} (for [{:keys [name objects]} (vals (:pages-index data)) id (:shapes (get objects uuid/zero)) :let [s (get objects id)] :when (and s (not (:hidden s)))]
             [id {:page name :name (:name s) :objects objects}])))
(defn- painted-of "The layers of a board without what is never painted." [id {:keys [objects]}]
  (into {} (map (fn [i] [i (reduce dissoc (into {} (get objects i)) unseen)])) (cfh/get-children-ids-with-self objects id)))

(defn- attributes "The names of what is different in a layer, its place and its size as one thing. The last decimals are no change." [a b]
  (let [l (into #{} (remove #(history/same? (get a %) (get b %))) (into (set (keys a)) (keys b)))]
    (vec (sort (cond-> (into #{} (comp (remove place) (map name)) l) (some place l) (conj "place and size"))))))
(defn layers "The layers of a board that may be seen different: what each one has, or that it is new or gone. One that only has another name is not here." [id was now]
  (let [a (painted-of id was) b (painted-of id now)]
    (into [] (keep (fn [i] (let [x (get a i) y (get b i) what (cond (nil? x) ["new"] (nil? y) ["gone"] :else (attributes x y))]
                             (when (seq what) {:id (str i) :name (:name (get (:objects (if y now was)) i)) :type (:type (or y x)) :what what}))))
          (distinct (concat (cfh/get-children-ids-with-self (:objects now) id) (cfh/get-children-ids-with-self (:objects was) id))))))

(defn sorted "The boards of both: {:new :gone, only in one, :same, that cannot look different, and :look, that have to be painted}." [was now]
  (merge {:new [] :gone [] :same [] :look []}
         (group-by #(cond (nil? (was %)) :new (nil? (now %)) :gone (= (painted-of % (was %)) (painted-of % (now %))) :same :else :look)
                   (distinct (concat (keys now) (keys was))))))

;; --- what the pictures say

(defn- in-the-corner "The place of a board on its page is not its look, but the renderer paints a side a bit out of its pixel far from the corner of the page: one
  that is in another place is painted at the corner in both." [file was now ids]
  (let [at (fn [m id] (select-keys (:selrect (get-in m [id :objects id])) [:x :y])) moved (into #{} (remove #(= (at was %) (at now %))) ids)]
    (update-in file [:data :pages-index] update-vals
               (fn [{:keys [objects] :as page}]
                 (assoc page :objects (reduce (fn [o id] (let [{:keys [x y]} (:selrect (get o id)) by (gpt/point (- x) (- y))] (reduce (fn [o i] (update o i #(gsh/move % by))) o (cfh/get-children-ids-with-self o id))))
                                              objects (filter moved (:shapes (get objects uuid/zero)))))))))
(defn- paint "id -> its picture, in that folder." [file ids out scale]
  (if (empty? ids) {}
      (p/let [_ (fs/mkdirSync out #js {:recursive true})
              {:keys [pictures]} (looking/picture {:now-is file :what (mapv str ids) :themes ["as-is"] :scale scale :out out})]
        (into {} (map (juxt (comp uuid/uuid :id) identity)) pictures))))

(defn- against "What is different in a board that was painted in both, or nil. A kind of drawing that is not painted cannot be said to be equal when it is another one." [id was now a b]
  (let [seen     (js->clj (compare (fs/readFileSync (:path a)) (fs/readFileSync (:path b))) :keywordize-keys true)
        ls       (layers id was now)
        unsure   (and (or (:incomplete a) (:incomplete b)) (some #(= :svg-raw (:type %)) ls))]
    (when (or seen unsure)
      (cond-> (merge {:is "changed" :layers ls} (dissoc seen :before :after)) seen (assoc :sizes [(:before seen) (:after seen)]) unsure (assoc :incomplete true)))))

(defn compared
  "What is different between two states of a file: {:boards how many :painted :equal :changed [boards]}. The pictures of the ones that are different stay in `out`."
  [before after {:keys [out scale]}]
  (let [was (boards (:data before)) now (boards (:data after)) {:keys [new gone same look]} (sorted was now)
        ready (fn [f] (in-the-corner f was now look))]
    (doseq [d ["/before" "/after"]] (fs/rmSync (str out d) #js {:recursive true :force true})) ; the pictures of another time are of no board of now
    (p/let [a (paint (ready before) (into look gone) (str out "/before") scale)
            b (paint (ready after) (into look new) (str out "/after") scale)]
      (let [of      (fn [id] (merge {:id (str id)} (select-keys (or (now id) (was id)) [:page :name])))
            changed (into [] (keep (fn [id] (if-let [d (against id (was id) (now id) (a id) (b id))]
                                              (merge (of id) d {:before (:path (a id)) :after (:path (b id))})
                                              (doseq [x [(a id) (b id)]] (fs/rmSync (:path x)))))) look)]
        {:boards (count (into (set (keys was)) (keys now))) :painted (count look) :equal (- (+ (count same) (count look)) (count changed))
         :changed (-> changed
                      (into (map #(assoc (of %) :is "new" :after (:path (b %)))) new)
                      (into (map #(assoc (of %) :is "gone" :before (:path (a %)))) gone))}))))

(defn look-at "The difference of a file with its version `since`: {:id :label :at}." [{:keys [file since out scale]}]
  (p/let [t0  (log/now)
          now (files/read-file (uuid/uuid file))
          old (server/rpc "get-file-snapshot" {:file-id (:id now) :id (uuid/uuid (:id since))})
          r   (compared (assoc (files/plain old) :id (:id now)) now {:out (str out "/" file) :scale (or scale 1)})]
    (assoc r :id file :file (:name now) :since since :seconds (log/secs t0))))
