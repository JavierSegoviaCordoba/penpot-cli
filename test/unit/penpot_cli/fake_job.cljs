;; A job without a server and without page processes: small files in memory, and pieces that add a page with their name to their file, or fail.
(ns penpot-cli.fake-job
  (:require
   [app.common.files.changes :as ch]
   [app.common.uuid :as uuid]
   [penpot-cli.history :as history]
   [penpot-cli.jobs :as jobs]
   [penpot-cli.pages :as pages]
   [penpot-cli.tree :as tree]
   [promesa.core :as p]))

(defn id [n] (str "3f1c0000-0000-8000-8000-" (.padStart (str n) 12 "0")))
(def ^:private page (uuid/uuid (id 900)))

(defn layer "The layer that is inside the board `n` of a file." [n] (id (+ n 100)))
(defn- boards "Five boards with a layer in each one; the ones of `mains` are the main of a component."
  [mains]
  (into {uuid/zero {:id uuid/zero :type :frame :shapes (mapv (comp uuid/uuid id) (range 11 16))}}
        (mapcat (fn [n] (let [b (uuid/uuid (id n)) l (uuid/uuid (layer n))]
                          [[b (cond-> {:id b :parent-id uuid/zero :type :frame :shapes [l]} (contains? mains n) (assoc :main-instance true))] [l {:id l :parent-id b :type :rect}]])))
        (range 11 16)))
(defn- file [{:keys [id name mains]}]
  {:id (uuid/uuid id) :name name :revn 1 :data {:pages [page] :pages-index {page {:id page :name "Start" :objects (boards (set mains))}}}})
(defn pages-of "The pages that the pieces added to a file." [f] (mapv #(get-in f [:data :pages-index % :name]) (rest (get-in f [:data :pages]))))

(defn- doors
  "`files`: [{:id :name :mains :libraries [ids]}]. `saved` takes what a save would write: {name of the file: [pieces]}. `ends`: instead of that, how a save ends.
  `behind`: what says which libraries a file has not taken yet."
  [files saved ends behind]
  (let [there (into {} (map (fn [f] [(uuid/uuid (:id f)) (file f)])) files) uses (into {} (map (juxt :id :libraries)) files)
        look  (fn [w id] (or (get-in w [:now id]) (get there id)))
        tree  {:look look :links (fn [id] (mapv #(hash-map :id (uuid/uuid %)) (get uses (str id)))) :behind (or behind (fn [_ _ _] [])) :stale? (fn [_ _] false)
               :put (fn [w {:keys [id] :as f} data _ _] (-> w (update-in [:first id] #(or % f)) (assoc-in [:now id] (assoc f :data data))))
               :users-of (fn [{:keys [id]}] (into [] (comp (filter #(some #{(str id)} (:libraries %))) (map (comp uuid/uuid :id))) files))
               :changed (fn [_ _] {:tokens? true}) :source-of (fn [f] (some-> (first (get uses (str (:id f)))) uuid/uuid))
               :with-pictures (fn [_ ops _] ops) :mark! (fn [_ _] nil)}]
    {:compute (fn [pieces opts] (tree/work-out tree {} pieces opts))
     :known (fn [ids] {:files (into {} (map (fn [id] [id (get there (uuid/uuid id))])) ids) :libraries uses})
     :open identity :now (constantly 0) :secs (constantly 0) :report (constantly []) :verify (constantly nil)
     :stop! (fn [state why m] (throw (ex-info why (assoc m :state state))))
     :end (fn [w _ {:keys [dry]}] (when ends (ends)) (when-not dry (reset! saved (into {} (map (fn [[_ f]] [(:name f) (pages-of f)])) (:now w)))) {:state (if dry "DRY RUN" "SAVED")})}))

(defn- page-process
  "Does the steps as worker.cljs: one whose `:after` failed is not tried. `fails?` says of an operation whether it does, or {:engine ...}, that its row has too; `tried` takes the ones that were tried."
  [fails? tried]
  (fn [task & [_]]
    (p/let [{:keys [steps]} (task)]
      {:read 0.1 :open 0.1
       :rows (reduce (fn [rows {:keys [ops after] :as step}]
                       (let [bad (some (fn [i] (when (some (rows i) [:failed :skipped]) i)) after) named (or (:named (first ops)) "update")
                             fails (when-not bad (swap! tried conj named) (fails? named step))]
                         (conj rows (cond bad {:skipped bad}
                                          fails (merge {:failed (str named " cannot be done")} (when (map? fails) fails))
                                          :else {:redo [{:type :add-page :id (uuid/next) :name named}]}))))
                     [] steps)})))

(defn run
  "Resolves to {:answer or :error, its data :states {piece state} :why {piece why} :saved {file [pieces]} or nil :tried [pieces] :records of the history}."
  [files pieces {:keys [fails? independent dry ends behind]}]
  (let [saved (atom nil) tried (atom []) records (atom []) before [pages/run! history/put-record! history/put-request! history/request]
        put   (fn [[a b c d]] (set! pages/run! a) (set! history/put-record! b) (set! history/put-request! c) (set! history/request d))
        named (fn [x] (if (:ops x) (update-in x [:ops 0] assoc :named (:piece x)) x))
        end   (fn [m rows] (merge m {:states (mapv (juxt :piece :state) rows) :why (into {} (map (juxt :piece :why)) rows) :saved @saved :tried @tried :records @records}))]
    (put [(page-process fails? tried) (fn [r] (swap! records conj r)) (fn [_ _] nil) (fn [_] nil)])
    (->> (p/do (jobs/run (doors files saved ends behind) {:dry dry :independent independent :request {:name "seven" :pieces (mapv (fn [x] (if (:pieces x) (update x :pieces (partial mapv named)) (named x))) pieces)}}))
         (p/fmap (fn [r] (end {:answer r} (:pieces r))))
         (p/merr (fn [e] (p/resolved (end {:error (ex-message e) :data (ex-data e)} (:pieces (ex-data e))))))
         (p/fnly (fn [_ _] (put before))))))
