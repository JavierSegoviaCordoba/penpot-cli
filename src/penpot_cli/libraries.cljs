;; A library and the files that use it are one thing: a change in it reaches all of them in the same write, or nothing is written.
(ns penpot-cli.libraries
  (:require
   [app.common.files.changes :as ch]
   [app.common.files.changes-builder :as pcb]
   [app.common.logic.libraries :as cll]
   [app.common.uuid :as uuid]
   [penpot-cli.disk :as disk]
   [penpot-cli.files :as files]
   [penpot-cli.gone-back :as gone-back]
   [penpot-cli.history :as history]
   [penpot-cli.native :as native]
   [penpot-cli.read :as read]
   [penpot-cli.server :as server]
   [penpot-cli.values :as values]
   [penpot-cli.work :as work]
   [promesa.core :as p]))

(defn users-of "The files that use a library, asked to the server." [{:keys [id team-id]}]
  (p/let [l (server/rpc "get-library-file-references" {:file-id id})]
    (if (empty? l) [] (p/let [there (files/team-files team-id)] (filterv (into #{} (map :id) l) (map :id there))))))

(defn changed-assets "What a write changes in a library that its files may use." [before after]
  (let [other (fn [k] (into [] (comp (filter (fn [[id x]] (let [y (get-in before [k id])] (and y (not (:deleted x)) (not (identical? x y)) (not= x y))))) (map key)) (get after k)))]
    {:comps  (other :components) :assets (into #{} (mapcat (fn [k] (map #(vector k %) (other k)))) [:colors :typographies])
     :tokens? (some (fn [k] (let [a (get before k) b (get after k)] (not (or (identical? a b) (history/same? a b))))) [:tokens-lib :tokens-status])}))

(defn- in-order "Libraries before the files that use them." [ids links]
  (loop [todo ids out []] (if (empty? todo) out (let [ready (or (seq (remove (fn [id] (some (set todo) (get links id))) todo)) todo)] (recur (remove (set ready) todo) (into out ready))))))

(defn all-linked "Every file that uses a library, in all the teams or one of them, libraries first." [{:keys [team project]}]
  (p/let [teams (if team [(uuid/uuid team)] (p/fmap #(mapv :id %) (server/rpc "get-teams" {})))
          l     (p/fmap #(into [] cat %) (p/all (mapv files/team-files teams))) l (cond->> l project (filter #(= project (:project %))))
          _     (when (and project (empty? l)) (throw (ex-info (str "there is no project \"" project "\" with files in it") {:type :refused})))
          links (p/all (mapv (fn [f] (p/fmap (fn [r] [(:id f) (mapv :id (remove :is-indirect r))]) (server/rpc "get-file-libraries" {:file-id (:id f)}))) l))
          links (into {} links)]
    (mapv (into {} (map (juxt :id identity)) l) (in-order (filterv #(seq (get links %)) (map :id l)) links))))

(declare behind)
(defn status
  "Which files are behind a library: {:files [{:id :name :project :behind [names] :tokens n}]}. `file`, or every file of a team."
  [{:keys [file] :as e}]
  (p/let [l (if file (p/fmap vector (files/read-file (uuid/uuid file))) (all-linked e))
          projects (if file (p/fmap #(into {} (map (juxt :id :project)) %) (files/all-files)) {})
          rows (p/loop [todo l out []]
                 (if-let [x (first todo)]
                   (p/let [f (files/read-file (:id x)) libs (behind f {}) {:keys [tokens fonts]} (work/values-or-none f)
                           old (if tokens (values/stale-layers (:data f) tokens fonts) {}) pages (if tokens (values/backgrounds (:data f) tokens) [])]
                     (p/recur (next todo) (conj out {:id (str (:id f)) :name (:name f) :project (or (:project x) (get projects (:id f))) :behind (mapv :name libs) :libraries (mapv (fn [l] {:id (str (:id l)) :name (:name l)}) libs) :no-theme (and (nil? tokens) (work/uses-tokens? f)) :tokens (+ (count pages) (reduce + (map count (vals old)))) :layers (into (mapv (fn [b] {:id (str (:id b)) :page (:name b) :path (:name b) :attributes ["background"]}) (map #(get-in f [:data :pages-index (:id %)]) pages))
                                                                 (for [[p ids] old id ids :let [{page :name :keys [objects]} (get-in f [:data :pages-index p]) s (get objects id)]] {:id (str id) :page page :path (read/way objects id) :attributes (mapv name (values/stale s tokens fonts))}))})))
                   out))]
    {:files rows :state (cond (some #(or (seq (:behind %)) (pos? (:tokens %))) rows) "BEHIND" (some :no-theme rows) "NOT ALL LOOKED AT" :else "UP TO DATE")}))

(defn links [id] (server/rpc "get-file-libraries" {:file-id id}))

(defn- first-change "The first change that the page would offer in \"Update\", or nothing." [file libs library]
  (:redo-changes (cll/generate-sync-file-changes (pcb/empty-changes nil) nil nil (:id file) nil (:id library) (assoc libs (:id file) file) (:id file) true)))

(defn- changes-anything?
  "Whether \"Update\" would change the file once the page has laid it out again: what Penpot offers is often something that the layout puts back (a button that
  hugs its text is offered the width of its component). It is tried in a page process of its own, as a dry run."
  [file libs library]
  (p/let [answer (native/run! {:file (str (:id file)) :given (into {} (map (fn [f] [(str (:id f)) (disk/path-of f)])) (cons file (vals libs))) :names {} :rules (work/rules) :dry true :was {}
                              :steps [{:do "update" :libraries [(str (:id library))]}] :verify nil}
                             {:file (str (:id file)) :updates? true :there #(get (assoc libs (:id file) file) (uuid/uuid %)) :size (reduce + (map disk/bytes-of (cons (:id file) (keys libs))))})
          {:keys [failed problems redo engine]} (first (:rows answer))]
    (when (and (empty? problems) (or failed (:failed answer))) (throw (ex-info (str "refused: it could not be tried whether \"" (:name file) "\" is behind \"" (:name library) "\": " (or failed (:failed answer))) (if-let [lacks (:lacks engine)] {:lacks lacks} {}))))
    ;; what the guard would refuse is a change: the update itself says it, with its reasons. What the layout puts back is not one
    (or (boolean (seq problems))
        (and (seq redo)
             (let [data (ch/process-changes (:data file) redo false) back (history/still (:data file) data) data (if (seq back) (ch/process-changes data back false) data)]
               (not (history/nothing? (history/delta (:data file) data))))))))

(defn behind
  "The libraries with changes that `file` has not taken yet, as the page knows it and once laid out: [{:id :name}]. Without `try?` the update is not tried: for
  who is going to run it anyway, and would do all its work twice. The ones of `but` are not looked at.
  The first change costs as much as the whole update for the program in Rust, so that one is not asked before."
  [file w & [{:keys [try? but] :or {try? true but #{}}}]]
  (p/let [l    (links (:id file))
          rows (p/all (mapv (fn [l] (when-not (or (:is-indirect l) (contains? but (:id l)) (contains? (:fresh w) [(:id file) (:id l)]))
                                      (p/let [lib (work/look w (:id l)) libs (when (work/pending? file lib (gone-back/taken-at (:id file) (:synced-at l))) (work/libs-of file w))
                                              libs (when libs (assoc libs (:id l) lib))
                                              new? (when (and libs (or (and (not try?) (native/asked?)) (seq (first-change file libs lib)))) (if try? (changes-anything? file libs lib) true))]
                                        (when new? {:id (:id l) :name (:name l)})))) l))]
    (filterv some? rows)))

(defn old-values? "Whether a layer or a page has a value that is not the one of its token any more." [f w]
  (p/let [{:keys [tokens fonts]} (work/values-or-none f w)]
    (boolean (and tokens (or (seq (values/backgrounds (:data f) tokens)) (seq (values/stale-layers (:data f) tokens fonts)))))))
