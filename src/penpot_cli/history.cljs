;; What a write changed, layer by layer, kept on disk: it goes back exactly, also when somebody else changed other things after it.
;; `delta` compares two states of a file; `back` gives the changes that put the first one back in the file as it is now.
(ns penpot-cli.history
  (:require
   [penpot-cli.exactly :as exactly]
   [penpot-cli.numbers :as numbers]
   ["node:fs" :as fs]
   [app.common.data :as d]
   [app.common.files.changes :as ch]
   [app.common.files.helpers :as cfh]
   [app.common.transit :as t]
   [app.common.types.fills :as fills]
   [app.common.types.path :as path]
   [app.common.types.tokens-lib :as ctob]
   [app.common.types.tokens-status :as ctos]
   [app.common.uuid :as uuid]
   [clojure.datafy :refer [datafy]]
   [clojure.string :as str]))

(def dir "Another folder for the proofs, so that they do not fill the one of the user." (or (.. js/process -env -PENPOT_CLI_HISTORY) "history"))

(defn- typed? [x] (not (or (nil? x) (coll? x) (number? x) (string? x) (boolean? x) (keyword? x) (uuid? x) (inst? x))))
(defn in-order "The order of the sets and themes counts: the last one wins." [x] (when (ctob/tokens-lib? x) [(map ctob/get-name (ctob/get-sets x)) (map ctob/get-id (ctob/get-themes x))]))

(defn same?
  "Equal but for the last decimals and for empty against missing."
  ([a b] (same? a b 0.001))
  ([a b far]
   (cond (identical? a b) true
         (and (number? a) (number? b)) (< (abs (- a b)) far)
         (or (nil? a) (nil? b)) (let [x (if (nil? a) b a)] (or (false? x) (and (coll? x) (empty? x))))
         (and (map? a) (map? b)) (every? #(same? (get a %) (get b %) far) (disj (into (set (keys a)) (keys b)) :modified-at)) ; the server writes its own time
         (and (sequential? a) (sequential? b)) (and (= (count a) (count b)) (every? true? (map #(same? %1 %2 far) a b)))
         (= a b) true
         (and (path/content? a) (path/content? b)) (same? (vec a) (vec b) far) ;; a drawing: its points, not its bytes
         (and (typed? a) (typed? b) (= (type a) (type b))) (or (= (t/encode-str a) (t/encode-str b))
                                                               (let [x (datafy a) y (datafy b)] (and (not (identical? x a)) (= (in-order a) (in-order b)) (same? x y far))))
         :else false)))

(defn- pictures-by-look "A value whose pictures are what they are, name, size and type, and not their id." [x]
  (cond (fills/fills? x) (mapv pictures-by-look (vec x))
        (map? x) (let [m (into {} (map (fn [[k v]] [k (pictures-by-look v)])) x)] (if (:mtype m) (dissoc m :id) m))
        (sequential? x) (mapv pictures-by-look x)
        :else x))
(defn as-saved?
  "Whether what the server has is what was sent. A picture that comes from another file, as the one of a component of a library, is copied by the server into
  the file, with an id of its own: that is what was asked, and nobody else's change. Not for the question of whether something changed: there an id counts."
  [a b]
  (or (same? a b) (same? (pictures-by-look a) (pictures-by-look b))))

(def by-id [:components :colors :typographies])
(def ^:private page-kept [:name :background :background-token :pixel-grid-color :pixel-grid-opacity :flows :guides :default-grids :plugin-data])
(def whole [:tokens-lib :tokens-status :own-tokens-status :tokens-source :plugin-data :options])

(defn- pairs [a b]
  (into {} (keep (fn [id] (let [x (get a id) y (get b id)] (when-not (or (identical? x y) (= x y)) [id [x y]])))) (into (set (keys a)) (keys b))))

(def ^:private place [:x :y :width :height :selrect :points :transform :transform-inverse])
(defn- unmoved
  "The attributes of `y` that only have noise against `x`. A place is taken whole or not at all, also when something else of the layer changed;
  what is not a place has to be the same to the last decimals: 0.30 and 0.33 are two opacities."
  [x y]
  (let [odd   (into #{} (remove #(= (get x %) (get y %))) (disj (into (set (keys x)) (keys y)) :modified-at :id :plugin-data)) ; what a plugin keeps is only written on purpose
        shape (cond-> place (or (path/content? (:content x)) (path/content? (:content y))) (conj :content))
        near? (every? #(same? (get x %) (get y %) 0.05) shape)
        rest' (remove (conj (set shape) :position-data) odd)]
    ;; empty where there was nothing is how the page leaves it; nothing where it was empty is noise
    (cond-> (into [] (filter #(and (some? (get x %)) (same? (get x %) (get y %)))) rest')
      near? (into (filter odd) shape)
      ;; the places of the words follow from the text and its box
      (and near? (odd :position-data) (same? (:content x) (:content y))) (conj :position-data))))

;; A hidden layer of a row or a column has no place of its own there: each update leaves it somewhere else, and nobody sees it.
(defn- unseen
  "The hidden layers that were hidden before and now are only somewhere else in the same row or column, with all that they have inside."
  [before after found]
  (let [ids   (into {} (map (fn [[id p]] [id p])) found)
        shift (fn [[x y]] (when (and (:selrect x) (:selrect y) (same? (:width (:selrect x)) (:width (:selrect y)) 0.05) (same? (:height (:selrect x)) (:height (:selrect y)) 0.05))
                            [(- (:x (:selrect y)) (:x (:selrect x))) (- (:y (:selrect y)) (:y (:selrect x)))]))
        stays? (fn [id] (let [x (get before id) y (get after id)] (and x (:layout y) (same? (:selrect x) (:selrect y) 0.05))))]
    (into #{} (mapcat (fn [[id [x y :as p]]]
                        (when-let [d (and x y (:hidden x) (:hidden y) (= (:parent-id x) (:parent-id y)) (stays? (:parent-id y)) (shift p))]
                          (let [inside (cfh/get-children-ids after id)]
                            (when (and (= (set inside) (set (cfh/get-children-ids before id)))
                                       (every? (fn [i] (let [q (get ids i)] (if q (some-> (shift q) (same? d 0.05)) (same? d [0 0] 0.05)))) inside))
                              (cons id (filter ids inside)))))))
          found)))

(defn still
  "Laying out again leaves what did not move some hundredths of a pixel away, and the places of the words of a centred text up to one: both are rounding.
  The changes that give back the numbers of `before`, so that a write only has what really changes."
  [before after]
  (into [] (mapcat (fn [[page-id b]]
                     (when-let [a (get-in before [:pages-index page-id])]
                      (let [found (pairs (:objects a) (:objects b)) away (unseen (:objects a) (:objects b) found)]
                       (keep (fn [[id [x y]]]
                               (when (and x y)
                                 (let [x (if (= :text (:type x)) (numbers/clean-shape x) x) ;; a text gets no number back that would break its lines
                                       odd (cond->> (unmoved x y)
                                             (away id) (into (filterv #(not= (get x %) (get y %)) (cond-> (conj place :position-data) (path/content? (:content x)) (conj :content))))
                                             true distinct)]
                                   (when (seq odd)
                                     {:type :mod-obj :id id :page-id page-id
                                      :operations (mapv (fn [k] {:type :set :attr k :val (get x k) :ignore-touched true :ignore-geometry true}) odd)}))))
                             found)))))
        (:pages-index after)))

(defn delta
  "What is different from `before` to `after`: {:pages {id {:objects {id [before after]} :page [before after]}} :new :gone :order :components ...}."
  [before after]
  (let [pa (:pages-index before) pb (:pages-index after)]
    (d/without-nils
     (merge
      {:pages (not-empty (into {} (keep (fn [[id b]] (when-let [a (get pa id)]
                                                       (let [o (when-not (identical? (:objects a) (:objects b)) (not-empty (pairs (:objects a) (:objects b))))
                                                             p [(select-keys a page-kept) (select-keys b page-kept)]]
                                                         (when (or o (not= (first p) (second p))) [id (cond-> {:name (:name b)} o (assoc :objects o) (not= (first p) (second p)) (assoc :page p))])))))
                                pb))
       :new (not-empty (into {} (remove #(contains? pa (key %))) pb)) :gone (not-empty (into {} (remove #(contains? pb (key %))) pa))
       :order (when (not= (:pages before) (:pages after)) [(:pages before) (:pages after)])}
      (into {} (map (fn [k] [k (when-not (identical? (k before) (k after)) (not-empty (pairs (k before) (k after))))])) by-id)
      (into {} (map (fn [k] [k (when-not (or (identical? (k before) (k after)) (same? (k before) (k after))) [(k before) (k after)])])) whole)))))

(defn nothing?
  "Whether a write would leave everything as it is: places and sizes within 0.01 of a pixel, and marks of date do not count. Any other number does: an opacity of
  0.080 is not one of 0.075."
  [delta]
  (let [far   (fn [k x y] (if (or (some #{k} place) (= k :position-data) (and (= k :content) (or (path/content? x) (path/content? y)))) 0.01 0.001))
        quiet (fn [m] (every? (fn [[_ [a b]]] (and a b (every? (fn [k] (let [x (get a k) y (get b k)] (or (= x y) (and (not= k :plugin-data) (same? x y (far k x y)))))) (disj (into (set (keys a)) (keys b)) :modified-at)))) m))]
    (and (every? #(contains? #{:pages :components} %) (keys delta))
         (every? (fn [p] (and (nil? (:page p)) (quiet (:objects p)))) (vals (:pages delta)))
         (quiet (:components delta)))))

(defn exact? "Whether two states of a file are the same but for the dates." [a b]
  (let [d (delta a b) quiet (fn [m] (every? (fn [[_ [a b]]] (and a b (exactly/alike? (dissoc a :modified-at) (dissoc b :modified-at)))) m))]
    (and (every? #(contains? #{:pages :components} %) (keys d)) (every? (fn [p] (and (nil? (:page p)) (quiet (:objects p)))) (vals (:pages d))) (quiet (:components d)))))

(declare back turned)
(defn forward "How each layer ends, said once: the changes that take `before` to the state after `delta`." [before delta]
  (:changes (back before (turned delta) true)))

(defn turned "The same delta the other way." [m]
  (let [turn (fn [m] (update-vals m (fn [[a b]] [b a])))]
    (cond-> (dissoc m :new :gone)
      (:pages m) (update :pages update-vals (fn [p] (cond-> p (:objects p) (update :objects turn) (:page p) (update :page (fn [[a b]] [b a])))))
      (:new m) (assoc :gone (:new m)) (:gone m) (assoc :new (:gone m))
      true (as-> m (reduce (fn [m k] (cond-> m (k m) (update k turn))) m by-id))
      true (as-> m (reduce (fn [m k] (cond-> m (k m) (update k (fn [[a b]] [b a])))) m (conj whole :order))))))

;; --- going back

(defn- back-list
  "The children: as before, with what somebody else added and without what they took away. nil when both ordered them differently."
  [a b c]
  (let [ina (set a) inb (set b) inc' (set c)
        common (fn [l s] (filterv s l))]
    (when (= (common b inc') (common c inb)) ;; nobody else changed the order of ours
      (let [gone  (into #{} (remove inc') b)
            theirs (filterv #(not (inb %)) c)
            base  (into [] (remove #(and (gone %) (inb %))) a)]
        (reduce (fn [l id] (if (some #{id} l) l
                               (let [before (last (take-while #(not= id %) c)) i (or (some-> (d/index-of l before) inc) (if before (count l) 0))]
                                 (into (conj (subvec l 0 i) id) (subvec l i)))))
                base (remove ina theirs))))))

(defn key-name "The whole word: a page can be called \"Home / Light\"." [k] (if (keyword? k) (subs (str k) 1) (str k)))
;; Penpot keeps what a plugin shares, `setSharedPluginData`, in `:shared/<namespace>`.
(defn marks-of "The keys that only say that something changed, as Penpot keeps them, from {\"namespace\" {\"key\" \"value\"}} of JSON." [marks]
  (into {} (map (fn [[space l]] [(keyword "shared" (key-name space)) (update-keys l key-name)])) marks))
(defn- back-data
  "[data conflicts] of what plugins saved in one place: `c`, as it is now, with the keys that went from `a` to `b` put back, one by one. `marks`: see
  `marks-of`; they are never a conflict, and take that value."
  [a b c marks]
  (let [at (fn [m] (into #{} (mapcat (fn [[space l]] (map #(vector space %) (keys l)))) m))]
    (reduce (fn [[t bad] [space key :as k]]
              (let [x (get-in a k) y (get-in b k) z (get-in c k) mark (when (not= (get a space) (get b space)) (get-in marks k))]
                (cond mark [(assoc-in t k mark) bad]
                      (or (= x y) (= z x)) [t bad]
                      (not= z y) [t (conj bad (str (name space) " " key))]
                      (nil? x) [(update t space dissoc key) bad]
                      :else [(assoc-in t k x) bad])))
            [c []] (into (at a) (at b)))))

(defn- data-changes "The changes that take the data of plugins of one place from `c` to `t`." [place c t]
  (into [] (mapcat (fn [[space l]] (keep (fn [key] (let [v (get l key)] (when (not= v (get-in c [space key])) (merge place {:type :set-plugin-data :namespace space :key key :value v}))))
                                         (into (set (keys l)) (keys (get c space))))))
        t))

(defn- back-layer
  "[target conflicts]: `c`, as it is now, with what went from `a` to `b` put back."
  [a b c]
  (reduce (fn [[t bad] k]
            (let [x (get a k) y (get b k) z (get c k)]
              (cond (= z x) [t bad]
                    (= z y) [(if (nil? x) (dissoc t k) (assoc t k x)) bad] ; nobody touched it: the very same value comes back
                    (or (as-saved? z y) (= k :position-data)) [(if (nil? x) (dissoc t k) (assoc t k x)) bad] ; also when `x` is as near: what is put back is exact
                    (and (some? x) (some? z) (same? z x)) [t bad]
                    (= k :plugin-data) (let [[l odd] (back-data x y z nil)] [(assoc t k l) (cond-> bad (seq odd) (conj k))])
                    (= k :shapes) (if-let [l (back-list x y z)] [(assoc t k l) bad] [t (conj bad k)])
                    :else [t (conj bad k)])))
          [c []] (into [] (remove #(= (get a %) (get b %))) (into (set (keys a)) (keys b)))))

(def ^:private quiet {:ignore-touched true :ignore-geometry true})
(defn- sets [page-id id from to]
  (let [ops (into [] (comp (remove #(= (get from %) (get to %))) (map (fn [k] (merge {:type :set :attr k :val (get to k)} quiet)))) (into (set (keys from)) (keys to)))]
    (when (seq ops) {:type :mod-obj :id id :page-id page-id :operations ops})))

(defn- back-page [now exact page-id {rows :objects [pa pb :as page] :page name' :name}]
  (let [objs   (get-in now [:pages-index page-id :objects])
        say    (fn [id s what] {:kind :others :page name' :id (str id) :name (:name s) :what what})
        added  (into {} (keep (fn [[id [a b]]] (when (and (nil? a) b) [id b]))) rows)
        lost   (into {} (keep (fn [[id [a b]]] (when (and a (nil? b) (not (contains? objs id))) [id a]))) rows)
        both   (keep (fn [[id [a b]]] (when (and a b) [id (get objs id) (when-let [c (get objs id)] (if exact [a []] (back-layer a b c)))])) rows)
        bad    (concat (keep (fn [[id c [_ ks]]] (cond (nil? c) (say id (first (get rows id)) "somebody deleted it after") (seq ks) (say id c (str "somebody changed it after: " (str/join ", " (map name ks)))))) both)
                       (mapcat (fn [[id b]] (when-let [c (when-not exact (get objs id))]
                                              (let [ks (remove #(or (= % :position-data) (as-saved? (get b %) (get c %))) (into (set (keys b)) (keys c)))]
                                                (when (seq ks) [(say id c (str "it is new and somebody changed it after: " (str/join ", " (map name ks))))]))))
                               added)
                       (keep (fn [[id a]] (when-not (or (contains? objs (:parent-id a)) (contains? lost (:parent-id a))) (say id a "the layer where it was is not there"))) lost))
        ;; from the top: a layer needs its parent
        deep   (fn deep [id] (if-let [p (get lost (:parent-id (get lost id)))] (inc (deep (:id p))) 0))
        adds   (mapv (fn [[id a]] {:type :add-obj :id id :page-id page-id :frame-id (:frame-id a) :parent-id (:parent-id a) :ignore-touched true :obj (cond-> a (:shapes a) (assoc :shapes []))})
                     (sort-by (comp deep key) lost))
        sim    (get-in (ch/process-changes now adds false) [:pages-index page-id :objects])
        goes   (into #{} (filter #(contains? objs %)) (keys added))
        want   (-> {} (into (map (fn [[id _ [t _]]] [id t])) both) (into lost) (into (map (fn [id] [id (update (get objs id) :shapes #(when % (filterv goes %)))])) goes))
        mods   (into [] (keep (fn [[id t]] (when (and t (contains? sim id)) (sets page-id id (get sim id) t)))) want)
        dels   (into [] (comp (remove #(goes (:parent-id (get objs %)))) (map (fn [id] {:type :del-obj :id id :page-id page-id :ignore-touched true}))) goes)
        ones   (fn [k type key'] (mapcat (fn [id] (let [x (get-in pa [k id]) y (get-in pb [k id])] (when (not= x y) [{:type type :page-id page-id key' id :params x}]))) (into (set (keys (k pa))) (keys (k pb)))))
        meta'  (when page
                 (concat (let [m (into {} (keep (fn [k] (when (not= (k pa) (k pb)) [k (k pa)]))) [:name :background :background-token :pixel-grid-color :pixel-grid-opacity])]
                           (when (seq m) [(assoc m :type :mod-page :id page-id)]))
                         (let [c (get-in now [:pages-index page-id :plugin-data])] (data-changes {:object-type :page :object-id page-id} c (first (back-data (:plugin-data pa) (:plugin-data pb) c nil))))
                         (ones :flows :set-flow :id) (ones :guides :set-guide :id) (ones :default-grids :set-default-grid :grid-type)))]
    {:changes (-> adds (into mods) (into dels) (into meta')) :conflicts bad}))

(defn- back-components [now rows]
  (reduce (fn [out [id [a b]]]
            (let [c (get-in now [:components id]) all (fn [a] (merge {:type :mod-component :id id} (select-keys a [:name :path :main-instance-id :main-instance-page :objects :annotation :variant-id :variant-properties :modified-at])))]
              (cond (nil? a) (cond-> out c (conj {:type :purge-component :id id}))
                    (nil? b) (conj out (merge {:type :add-component :id id} (select-keys a [:name :path :main-instance-id :main-instance-page :annotation :variant-id :variant-properties])) (all a))
                    (and (:deleted b) (not (:deleted a))) (conj out {:type :restore-component :id id :page-id (:main-instance-page a)} (all a))
                    (and (:deleted a) (not (:deleted b))) (conj out {:type :del-component :id id} (all a))
                    :else (conj out (all a)))))
          [] rows))

(defn- same-component? [a b] (same? (dissoc a :modified-at :objects) (dissoc b :modified-at :objects)))

(defn- on [status] (if status {:theme-ids (ctos/get-active-theme-ids status) :set-ids (ctos/get-active-set-ids status)} {:theme-ids #{} :set-ids #{}}))

(defn back
  "The changes that put back in `now` what the write of `delta` changed. {:changes [...] :conflicts [{:kind :page :id :name :what}]}: what somebody
  else changed in the same place is a conflict; what they changed anywhere else stays. With `exact`, `now` is just the state after `delta` and
  each layer ends as it was to the last decimal. `marks`: see `back-data`."
  [now {:keys [pages new gone order components colors typographies] :as delta} & [exact marks]]
  (let [rows   (mapv (fn [[id p]] (if (get-in now [:pages-index id]) (back-page now exact id p) {:changes [] :conflicts [{:kind :others :page (:name p) :name (:name p) :what "somebody deleted the page after"}]})) pages)
        moved  (fn [k word m] (keep (fn [[id [a b]]] (let [c (get-in now [k id])] (when-not (or (= c a) (= c b) (and b c (same-component? b c)) (and a c (same-component? a c)) (and (nil? b) (nil? c)))
                                                                                    {:kind :others :id (str id) :name (:name (or c b a)) :what (str "somebody changed this " word " after")}))) m))
        single (fn [k] (when-let [[a b] (get delta k)] (let [c (get now k)] (cond (same? c a) nil (same? c b) [a] :else :bad))))
        flat   (fn [k add mod del key'] (mapcat (fn [[id [a b]]] (let [c (get-in now [k id])] (cond (nil? a) (when c [{:type del :id id}]) (nil? c) [{:type add key' a}] :else [{:type mod key' a}]))) (get delta k)))
        status (single :tokens-status) own (single :own-tokens-status) lib (single :tokens-lib) source (single :tokens-source)
        [saved odd] (when-let [[a b] (:plugin-data delta)] (back-data a b (:plugin-data now) marks))]
    {:conflicts (into (into [] (mapcat :conflicts) rows)
                      (concat (moved :components "component" components) (moved :colors "colour" colors) (moved :typographies "typography" typographies)
                              (keep (fn [[id p]] (let [c (get-in now [:pages-index id])] (when (and c (not (same? (:objects c) (:objects p)))) {:kind :others :page (:name p) :name (:name p) :what "it is a new page and somebody changed it after"}))) new)
                              (keep (fn [[k v]] (when (= v :bad) {:kind :others :name (name k) :what "somebody changed the tokens after"})) {:tokens-status status :own-tokens-status own :tokens-lib lib :tokens-source source})
                              (map (fn [k] {:kind :others :name "file" :what (str "somebody changed the data of a plugin after: " k)}) odd)
                              (when (:options delta) [{:kind :others :name "file" :what "its options cannot go back by themselves"}])))
     :changes (-> []
                  (into (map (fn [[_ p]] {:type :add-page :page p})) gone)
                  (into (mapcat :changes) rows)
                  (into (when saved (data-changes {:object-type :file} (:plugin-data now) saved)))
                  (into (back-components now components))
                  (into (flat :colors :add-color :mod-color :del-color :color)) (into (flat :typographies :add-typography :mod-typography :del-typography :typography))
                  (into (when (vector? lib) [{:type :set-tokens-lib :tokens-lib (first lib)}]))
                  (into (when (vector? source) [{:type :set-tokens-source :file-id (:id now) :library-id (first source)}]))
                  (into (when (vector? own) [(into {:type :set-own-tokens-status} (on (first own)))]))
                  (into (when (vector? status) [(into {:type :set-tokens-status} (on (first status)))]))
                  (into (comp (filter #(get-in now [:pages-index %])) (map (fn [id] {:type :del-page :id id}))) (keys new))
                  (into (when order (map-indexed (fn [i id] {:type :mov-page :id id :index i}) (first order)))))}))

;; --- on disk: history/<id>.json says what happened; history/<id>.<n>.delta what changed in each file

(defn- path [& xs] (str dir "/" (apply str xs)))
(defn put! "Whole or nothing: never half a file." [name text]
  (fs/mkdirSync dir #js {:recursive true}) (fs/writeFileSync (path name ".new") text) (fs/renameSync (path name ".new") (path name)))
(defn- text-of [x] (js/JSON.stringify (clj->js x :keyword-fn key-name) nil 1))
(defn put-record! [r] (put! (str (:id r) ".json") (text-of r)) r)
(defn put-request! "What was asked, as it was written: <id>.job." [id r] (put! (str id ".job") (text-of r)))
(defn request [id] (try (js->clj (js/JSON.parse (fs/readFileSync (path id ".job") "utf8")) :keywordize-keys true) (catch :default _ nil)))
(defn record [id] (try (js->clj (js/JSON.parse (fs/readFileSync (path id ".json") "utf8")) :keywordize-keys true) (catch :default _ nil)))
(defn records "All of them, the oldest first." [] (sort-by (juxt (comp str :at) :id) (into [] (comp (filter #(str/ends-with? % ".json")) (map #(subs % 0 (- (count %) 5))) (keep record))
                       (try (js->clj (fs/readdirSync dir)) (catch :default _ [])))))
(defn put-delta! [id n m] (put! (str id "." n ".delta") (t/encode-str m)))
(defn put-parts! "The layers of each part, [page layer], of a save that goes in parts." [id n lists] (put! (str id "." n ".parts") (t/encode-str lists)))
(defn read-parts [id n] (try (t/decode-str (fs/readFileSync (path id "." n ".parts") "utf8")) (catch :default _ nil)))
(defn there? "Whether a part is on the server: every layer that changed is there as it had to end." [data {:keys [pages]} ids]
  (every? (fn [[page-id id]]
            (if-let [[a b] (get-in pages [page-id :objects id])]
              (let [c (get-in data [:pages-index page-id :objects id])]
                (if (or (nil? a) (nil? b)) (= (nil? b) (nil? c))
                    (and c (every? #(or (= % :position-data) (= % :modified-at) (same? (get b %) (get c %))) (remove #(= (get a %) (get b %)) (into (set (keys a)) (keys b)))))))
              true))
          ids))

(defn read-delta [id n]
  (t/decode-str (try (fs/readFileSync (path id "." n ".delta") "utf8") (catch :default _ (throw (ex-info (str "what \"" id "\" changed is not kept any more: use `restore` with its version") {:state "NOTHING WRITTEN"}))))))

;; A write that goes on has a clock: another program of the same folder does not take it for a cut one.
(defn beat! [id] (put! (str id ".beat") (str js/process.pid)))
(defn alive? [id]
  (try (let [pid (js/Number (fs/readFileSync (path id ".beat") "utf8"))]
         (and (< (- (js/Date.now) (.-mtimeMs (fs/statSync (path id ".beat")))) 15000) (do (js/process.kill pid 0) true)))
       (catch :default _ false)))
(defn quiet! [id] (try (fs/unlinkSync (path id ".beat")) (catch :default _ nil)))

(def most 60)
(defn can-undo? [r] (and (contains? #{"SAVED" "ROLLBACK FAILED"} (:state r)) (not (:undone r))))
(defn kept
  "The writes whose changes stay on disk: the last `most` of each file, so the writes in one file never take the undo of another, and the last ones of all."
  [records]
  (let [ids (fn [r] (into #{} (map :id) (:files r)))]
    (first (reduce (fn [[keep' seen] r]
                     (if (or (= "WRITING" (:state r)) (and (can-undo? r) (some #(< (get seen % 0) most) (ids r))))
                       [(conj keep' (:id r)) (if (can-undo? r) (reduce (fn [m id] (update m id (fnil inc 0))) seen (ids r)) seen)]
                       [keep' seen]))
                   [(into #{} (map :id) (take-last most records)) {}] (reverse records)))))
(defn prune!
  "Takes away what the older writes changed; what happened stays written. Gives the ones that could be undone until now, to say it. It comes after a write that
  is saved, so it never fails: a file that somebody else has open, or took away already, is left for the next write."
  []
  (let [all (records) by (into {} (map (juxt :id identity)) all) stay (kept all) of #(str/replace % #"\.\d+\.(delta|parts)$" "")
        old (into [] (filter #(and (re-find #"\.\d+\.(delta|parts)$" %) (contains? by (of %)) (not (contains? stay (of %))))) (js->clj (fs/readdirSync dir)))]
    (doseq [f old] (try (fs/unlinkSync (path f)) (catch :default _ nil)))
    (into [] (comp (filter #(str/ends-with? % ".delta")) (remove #(fs/existsSync (path %))) (map of) (distinct) (filter (comp can-undo? by))) old)))
(defn delta? "Whether what a write changed in its file `n` is still on disk." [id n] (fs/existsSync (path id "." n ".delta")))
(defn new-id
  "Readable and in order: 1224-2359-till-chips. An empty record keeps it, that nobody reads as one: another that starts at the same moment gets another name."
  [name]
  (let [now (js/Date.) two #(.padStart (str %) 2 "0")
        slug (-> (.normalize (str/lower-case (or name "change")) "NFD") (str/replace #"[^a-z0-9]+" "-") (str/replace #"^-|-$" "") (as-> s (subs s 0 (min 30 (count s)))))
        base (str (two (inc (.getMonth now))) (two (.getDate now)) "-" (two (.getHours now)) (two (.getMinutes now)) (two (.getSeconds now)) "-" slug)]
    (fs/mkdirSync dir #js {:recursive true})
    (loop [n 1]
      (let [id    (if (= n 1) base (str base "-" n)) file (path id ".json")
            mine? (try (fs/closeSync (fs/openSync file "wx")) true (catch :default e (if (or (= "EEXIST" (.-code e)) (fs/existsSync file)) false (throw e))))]
        (if mine? id (recur (inc n)))))))
