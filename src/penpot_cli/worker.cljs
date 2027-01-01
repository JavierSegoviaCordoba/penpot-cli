;; One file in one process: opens it as the page of Penpot does, does what is asked with the page's own calls, and leaves on disk the changes that the page
;; would have sent. It never writes to the server. The program (tree.cljs) starts one for each file and reads its answer.
;;   {"file": id, "given": {id: "file.transit"}, "names": {"$x": id}, "steps": [{"do": "update", "libraries": [ids]}, {"do": "ops", "ops": [...]},
;;    {"do": "script", "code": "..."}, {"do": "themes", "themes": [...], "sets": [...]}, {"do": "pages"}, {"do": "changes", "changes": "x.transit"}], "answer": "answer.transit"}
(ns penpot-cli.worker
  (:require
   ["node:fs" :as fs]
   [app.common.files.changes :as ch]
   [app.common.geom.rect]
   [app.common.transit :as t]
   [app.common.types.fills.impl]
   [app.common.types.objects-map]
   [app.common.types.path.impl]
   [app.common.types.shape]
   [app.common.types.tokens-lib :as ctob]
   [app.common.uuid :as uuid]
   [app.main.data.changes :as dch]
   [app.main.data.helpers :as dsh]
   [app.main.data.workspace.tokens.propagation :as dwtp]
   [app.main.store :as st]
   [app.plugins]
   [cuerdas.core :as str]
   [potok.v2.core :as ptk]
   [promesa.core :as p]
   [penpot-cli.design :as design]
   [penpot-cli.files :as files]
   [penpot-cli.following :refer [faults]]
   [penpot-cli.guard :as guard]
   [penpot-cli.opened :refer [secs say mem no beat! done back-to! names take! data-now goto! opened-right? file-id set-flags! whole-key all-files the-task]]
   [penpot-cli.operations :refer [run-ops! run-script!]]
   [penpot-cli.renderer :as renderer]
   [penpot-cli.page :as page]
   [penpot-cli.server :as server]
   [penpot-cli.updating :refer [run-update!]]))

(defn- upload "A picture that a script brings, as the page sends it." [params]
  (let [form (js/FormData.)]
    (doseq [[k v] params] (.append form (name k) (if (or (string? v) (instance? js/Blob v)) v (str v))))
    (server/upload "upload-file-media-object" form "the picture")))

(defonce ^:private unread (atom #{}))
(defn- bytes-of
  "A font. One that Penpot does not have (404), or that is not in the folder of a design, is written with another one also in its page. One that could not be brought
  is another thing: the texts would be measured with the wrong letters, and that would be saved."
  [url]
  (let [u (js/URL. url "http://page")] (p/catch (server/asset (str (.-pathname u) (.-search u)) (str "font " url)) (fn [e] (say (ex-message e)) (when-not (or design/folder (= 404 (:status (ex-data e)))) (swap! unread conj (ex-message e))) nil))))
(defn- with-fonts! [] (when (seq @unread) (no "a font could not be brought, and the texts would be measured with another one: " (str/join "; " @unread))))

(defn- run-themes! "Penpot's import loses which themes and sets are on." [{:keys [themes sets]}]
  (p/let [lib (or (dsh/lookup-tokens-lib @st/state) (no "the file has no tokens")) by-name (into {} (map (juxt ctob/get-name ctob/get-id)) (ctob/get-sets lib))
          sets (or sets (into [] (comp (mapcat #(:sets (or (ctob/get-theme-by-path lib %) (no "no theme " %)))) (distinct)) themes))
          change {:type :set-tokens-status :theme-ids (into #{} (map #(or (some-> (ctob/get-theme-by-path lib %) ctob/get-id) (no "no theme " %))) themes) :set-ids (into #{} (map #(or (by-name %) (no "no set " %))) sets)}
          _ (st/emit! (dch/commit-changes {:redo-changes [change] :undo-changes [] :origin (ptk/data-event ::asked) :file-id (file-id)}))
          _ (st/emit! (dwtp/propagate-workspace-tokens)) _ (page/settle!)] {}))

(defn- visit!
  "Goes to pages as a person does, so that the page mends there what it mends when it is opened. Not one that was opened already as it is now."
  [ids] (p/loop [l (remove opened-right? ids)] (when-let [p (first l)] (say "page" p) (p/do (if (= p (:page-id (page/state))) (->> (page/end!) (p/fmap take!)) (goto! p)) (p/recur (next l))))))

(defn- run-step! [{:keys [do] :as step}]
  (beat! (str do))
  (case do
    "ops" (run-ops! (:ops step))
    "script" (run-script! step)
    "themes" (run-themes! step)
    "update" (run-update! step)
    ;; what "update main" changed here from a copy in another file
    "changes" (p/let [redo (t/decode-str (fs/readFileSync (:changes step) "utf8")) _ (st/emit! (dch/commit-changes {:redo-changes redo :undo-changes [] :origin (ptk/data-event ::asked) :file-id (file-id)})) _ (page/settle!)]
                {:asked (into {} (keep (fn [c] (when-let [id (or (:id c) (:parent-id c))] [id (disj guard/kinds :outside :sizes)]))) redo)})
    "pages" (p/let [data (data-now) l (into [] (filter #(or (empty? (:pages step)) (contains? (set (:pages step)) (get-in data [:pages-index % :name])))) (:pages data))] (when (empty? l) (no "no page with that name")) (visit! l) {})
    (no "a page does not do " (pr-str do))))

(defn- looked-at
  "What a step did that nobody asked for. `allow`: the kinds that the piece says by name."
  [f before after asked was allow]
  (let [libs (all-files) allow (into #{} (map keyword) allow) id (:id f)]
    (into [] (comp (remove #(guard/allowed? allow %)) (map #(-> % (dissoc :in) (assoc :file (:name f)))) (take 400))
          (guard/problems (assoc f :data before) (assoc f :data after) (assoc libs id (assoc f :data after)) asked (assoc was id before)))))

(defn- changes-since [n id] (into [] (comp (filter #(= id (:file-id %))) (mapcat :redo)) (subvec (:commits @done) n)))
(def ^:private broken (atom false))

(defn run
  "`given`: files on disk as the job has them; `was`: the libraries as they were before it. A step has its own `allow`, and `after`: the numbers of the steps that it needs. `verify`: {:declared :rules}."
  [{:keys [file given was steps answer dry verify] :as task}]
  (p/let [_     (page/start!)
          _     (reset! names (into {} (map (fn [[k v]] [(whole-key k) v])) (:names task)))
          _     (reset! the-task {:rules (:rules task)})
          a     (js/performance.now)
          id    (uuid/uuid file)
          get'  (fn [id] (if-let [f (get given (keyword (str id)))] (files/plain (t/decode-str (fs/readFileSync f "utf8"))) (p/fmap (comp files/plain :file) (files/download id))))
          [f rows vars] (p/all [(get' id) (server/rpc "get-file-libraries" {:file-id id}) (server/rpc "get-font-variants" {:file-id id})])
          libs  (p/all (mapv (fn [{:keys [id] :as row}] (p/fmap (fn [l] [id (merge row (dissoc l :synced-at))]) (get' id))) rows))
          libs  (into {} libs)
          _     (swap! the-task assoc :file f)
          was   (into {} (map (fn [[k path]] [(uuid/uuid (whole-key k)) (:data (files/plain (t/decode-str (fs/readFileSync path "utf8"))))])) was)
          open! (fn [data] (p/let [r (page/open! {:file (assoc f :data data) :libs libs :page-id (first (:pages data)) :team-id (:team-id f) :profile {:id (uuid/next)} :team-features (:features f)
                                                 :font-variants vars :bytes bytes-of :upload (when-not dry upload)})] (set-flags!) (take! r)))
          t-read (secs a)
          _     (open! (:data f))
          t-open (- (secs a) t-read)
          _     (say (:name f) "open" (count libs) "libraries" (mem) "MB")
          rows  (p/loop [todo (map-indexed vector steps) rows [] n 0 before (:data f)]
                  (if-let [[i step] (first todo)]
                    (let [t1 (js/performance.now) named @names last? (nil? (next todo))]
                      (if-let [bad (some (fn [i] (when (some (rows i) [:failed :skipped]) i)) (:after step))]
                        (p/recur (next todo) (conj rows {:step i :skipped bad}) n before)
                        (p/let [r (->> (p/do (p/let [r (run-step! step) _ (say "done" (:do step)) _ (->> (page/end!) (p/fmap take!)) _ (say "ended")
                                                     ;; the last one also opens each page that changed
                                                     _ (when (and last? (not= "pages" (:do step))) (visit! (into [] (distinct) (filter (set (:pages (data-now))) (mapcat (fn [c] (when (= id (:file-id c)) (:pages c))) (:commits @done))))))
                                                     _ (with-fonts!) _ (say "looking")
                                                     found (looked-at f before (data-now) (:asked r) was (:allow step))]
                                               (if (seq found) {:failed (str "it would do " (count found) " things that nobody asked for") :problems (vec (take 200 found))} r)))
                                       (p/merr (fn [e] (say "failed" (or (.-stack e) e)) (p/resolved {:failed (or (ex-message e) (str e)) :broken (renderer/broken? e) :stack (when-not (ex-data e) (.-stack e))}))))]
                          (cond
                            ;; the renderer does not work any more after one of its own errors: the steps left need another process
                            (:broken r)
                            (do (reset! broken true) (back-to! n) (reset! names named)
                                (conj rows {:step i :failed (:failed r) :stack (:stack r) :seconds (secs t1)}))
                            (:failed r)
                            ;; the page may be half way: it is opened again as it was before this step, so that the next ones are tried too
                            (p/do (page/close!) (back-to! n) (reset! names named) (open! before)
                                  (p/recur (next todo) (conj rows {:step i :failed (:failed r) :problems (:problems r) :stack (:stack r) :seconds (secs t1)}) n before))
                            :else
                            (let [others (into {} (comp (map :file-id) (remove #{id}) (distinct) (map (fn [o] [o (changes-since n o)]))) (subvec (:commits @done) n))]
                              ;; PENPOT_CLI_SHOW=id,id: every change of those layers, one by one
                              (when-let [ids (some-> (.. js/process -env -PENPOT_CLI_SHOW) (str/split #",") set)]
                                (doseq [c (subvec (:commits @done) n) x (:redo c) :when (ids (str (:id x)))]
                                  (say (str (some-> (:origin c) str)) (pr-str (update x :operations (fn [l] (mapv (juxt :attr :val :ignore-touched) l)))))))
                              (say "step" i (:do step) (count (changes-since n id)) "changes" (secs t1) "s" (mem) "MB")
                              (p/recur (next todo) (conj rows (merge r {:step i :redo (changes-since n id) :foreign others :seconds (secs t1)})) (count (:commits @done)) (data-now)))))))
                    rows))
          end   (if @broken nil (data-now))
          here  (ch/process-changes (:data f) (into [] (mapcat :redo) rows) false)
          odd   (into [] (comp (mapcat (fn [[pid p]] (map (fn [s] [pid s]) (vals (:objects p))))) (keep (fn [[pid s]] (let [x (get-in here [:pages-index pid :objects (:id s)])] (when-not (identical? x s) (when-let [k (seq (remove #(or (= :position-data %) (= (get s %) (get x %))) (keys s)))] [(:name s) (vec k)]))))) (take 5)) (:pages-index end))]
    (say "compared")
    (when (seq odd) (no "the page has something that its changes do not give: " (pr-str odd)))
    (p/let [as-set (fn [m] (into {} (map (fn [[k v]] [(whole-key k) (into #{} (map keyword) v)])) m))
            given' (when verify (reduce (fn [m r] (merge-with into m (update-keys (:declared r) str))) (as-set (:declared verify)) rows))
            now    (when (and verify end) (faults f end given' (:rules verify)))
            had    (when (and verify end (:is-shared f)) (faults f (if (get was id) (get was id) (:data f)) {} (:rules verify)))]
    (fs/writeFileSync answer (t/encode-str {:faults now :had (when had (into #{} (map (juxt :id :kind :attr)) (:faults had))):id id :revn (:revn f) :vern (:vern f) :names @names :broken @broken :rows rows :read t-read :open t-open :seconds (secs a) :memory (mem)}))
    nil)))

(defn main []
  (let [end (fn [m] (if (.-send js/process) (.send js/process (clj->js m) (fn [] (.exit js/process 0))) (do (println (pr-str m)) (.exit js/process 0))))
        go  (fn [task] (-> (p/do (run (js->clj task :keywordize-keys true))) (p/then (fn [_] (end {:ok true}))) (p/catch (fn [e] (end {:failed (or (ex-message e) (str e)) :stack (.-stack e)})))))]
    (if (.-send js/process)
      (do (.on js/process "disconnect" (fn [] (.exit js/process 0))) (.once js/process "message" (fn [task] (js/setInterval #(beat! nil) 5000) (go task))) (page/start!))
      (go (js/JSON.parse (fs/readFileSync (aget (.-argv js/process) 2) "utf8"))))))
