;; A library and the files that use it are one thing: a change in it reaches all of them in the same write, or nothing is written.
(ns penpot-cli.libraries
  (:require
   [app.common.files.changes :as ch]
   [app.common.files.changes-builder :as pcb]
   [app.common.files.tokens :as cfo]
   [app.common.logic.libraries :as cll]
   [app.common.uuid :as uuid]
   [penpot-cli.edit :as edit]
   [penpot-cli.files :as files]
   [penpot-cli.history :as history]
   [penpot-cli.log :as log]
   [penpot-cli.more :as more]
   [penpot-cli.pieces :as pieces]
   [penpot-cli.server :as server]
   [penpot-cli.work :as work]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

(defn- to-files
  "Takes what changed in the file `fid` to the files `cids`: `comps` components, `assets` #{[:colors id]}, and with `tokens?` the values of its tokens.
  [w [{:id :seconds :other-updates :pages}]]"
  [w fid comps cids & {:keys [assets tokens?]}]
  (p/loop [w w todo (seq cids) out []]
    (if-let [cid (first todo)]
      (p/let [a (log/now)
              f' (work/look w fid)
              c (work/look w cid)
              ls (server/rpc "get-file-libraries" {:file-id cid})
              row (or (first (filter #(= fid (:id %)) ls)) (write/nothing! "\"" (:name c) "\" does not use the library \"" (:name f') "\""))
              others (and (not (contains? (:fresh w) [cid fid])) (work/pending? c (or (get-in w [:first fid]) f') (:synced-at row)))
              known (work/libs-of c w) all (merge known (:now w) {cid c fid f'})
              sync (into [] (mapcat (fn [[kind id]] (:redo-changes (cll/generate-sync-file-changes (pcb/empty-changes nil) nil kind cid id fid all cid)))) (into (mapv #(vector :components %) comps) assets))
              [data redo pages] (if (empty? sync) [(:data c) [] []]
                                    (p/let [r (work/settle c (:data c) (ch/process-changes (:data c) sync false) sync)
                                            [d x _] (work/follow c (:data c) (:data r) (:redo r))]
                                      [d x (:pages r)]))
              [data redo] (if-not (and tokens? (= fid (cfo/get-effective-tokens-source (:data c)))) [data redo]
                              (work/with-values-of c w data redo))]
        (if others
          (p/let [[w' info] (pieces/work-accept w {:file (str cid) :library (str fid)})] (p/recur w' (next todo) (conj out {:id cid :file (:name c) :total (log/secs a) :pages (:pages info)})))
          (p/recur (-> (work/put-in w c data redo nil) (update :fresh (fnil conj #{}) [cid fid])
                       (update :after (fnil conj []) #(server/rpc "update-file-library-sync-status" {:file-id cid :library-id fid})))
                   (next todo) (conj out {:id cid :file (:name c) :total (log/secs a) :pages pages}))))
      [w out])))

(defn- users-of "The files that use a library, asked to the server." [{:keys [id team-id]}]
  (p/let [l (server/rpc "get-library-file-references" {:file-id id})]
    (if (empty? l) [] (p/let [there (files/team-files team-id)] (filterv (into #{} (map :id) l) (map :id there))))))

(defn- changed-assets "What a write changes in a library that its files may use." [before after]
  (let [other (fn [k] (into [] (comp (filter (fn [[id x]] (let [y (get-in before [k id])] (and y (not (:deleted x)) (not (identical? x y)) (not= x y))))) (map key)) (get after k)))]
    {:comps  (other :components) :assets (into #{} (mapcat (fn [k] (map #(vector k %) (other k)))) [:colors :typographies])
     :tokens? (some (fn [k] (let [a (get before k) b (get after k)] (not (or (identical? a b) (history/same? a b))))) [:tokens-lib :tokens-status])}))

(defn- reach
  "Takes what `w` changed after `w0` in each library to every file that uses it, and from there on if that one is a library too.
  [w [{:id :file :total :pages}]]"
  [w0 w]
  (p/loop [w w todo (vec (keys (:now w))) done {} out []]
    (if-let [fid (first todo)]
      (let [now (get-in w [:now fid]) was (or (get done fid) (get-in w0 [:now fid]) (get-in w [:first fid]))
            {:keys [comps assets tokens?]} (when-not (identical? (:data now) (:data was)) (changed-assets (:data was) (:data now)))]
        (if-not (or (seq comps) (seq assets) tokens?) (p/recur w (subvec todo 1) done out)
          (p/let [users (users-of now)
                  [w rows] (to-files w fid comps users :assets assets :tokens? tokens?)]
            (p/recur w (into (subvec todo 1) users) (assoc done fid now) (into out rows)))))
      [w out])))

(defn- new-in? "Only what would really change the file: after an undo Penpot also offers updates that, once laid out, change nothing." [file libs library w]
  (when (seq (work/sync-changes file libs library nil :first))
    (p/let [[w' _] (pieces/work-accept w {:file (str (:id file)) :library (str (:id library))})
            data (:data (work/look w' (:id file)))
            back (history/still (:data file) data) data (if (seq back) (ch/process-changes data back false) data)]
      (not (history/nothing? (history/delta (:data file) data))))))

(defn- behind
  "The libraries with changes that `file` has not taken yet: [{:id :name}]."
  [file w]
  (p/let [links (server/rpc "get-file-libraries" {:file-id (:id file)})
          rows  (p/all (mapv (fn [l] (when-not (or (:is-indirect l) (contains? (:fresh w) [(:id file) (:id l)]))
                                       (p/let [lib (work/look w (:id l)) old? (work/pending? file lib (:synced-at l)) libs (when old? (work/libs-of file w)) new? (when old? (new-in? file (assoc libs (:id l) lib) lib w))]
                                         (when new? {:id (:id l) :name (:name l)})))) links))]
    (filterv some? rows)))

(defn- up-to-date! [file w]
  (p/let [l (behind file w)]
    (when (seq l) (write/nothing! "\"" (:name file) "\" is behind its library " (apply str (interpose ", " (map #(str "\"" (:name %) "\"") l))) ": `update` it first, then run this again"))))

(defn whole
  "A piece with what goes with it always: its file must be up to date, and what it changes in a library reaches every file that uses it."
  [work & {:keys [behind?]}]
  (fn [w piece]
    (p/let [_ (when-not behind? (p/let [f (work/look w (uuid/uuid (:file piece)))] (up-to-date! f w)))
            [w' info] (work w piece)
            [w' rows] (reach w w')]
      [w' (assoc info :files rows)])))

(defn work-update
  "Takes everything that the libraries of a file have new, and the values of their tokens, as the page does when it opens it and \"Update\" is pressed."
  [w {:keys [file]}]
  (p/let [t0 (log/now) f (work/look w (uuid/uuid file)) libs (behind f w)
          w' (p/loop [w w l libs] (if-let [x (first l)] (p/let [[w _] (pieces/work-accept w {:file file :library (str (:id x))})] (p/recur w (next l))) w))
          f' (work/look w' (:id f))
          [data redo] (work/with-values-of f' w' (:data f') [])]
    [(cond-> w' (seq redo) (work/put-in f' data redo nil)) {:libraries (mapv :name libs) :tokens (count redo) :update (log/secs t0)}]))

(defn- in-order "Libraries before the files that use them." [ids links]
  (loop [todo ids out []] (if (empty? todo) out (let [ready (or (seq (remove (fn [id] (some (set todo) (get links id))) todo)) todo)] (recur (remove (set ready) todo) (into out ready))))))

(defn all-linked "Every file that uses a library, in all the teams or one of them, libraries first." [{:keys [team project]}]
  (p/let [l     (if team (files/team-files (uuid/uuid team)) (files/all-files)) l (cond->> l project (filter #(= project (:project %))))
          _     (when (and project (empty? l)) (throw (ex-info (str "refused: there is no project \"" project "\" with files in it") {})))
          links (p/all (mapv (fn [f] (p/fmap (fn [r] [(:id f) (mapv :id (remove :is-indirect r))]) (server/rpc "get-file-libraries" {:file-id (:id f)}))) l))
          links (into {} links)]
    (mapv (into {} (map (juxt :id identity)) l) (in-order (filterv #(seq (get links %)) (map :id l)) links))))

(defn status
  "Which files are behind a library: {:files [{:id :name :project :behind [names] :tokens n}]}. `file`, or every file of a team."
  [{:keys [file] :as e}]
  (p/let [l (if file (p/fmap vector (files/read-file (uuid/uuid file))) (all-linked e))
          rows (p/loop [todo l out []]
                 (if-let [x (first todo)]
                   (p/let [f (files/read-file (:id x)) libs (behind f {}) {:keys [tokens fonts]} (work/values-or-none f)
                           old (if tokens (more/stale (:data f) tokens fonts) {}) pages (if tokens (more/backgrounds (:data f) tokens) [])]
                     (p/recur (next todo) (conj out {:id (str (:id f)) :name (:name f) :project (:project x) :behind (mapv :name libs) :tokens (+ (count pages) (reduce + (map count (vals old)))) :layers (vec (take 40 (for [[p ids] old id ids :let [s (get-in f [:data :pages-index p :objects id])]] (str (:name s) " " (apply str (interpose " " (map name (edit/stale s tokens fonts)))) " " id))))})))
                   out))]
    {:files rows :state (if (some #(or (seq (:behind %)) (pos? (:tokens %))) rows) "BEHIND" "UP TO DATE")}))
