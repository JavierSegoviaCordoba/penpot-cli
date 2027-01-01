;; Each small case of the oracle after its sync, and then broken in several places at random: in the copies, in the components or in the file as it was.
(ns penpot-checks.mixed
  (:require
   [app.common.uuid :as uuid]
   [penpot-checks.breaks :as breaks]
   [penpot-checks.random :as random :refer [chance? pick]]
   [penpot-oracle.small.all :as small]
   [penpot-oracle.sync :as sync]))

(defn- layers-of [data] (into [] (for [[page-id page] (:pages-index data) id (keys (:objects page)) :when (not= uuid/zero id)] [page-id id])))
(defn- break-layer [r data ids]
  (let [l (layers-of data)] (if (empty? l) data (let [[page-id id] (pick r l)] (update-in data [:pages-index page-id :objects id] #(breaks/layer r % ids))))))
;; The parent can have gone before: a layer may not come from nothing.
(defn- children-of [data page-id id f] (if (get-in data [:pages-index page-id :objects id]) (update-in data [:pages-index page-id :objects id :shapes] f) data))
(defn- without [data page-id id]
  (let [parent (get-in data [:pages-index page-id :objects id :parent-id])]
    (-> data (update-in [:pages-index page-id :objects] dissoc id) (children-of page-id parent (fn [l] (vec (remove #{id} l)))))))
(defn- once-more [data page-id id]
  (let [s (get-in data [:pages-index page-id :objects id]) new (uuid/next)]
    (-> data (assoc-in [:pages-index page-id :objects new] (-> s (assoc :id new) (dissoc :shapes))) (children-of page-id (:parent-id s) #(conj (vec %) new)))))
(defn- in-another-order [r data page-id id]
  (let [parent (get-in data [:pages-index page-id :objects id :parent-id])] (children-of data page-id parent (fn [l] (let [n (pick r [1 2])] (into (vec (drop n l)) (take n l)))))))
(defn- break-tree [r data]
  (let [l (layers-of data)] (if (empty? l) data (let [[page-id id] (pick r l)] (case (pick r [0 1 2]) 0 (without data page-id id) 1 (once-more data page-id id) (in-another-order r data page-id id))))))
(defn- broken [r data ids n] (reduce (fn [data _] (if (chance? r 0.15) (break-tree r data) (break-layer r data ids))) data (range n)))

(def ^:private every-kind [:content :layers :links :order :texts :names :hidden :components :tokens :sizes :outside])
(def ^:private rules
  [{} {} {:drawn ["Star"]} {:families ["(may|june)$" "^space\\.\\w$"]} {:own [{:component "Card|Badge" :path "Title|Back" :attrs ["width" "r1" "token-r1" "text-style"]}]} {:own [{:path "" :attrs ["height"]} {:component "Pan.l" :attrs ["fill" "order"]}]}])

(defn- input [c seed]
  (let [r (random/from seed) {:keys [task files]} (small/build c) id (:file task) before (get-in files [id :data]) after (:after (sync/run task files))
        ids   (into [] (comp (mapcat (fn [f] (map second (layers-of (:data f)))))) (vals files))
        was   (into {} (map (fn [[id f]] [id (:data f)])) (dissoc files id))
        libs  (into {} (map (fn [[id f]] [id (update f :data #(broken r % ids (pick r [0 0 1 3])))])) (dissoc files id))
        was   (if (chance? r 0.3) (update-vals was #(broken r % ids 2)) was)
        both  (broken r before ids (pick r [0 2 5])) start (if (chance? r 0.5) both before)
        ;; what was there before the sync is broken in both, so that it is not what changed
        after (if (identical? start both) (reduce (fn [data [page-id id]] (let [a (get-in before [:pages-index page-id :objects id]) b (get-in both [:pages-index page-id :objects id])]
                                                                            (if (or (nil? b) (= a b) (nil? (get-in data [:pages-index page-id :objects id]))) data (assoc-in data [:pages-index page-id :objects id] b)))) after (layers-of both)) after)]
    {:file (assoc (get files id) :data (broken r after ids (pick r [0 1 2 4 8]))) :before start :libs libs :was was :tokens breaks/tokens :rules (pick r rules) :shared? (chance? r 0.7)
     :allow (into #{} (repeatedly (pick r [0 0 2]) #(pick r (conj every-kind (keyword "layers:Card") (keyword "content:Hello John Doe")))))
     :asked (into {} (repeatedly (pick r [0 0 1 3]) (fn [] [(pick r ids) (into #{} (repeatedly 2 #(pick r every-kind)))])))
     :declared (into {} (repeatedly (pick r [0 1]) (fn [] [(str (pick r ids)) #{(pick r [:fill :width :order :token-fill])}])))}))

(defn cases "Lazy: each one is made when it is recorded. `seeds`: how many of each small case." [seeds]
  (for [[i c] (map-indexed vector small/cases) n (range seeds)] {:name (str "mixed/" (:name c) "-" n) :make #(input c (+ (* 1000 (inc i)) n))}))
