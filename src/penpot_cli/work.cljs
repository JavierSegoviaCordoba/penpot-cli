;; A job in memory, before anything is written: {:first {id file as it was read} :now {id file as the job has it} :redo {id [changes]}
;; :asked {id {layer #{kinds}}} :names {"$x" id} :declared {layer #{attributes}} :after [what is done once it is all saved]}. A command alone is a job of one piece.
(ns penpot-cli.work
  (:require
   [app.common.files.changes :as ch]
   [app.common.files.changes-builder :as pcb]
   [app.common.files.helpers :as cfh]
   [app.common.files.tokens :as cfo]
   [app.common.logic.libraries :as cll]
   [app.common.time :as ct]
   [app.common.types.tokens-lib :as ctob]
   [app.common.types.file :as ctf]
   [cuerdas.core :as str]
   [penpot-cli.copies :as copies]
   [penpot-cli.edit :as edit]
   [penpot-cli.engine :as engine]
   [penpot-cli.files :as files]
   [penpot-cli.log :as log]
   [penpot-cli.more :as more]
   [penpot-page.modifiers :as hm]
   [promesa.core :as p]))

(defn changed-components [library since]
  (into [] (comp (filter #(and (:modified-at %) (pos? (compare (js/Number (.valueOf (:modified-at %))) since)))) (map :id)) (vals (get-in library [:data :components]))))

(defn sync-changes "`first?`: stops at the first change, only to know if there is any, as the page does before it offers \"Update\"." [file libs library since & [first?]]
  (let [fid (:id file) lid (:id library) libs (assoc libs fid file)
        run (fn [type asset] (:redo-changes (cll/generate-sync-file-changes (pcb/empty-changes nil) nil type fid asset lid libs fid (boolean first?))))]
    (if since
      (into [] (mapcat #(run :components %)) (changed-components library since))
      (vec (run nil nil)))))

;; Lays out what `redo` touched, page by page. `edits`: page-id -> {:frames :resize} asked by hand.
(defn settle [file before data redo & {:keys [edits boards]}]
  (log/log! "settle" (:name file) (count redo))
  (let [lib-frames (into #{} (mapcat (fn [c] (map #(vector (:page-id c) (:id %)) (ch/frames-changed before c)))) redo)
        frames (group-by first (into lib-frames (mapcat (fn [[p {:keys [frames]}]] (map #(vector p %) frames))) edits))
        pages  (into (set (keys frames)) (keys edits))
        by-page (group-by :page-id redo)
        t (log/now)]
    (p/let [_ (engine/load-fonts! (get @files/font-variants (:id file))
                                  (mapcat #(vals (get-in data [:pages-index % :objects])) pages))]
      (let [fonts (log/secs t)
            results (mapv (fn [page-id]
                            (let [a (log/now)
                                  texts (into (set (get-in edits [page-id :texts])) (hm/sync-auto-grow-text-ids-on-page {:redo-changes redo} page-id (get-in before [:pages-index page-id :objects])))
                                  [objects r report] (engine/settle-page page-id (get-in data [:pages-index page-id :objects]) (map second (get frames page-id)) texts
                                                                         (into #{} (keep :id) (get by-page page-id))
                                                                         :resize (get-in edits [page-id :resize]) :token-resize (get-in edits [page-id :token-resize]) :boards boards)
                                  {objects :objects still :redo} (copies/hidden-still page-id (get-in data [:pages-index page-id :objects]) objects)
                                  r (into (vec r) still)]
                              {:page page-id :objects objects :redo r :report (assoc report :shapes (count objects) :changes (count r) :s (log/secs a))}))
                          pages)
            extra (into [] (mapcat :redo) results)]
        {:data (if (seq extra) (ch/process-changes data extra false) data) :redo (into (vec redo) extra) :fonts fonts :pages (mapv :report results)}))))

(defn look [w id] (or (get-in w [:now id]) (files/read-file id)))

(defn put-in [w {:keys [id] :as file} data redo asked]
  (-> w (update-in [:first id] #(or % file)) (assoc-in [:now id] (assoc file :data data)) (update-in [:redo id] (fnil into []) redo) (update-in [:asked id] #(merge-with into % asked))))

(defn- not-there "Only what is not there any more is left out; a server that does not answer is said, never taken for nothing." [e]
  (if (re-find #" (403|404) " (str (ex-message e))) nil (throw e)))

(defn libs-of
  "The libraries of a file and the ones that these use, in memory: id -> file."
  [file & [w]]
  (p/loop [todo [file] libs {}]
    (if-let [f (first todo)]
      (p/let [ids (into #{} (comp (mapcat (comp vals :objects)) (keep :component-file) (remove #(or (= % (:id file)) (contains? libs %)))) (vals (get-in f [:data :pages-index])))
              new (p/all (mapv (fn [id] (p/catch (p/do (look w id)) not-there)) ids))
              new (filterv some? new)]
        (p/recur (into (vec (rest todo)) new) (into libs (map (juxt :id identity)) new)))
      libs)))

(defn locate [file id]
  (or (some (fn [[p {:keys [objects]}]] (when (contains? objects id) p)) (get-in file [:data :pages-index]))
      (throw (ex-info (str "no layer " id) {}))))

;; The values of the tokens and the fonts already used: kept while the file that has the tokens does not change.
(defonce token-cache (atom {}))

(defn tokens-of [file & [w]]
  (p/let [sid    (cfo/get-effective-tokens-source (:data file))
          source (if (= sid (:id file)) file (look w sid))
          lib    (cfo/get-tokens-lib (:data source))
          key    [sid (:revn source) (cfo/get-tokens-status (:data file))]
          known  (get @token-cache key)]
    (or (when (identical? lib (:lib known)) known)
        (p/let [status (cfo/get-tokens-status (:data file))
                none? (or (nil? lib) (ctob/empty-lib? lib))
                _ (when (and (not none?) (or (nil? status) (empty? (cfo/get-tokens-in-active-sets status lib))))
                    (throw (ex-info (str "refused: \"" (:name file) "\" has no active theme, so its tokens have no value (`penpot-cli themes` turns them on)") {})))
                values (if none? {} (edit/token-values file source))]
          (log/log! "tokens" (count values) "source" sid "file" (:id file))
          (let [r {:tokens values :fonts (edit/known-fonts [source file] (get @files/font-variants (:id file))) :lib lib}] (reset! token-cache {key r}) r)))))

(defn values-or-none
  "The values of the tokens, or nil when the file has no theme on. Any other fault is said."
  [file & [w]]
  (p/catch (tokens-of file w) (fn [e] (if (str/starts-with? (str (ex-message e)) "refused") nil (throw e)))))

(defn edit-pages
  "The changes asked by hand, page by page, before laying out: page-id -> state of `edit/apply-edits`."
  [file edits & [w]]
  (p/let [{:keys [tokens fonts]} (when (some #(seq (:tokens %)) edits) (tokens-of file w))]
    (into {} (map (fn [[page-id es]] [page-id (edit/apply-edits page-id (get-in file [:data :pages-index page-id :objects]) es tokens fonts)]))
          (group-by #(locate file (:id %)) edits))))

;; Penpot counts a component as changed when its main only moves on the board (one that grows moves the ones beside it),
;; and copies it to all its copies for nothing. Here a layer that moves together with its main is not a change.
;; (`content` is here for drawings: their points; the letters of a text are always a change.)
(def ^:private place-attrs #{:selrect :points :x :y :width :height :transform :transform-inverse :position-data :content})

(defn- moved-with? [objects objects' id root-id]
  (let [s (:selrect (get objects id)) s' (:selrect (get objects' id)) r (:selrect (get objects root-id)) r' (:selrect (get objects' root-id))
        near (fn [a b] (< (abs (- a b)) 0.01))]
    (and s s' r r'
         (near (:width s) (:width s')) (near (:height s) (:height s'))
         (near (- (:x s') (:x s)) (- (:x r') (:x r))) (near (- (:y s') (:y s)) (- (:y r') (:y r))))))

(defn changed-mains [before after redo]
  (into #{}
        (mapcat (fn [{:keys [type id page-id operations] :as change}]
                  (let [objects (get-in before [:pages-index page-id :objects])
                        text?   (and (cfh/text-shape? (get objects id)) (some #(= :content (:attr %)) operations))]
                    (if (and (not text?) (= type :mod-obj) page-id (every? #(or (not= :set (:type %)) (contains? place-attrs (:attr %))) operations))
                      (let [objects' (get-in after [:pages-index page-id :objects])]
                        (keep (fn [parent] (let [p (get objects parent)] (when (and (:main-instance p) (not (moved-with? objects objects' id parent))) (:component-id p))))
                              (cons id (cfh/get-parent-ids objects id))))
                      (ch/components-changed before change)))))
        redo))

(defn follow
  "The components of the file that `redo` changed: marks them and takes them to their copies in the same file, level by level,
  as the page does after every change. Returns [data redo ids of components]."
  [file before data redo]
  (p/loop [before before data data all (vec redo) last redo done #{} n 0]
    (let [ids (changed-mains before data last)]
      (log/log! "follow" n (count last) "components" (count ids))
      (if (or (empty? ids) (> n 8))
        [data all done]
        (let [touch (:redo-changes (reduce #(pcb/update-component %1 %2 (fn [c] (assoc c :modified-at (ct/now))))
                                           (-> (pcb/empty-changes nil) (pcb/with-library-data data)) ids))
              data' (ch/process-changes data touch false)
              file' (assoc file :data data')
              sync  (into [] (mapcat #(:redo-changes (cll/generate-sync-file-changes (pcb/empty-changes nil) nil :components (:id file) % (:id file) {(:id file) file'} (:id file)))) ids)]
          (if (empty? sync)
            [data' (into all touch) (into done ids)]
            (p/let [r (settle file data' (ch/process-changes data' sync false) sync)]
              (p/recur data' (:data r) (-> all (into touch) (into (:redo r))) (:redo r) (into done ids) (inc n)))))))))

(defn pending?
  "Whether `file` has updates of `library` still to accept."
  [file library synced-at]
  (boolean (seq (ctf/used-assets-changed-since (:data file) library synced-at))))

(defn report
  "What a set of changes does to one file, layer by layer."
  [file before after redo asked]
  (let [ids   (into [] (comp (filter #(= :mod-obj (:type %))) (map (juxt :page-id :id)) (distinct)) redo)
        shape (fn [d [p id]] (get-in d [:pages-index p :objects id]))
        r1    (fn [n] (/ (js/Math.round (* 10 n)) 10))
        box   (fn [s] (let [{:keys [x y width height]} (:selrect s)] [(r1 x) (r1 y) (r1 width) (r1 height)]))
        rows  (map (fn [[p id :as k]] (let [a (shape before k) b (shape after k)]
                                        {:page (get-in before [:pages-index p :name]) :id (str id) :name (:name a) :a a :b b :from (box a) :to (box b)})) ids)
        ;; every layer that is only on one side, also the ones that come or go inside another
        only  (fn [x y] (reduce + (map (fn [[p {:keys [objects]}]] (let [o (get-in y [:pages-index p :objects])] (if (identical? o objects) 0 (count (remove #(contains? o %) (keys objects)))))) (:pages-index x))))
        rows  (filter #(and (:a %) (:b %)) rows)
        far?  (fn [i j {:keys [from to]}] (or (> (abs (- (nth from i) (nth to i))) 0.6) (> (abs (- (nth from j) (nth to j))) 0.6)))
        text  (fn [s] (when (cfh/text-shape? s) (apply str (keep :text (tree-seq :children :children (:content s))))))]
    {:file (:name file) :asked (count asked) :new (only after before) :gone (only before after)
     :resized (into [] (comp (filter #(far? 2 3 %)) (map #(select-keys % [:page :id :name :from :to])) (take 60)) rows)
     :resized-count (count (filter #(far? 2 3 %) rows))
     :only-moved (count (filter #(and (not (far? 2 3 %)) (far? 0 1 %)) rows))
     :moved (into [] (comp (filter #(and (not (far? 2 3 %)) (far? 0 1 %))) (map #(select-keys % [:page :id :name :from :to])) (take 60)) rows)
     :texts (into [] (comp (filter #(not= (text (:a %)) (text (:b %)))) (map #(hash-map :name (:name %) :from (text (:a %)) :to (text (:b %)))) (take 60)) rows)
     :hidden (into [] (comp (filter #(not= (boolean (:hidden (:a %))) (boolean (:hidden (:b %))))) (map #(hash-map :name (:name %) :hidden (boolean (:hidden (:b %))))) (take 60)) rows)
     :tokens (into [] (comp (filter #(not= (:applied-tokens (:a %)) (:applied-tokens (:b %))))
                            (map (fn [{:keys [name id a b]}]
                                   (let [x (:applied-tokens a) y (:applied-tokens b)]
                                     {:name name :id id :lost (into {} (remove #(contains? y (key %))) x) :new (into {} (remove #(= (val %) (get x (key %)))) y)})))
                            (take 60)) rows)}))

(defn with-values-of
  "The layers of `file` take the values that their tokens have now, where they have another one, as \"Update\" does in the page. [data redo]"
  [file w data redo]
  (p/let [{:keys [tokens fonts]} (values-or-none file w)
          old   (if tokens (more/stale data tokens fonts) {})
          pages (if (seq old) (more/new-values data tokens {} fonts old) {}) x (into [] (mapcat :redo) (vals pages))
          [data redo] (if (empty? pages) [data redo]
                          (p/let [r (settle file data (ch/process-changes data x false) x :edits pages) [d x _] (follow file data (:data r) (:redo r))] [d (into redo x)]))
          b (when tokens (more/backgrounds data tokens))]
    (if (seq b) [(ch/process-changes data b false) (into redo b)] [data redo])))
