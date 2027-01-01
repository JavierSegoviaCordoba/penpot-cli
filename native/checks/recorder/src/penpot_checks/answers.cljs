;; What the program of today says of a case: each check is called as it is. What it has written inside of a step, and cannot be called, is copied here as
;; it is there, with the name of its step.
(ns penpot-checks.answers
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.types.shape.layout :as ctl]
   [app.common.uuid :as uuid]
   [clojure.string :as str]
   [penpot-cli.carrying :as carrying]
   [penpot-cli.fixes :as fixes]
   [penpot-cli.following :as following]
   [penpot-cli.guard :as guard]
   [penpot-cli.own-places :as own-places]
   [penpot-cli.seen :as seen]
   [penpot-cli.verify :as verify]
   [penpot-page.values :as penpot]))

(defn- main-of "As `main-of` of laying_out.cljs." [file libs page-id objects]
  (fn [s] (try (seen/near-main {:file file :libs libs} {:page-id page-id :objects objects} s) (catch :default _ nil))))

(defn- by-page [data f] (into {} (map (fn [[id page]] [id (f id page)])) (:pages-index data)))

(defn- wants "As `follow!` of following.cljs." [faults]
  (let [token? (fn [attr] (str/starts-with? (name attr) "token-"))
        odd    (filter #(and (= :own (:kind %)) (or (:take %) (token? (:attr %)))) faults)]
    (reduce (fn [m {:keys [id attr want] own :take}]
              (cond-> m own (update-in [(uuid/uuid id) :own] merge own) (token? attr) (assoc-in [(uuid/uuid id) :tokens (keyword (subs (name attr) 6))] want))) {} odd)))

(defn- find-layer [data id] (some #(get-in % [:objects id]) (vals (:pages-index data))))

(defn- followed [data faults]
  (into {} (map (fn [[id want]] [id {:size (into {} (filter val) (select-keys (:own want) [:width :height])) :layer (#'following/as-asked (find-layer data id) want)}])) (wants faults)))

(defn- in-place "As `in-their-place!` of following.cljs." [data wants]
  (into {} (map (fn [[id {:keys [own tokens size]}]]
                  [id {:size size :layer (seen/with-place-tokens (reduce-kv (fn [s k v] (if (nil? v) (dissoc s k) (assoc s k v))) (find-layer data id) own) tokens)}])) wants))

(defn- carried "As `carry!` of carrying.cljs, as if nothing changed between a kind and the next one." [before data]
  (first (reduce (fn [[out done claimed] [kind page-id]]
                   (let [old (get-in before [:pages-index page-id :objects]) new (get-in data [:pages-index page-id :objects])
                         lost (when (and new (not (identical? new old))) (filter (fn [s] (and (not (contains? new (:id s))) (not (done (:id s))) (= kind (#'carrying/held s)))) (vals old)))
                         [pairs claimed] (reduce (fn [[l used] s] (if-let [id (#'carrying/place-for old new s kind used)] [(conj l [s id]) (conj used id)] [l used])) [[] claimed] lost)]
                     [(into out (map (fn [[s id]] [kind (:id s) id])) pairs) (into done (map (comp :id first)) pairs) claimed]))
                 [[] #{} #{}]
                 (for [kind [:swap :text :hidden] page-id (keys (:pages-index before))] [kind page-id]))))

(defn- aligned "As `carry-align!` of carrying.cljs: {id alignment}." [before data]
  (let [align-of #'carrying/align-of
        seen (into #{} (for [[_ {:keys [objects]}] (:pages-index before) [_ s] objects :when (and (cfh/text-shape? s) (:shape-ref s))] [(:shape-ref s) (align-of s)]))]
    (into {} (for [[page-id {old :objects}] (:pages-index before) :let [new (get-in data [:pages-index page-id :objects])] [id s] new :when (and (cfh/text-shape? s) (:shape-ref s))
                   :let [was (align-of (get old id)) now (align-of s)] :when (and was (not= was now) (seen [(:shape-ref s) now]))] [id was]))))

(defn- odd "As the end of `run` of worker.cljs: what the page, `end`, has and its changes, `here`, do not give." [here end]
  (let [odd (into [] (comp (mapcat (fn [[pid p]] (map (fn [s] [pid s]) (vals (:objects p))))) (keep (fn [[pid s]] (let [x (get-in here [:pages-index pid :objects (:id s)])] (when-not (identical? x s) (when-let [k (seq (remove #(or (= :position-data %) (= (get s %) (get x %))) (keys s)))] [(:name s) (vec k)]))))) (take 5)) (:pages-index end))]
    (when (seq odd) (str "the page has something that its changes do not give: " (pr-str odd)))))

;; Reading a colour is of the crate of the tokens: here it is given, as the page reads it.
(defn- paints [tokens] (into {} (for [{v :resolved-value} (vals tokens) :when (string? v) :let [c (penpot/value->color v)] :when c] [v c])))

(defn of
  "`file`: as it would be; `before`: its data as it was; `libs`: {id file} the other ones; `was`: {id data} of the libraries that changed."
  [{:keys [file before libs was asked allow tokens rules declared]}]
  (let [data (:data file) id (:id file) files (assoc libs id file)
        problems (guard/problems (assoc file :data before) file files asked (assoc was id before))
        faults   (:faults (verify/faults file files tokens declared rules))
        places   (seen/out-of-place before file files)
        sized    (fn [b] (into {} (select-keys b [:x :y :width :height])))]
    {:paints (paints tokens)
     :guard problems
     :allowed (mapv #(guard/allowed? allow %) problems)
     :verify (verify/faults file files tokens declared rules)
     :places places
     :places-mended (in-place data places)
     :followed (followed data faults)
     :moved (by-page data (fn [page-id {:keys [objects]}] (own-places/moved (get-in before [:pages-index page-id :objects]) objects (main-of file files page-id objects) #{})))
     :scale (by-page data (fn [page-id {:keys [objects]}] (into {} (keep (fn [s] (when-let [to (seen/out-of-scale objects s (main-of file files page-id objects))] [(:id s) (sized to)]))) (vals objects))))
     :lines (by-page data (fn [_ page] (mapv (fn [{:keys [shape is to]}] [(:id shape) is to]) (fixes/lines file files page))))
     :carried (carried before data)
     :aligned (aligned before data)
     :odd (odd before data)
     :laid-out (by-page data (fn [_ {:keys [objects]}] (into #{} (comp (filter ctl/any-layout?) (map :id)) (vals objects))))}))
