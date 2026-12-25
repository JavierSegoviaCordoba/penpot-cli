;; What reads and does not write: finding layers, checking a file, pictures.
(ns penpot-cli.looking
  (:require
   ["node:fs" :as fs]
   [app.common.files.helpers :as cfh]
   [app.common.files.tokens :as cfo]
   [app.common.types.tokens-lib :as ctob]
   [app.common.types.tokens-status :as ctos]
   [app.common.uuid :as uuid]
   [penpot-cli.edit :as edit]
   [penpot-cli.engine :as engine]
   [penpot-cli.files :as files]
   [penpot-cli.log :as log]
   [penpot-cli.read :as read]
   [penpot-cli.server :as server]
   [penpot-cli.verify :as verify]
   [penpot-cli.work :as work]
   [promesa.core :as p]))

(defn find-layers
  "Layers whose name or text has `what`, or the layer with that id."
  [{:keys [file what]}]
  (p/let [f (files/read-file (uuid/uuid file))]
    (let [w (.toLowerCase what) text (fn [s] (when (cfh/text-shape? s) (apply str (interpose " / " (keep :text (tree-seq :children :children (:content s)))))))]
      {:layers (into [] (comp (mapcat (fn [{:keys [name objects]}]
                                        (for [s (vals objects) :let [t (text s)]
                                              :when (or (= what (str (:id s))) (.includes (.toLowerCase (:name s)) w) (and t (.includes (.toLowerCase t) w)))]
                                          (let [up (cfh/get-parent-ids objects (:id s))]
                                            {:id (str (:id s)) :page name :board (:name (get objects (last (butlast up)))) :in (:name (get objects (:parent-id s))) :name (:name s) :type (:type s) :text t
                                             :box (mapv #(js/Math.round (get (:selrect s) %)) [:x :y :width :height]) :hidden (boolean (some #(:hidden (get objects %)) (cons (:id s) up)))
                                             :sizing [(:layout-item-h-sizing s) (:layout-item-v-sizing s)] :tokens (:applied-tokens s)}))))
                              (take 200))
                     (vals (get-in f [:data :pages-index])))})))

(defn layers-named
  "The layers that `name` can be: an id, a name, or the end of the way to it, \"Board > Row > Label\"."
  [{:keys [file name page]}]
  (p/let [f (files/read-file (uuid/uuid file))]
    (let [names (mapv #(.trim %) (.split name " > "))]
      {:layers (into [] (comp (mapcat (fn [{page-name :name :keys [objects]}]
                                        (when (or (nil? page) (= page page-name))
                                          (for [s (vals objects) :when (not= uuid/zero (:id s))
                                                :let [way (fn [] (mapv #(:name (get objects %)) (concat (reverse (butlast (cfh/get-parent-ids objects (:id s)))) [(:id s)])))]
                                                :when (or (= name (str (:id s))) (= name (:name s))
                                                          (and (next names) (= (last names) (:name s)) (= names (vec (take-last (count names) (cons page-name (way)))))))]
                                            {:id (str (:id s)) :type (:type s) :path (apply str (interpose " > " (cons page-name (way))))}))))
                              (take 50))
                     (vals (get-in f [:data :pages-index])))})))

(defn- check* [file]
  (p/let [pages (vals (get-in file [:data :pages-index]))
          _ (engine/load-fonts! (get @files/font-variants (:id file)) (mapcat #(vals (:objects %)) pages))]
    (mapv (fn [{:keys [id name objects]}]
            (let [r (engine/check-page id objects 0.5) sized (sort-by (comp - :size) (filter #(> (:size %) 0.5) (:moved r)))]
              (assoc (dissoc r :moved) :page name :moved (count (:moved r)) :resized (count sized) :names (take 8 (sort-by (comp - val) (frequencies (map :name sized)))))))
          pages)))

(defn check [fid] (p/mcat check* (files/read-file fid)))

(defn- not-looked-at
  "Without a theme on, no token has a value: it is a fault of the file and it is said, because nothing else would say that the values were not looked at."
  [f tokens]
  (when (and (nil? tokens) (some (fn [{:keys [objects]}] (some #(seq (:applied-tokens %)) (vals objects))) (vals (get-in f [:data :pages-index]))))
    [{:kind :value :attr :theme :id (str (:id f)) :page "" :name (:name f) :what "no theme is on, so the values of its tokens were not looked at"}]))

(defn- faults-of [f w]
  (p/let [libs (work/libs-of f w)
          {:keys [tokens]} (work/values-or-none f w)]
    (update (verify/faults f libs tokens (into {} (map (fn [[k v]] [(str (if (keyword? k) (name k) k)) (set (map keyword v))])) (:declared w))) :faults into (not-looked-at f tokens))))

(defn verify*
  "The state of a file against its components: nothing of its own but content, `check` at 0. `:declared` of the job: id -> attributes that it gave."
  [f w]
  (p/let [t0 (log/now)
          r (faults-of f w)
          t-look (log/secs t0)
          pages (check* f)
          moved (reduce + (map #(+ (:moved %) (count (:origin %))) pages)) sized (reduce + (map :resized pages))]
    (assoc r :file (:name f) :moved moved :resized sized :seconds (log/secs t0) :look t-look
           :state (if (and (empty? (:faults r)) (zero? moved) (zero? sized)) "RIGHT" "NOT RIGHT"))))

(defn verify-in-job
  "A library cannot be at 0: a piece inside another main has values of its own on purpose. In a job it is right when no value is against its token and it
  has no fault that it did not have before, layer by layer and attribute by attribute; only those are left in :faults, the count of before and now is said."
  [w id]
  (p/let [f (work/look w id) r (verify* f w) first' (get-in w [:first id])]
    (if-not (and (:is-shared first') (seq (:faults r)))
      r
      (p/let [was  (faults-of first' (-> w (assoc :now (:first w)) (dissoc :declared)))
              had  (into #{} (map (juxt :id :kind :attr)) (:faults was))
              left (filterv #(or (= :value (:kind %)) (not (had ((juxt :id :kind :attr) %)))) (:faults r))]
        (assoc r :faults left :library {:before (count (:faults was)) :now (count (:faults r)) :new (count left)}
               :state (if (and (empty? left) (zero? (:moved r)) (zero? (:resized r))) "RIGHT" "NOT RIGHT"))))))

(defn verify [{:keys [file declared]}] (p/let [f (files/read-file (uuid/uuid file))] (verify* f {:declared declared})))

(defn- with-theme
  "The file with the theme `path` (\"Group/Name\") on instead of the one of its group. Only in memory."
  [file source path]
  (let [lib (cfo/get-tokens-lib (:data source)) status (cfo/get-tokens-status (:data file))
        theme (or (ctob/get-theme-by-path lib path) (throw (ex-info (str "refused: no theme " path) {})))
        on (into [theme] (filter #(and (contains? (ctos/get-active-theme-ids status) (ctob/get-id %)) (not= (:group %) (:group theme)))) (ctob/get-themes lib))
        names (into #{} (mapcat :sets) on)
        set-ids (into #{} (comp (filter #(contains? names (ctob/get-name %))) (map ctob/get-id)) (ctob/get-sets lib))]
    (assoc-in file [:data :tokens-status] (ctos/make-tokens-status :active-theme-ids (into #{} (map ctob/get-id) on) :active-set-ids set-ids))))

(defn- fetch-image [id] (server/asset (str "/assets/by-file-media-id/" id) (str "picture " id)))

(defn- boards-named
  "Boards and components of the file by id or by a part of their name; all the boards of a page with \"page:Name\"."
  [data what]
  (into [] (mapcat (fn [{:keys [id name objects]}]
                     (let [tops (:shapes (get objects uuid/zero))
                           own  (into (set tops) (comp (filter :main-instance) (map :id)) (vals objects))
                           sel  (fn [w s] (or (= w (str (:id s))) (.includes (.toLowerCase (:name s)) (.toLowerCase w))))]
                       (for [w what :let [page (second (re-find #"^page:(.*)$" w))]
                             i (cond page (when (= page name) tops) (re-matches uuid/regex w) (when (contains? objects (uuid/uuid w)) [(uuid/uuid w)]) :else own)
                             :let [s (get objects i)] :when (or page (sel w s))]
                         {:page id :page-name name :id i :name (:name s)}))))
        (vals (:pages-index data))))

(defn picture
  "Pictures of boards from the file in memory, in each theme. Nothing is saved nor changed."
  [{:keys [file what themes scale out]}]
  (p/let [t0 (log/now)
          f (files/read-file (uuid/uuid file))
          sid (cfo/get-effective-tokens-source (:data f))
          source (if (= sid (:id f)) f (files/read-file sid))
          t-read (log/secs t0)
          found (into [] (distinct) (boards-named (:data f) what))
          _ (when (empty? found) (throw (ex-info "refused: no board or component with that name" {})))
          pages (into #{} (map :page) found)
          objs #(get-in f [:data :pages-index % :objects])
          t1 (log/now)
          {was :tokens fonts :fonts} (work/tokens-of f)
          sets (p/all (map (fn [t] (if (= t "as-is") (p/resolved [t nil]) (p/let [v (edit/token-values (with-theme f source t) source)] [t v]))) themes))
          t-tokens (log/secs t1)
          t2 (log/now)
          _ (engine/load-fonts! (get @files/font-variants (:id f)) (mapcat #(vals (objs %)) pages))
          inside (into {} (map (fn [{:keys [page id]}] [id (cfh/get-children-ids-with-self (objs page) id)])) found)
          _ (engine/load-images! fetch-image (mapcat (fn [{:keys [page id]}] (map #(get (objs page) %) (inside id))) found))
          t-load (log/secs t2)
          t3 (log/now)
          raw (into #{} (keep (fn [[o s]] (when (and (= :svg-raw (:type s)) (or (string? (:content s)) (seq (:content (:content s))))) o)))
                    (for [{:keys [page id]} found i (inside id)] [id (get (objs page) i)]))
          clock (volatile! {:theme 0 :scene 0 :paint 0 :write 0})
          timed (fn [k g] (let [a (log/now) r (g)] (vswap! clock update k + (- (log/now) a)) r))
          rows (into [] (for [[theme values] sets [page bs] (group-by :page found)
                              :let [objects (timed :theme #(if values (:objects (edit/with-values page (objs page) (into [] (comp (mapcat (comp inside :id)) (distinct)) bs) values was fonts)) (objs page)))
                                    _ (timed :scene #(engine/load-page! page objects))]
                              {:keys [id name page-name]} bs
                              :let [bytes (timed :paint #(engine/picture id (or scale 1)))
                                    short (.slice (.replace (.toLowerCase (first (.split name " @"))) (js/RegExp. "[^a-z0-9]+" "g") "-") 0 70)
                                    path (str out "/" short "." (.slice (str id) -6) (when values (str "." (.toLowerCase (last (.split theme "/"))))) ".png")]]
                          (do (timed :write #(fs/writeFileSync path bytes))
                              {:name name :page page-name :id (str id) :theme theme :path path :bytes (.-length bytes) :incomplete (contains? raw id)})))]
    {:unknown (into {} (for [[theme values] sets :when values]
                         [theme (into (sorted-map) (comp (mapcat (comp vals :applied-tokens)) (distinct)
                                                         (keep (fn [n] (let [t (get values n)] (when (nil? (:resolved-value t)) [n (pr-str (or (:errors t) "not in the active sets"))])))))
                                      (for [{:keys [page id]} found i (inside id)] (get (objs page) i)))]))
     :pictures rows :read t-read :tokens t-tokens :load t-load :paint (log/secs t3) :clock (update-vals @clock #(/ (js/Math.round %) 1000)) :seconds (log/secs t0)}))

(defn reading [{:keys [do file] :as e}]
  (p/let [f (files/read-file (uuid/uuid file)) links (server/rpc "get-file-libraries" {:file-id (:id f)}) libs (p/all (mapv #(files/read-file (:id %)) links))]
    (case do
      "tree" (read/tree f libs e) "layer" (read/layer f libs e) "components" (read/components f libs e)
      "tokens" (p/let [sid (cfo/get-effective-tokens-source (:data f)) source (if (or (nil? sid) (= sid (:id f))) f (files/read-file sid)) v (p/catch (work/tokens-of f) (fn [_] nil))]
                 (read/tokens (cfo/get-tokens-lib (:data source)) (:tokens v) e)))))
