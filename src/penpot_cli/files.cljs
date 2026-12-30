;; The files in memory, and who else has them open.
(ns penpot-cli.files
  (:require
   [app.common.transit :as t]
   [app.common.uuid :as uuid]
   [penpot-cli.cache :as cache]
   [penpot-cli.design :as design]
   [penpot-cli.disk :as disk]
   [penpot-cli.log :as log]
   [penpot-cli.server :as server]
   [penpot-cli.turn :as turn]
   [promesa.core :as p]))

(defn plain [file]
  (let [objs (fn [c] (cond-> c (:objects c) (update :objects #(into {} %))))]
    (update file :data (fn [d] (-> d (update :pages-index update-vals objs)
                                   (cond-> (:components d) (update :components update-vals objs)))))))

;; Who has each file open: the notifications of Penpot, as its pages use them. One quiet connection for each file in memory.
(defonce watchers (atom {}))

(def my-session (uuid/next))
(defonce ^:private asking (atom #{})) ; the connections that this program opens only to ask who is there: they are nobody

(defn- connect! "A connection that has the file open, as a page has it. `hear` takes who comes and who goes; `gone`, that it ended." [id session hear gone]
  (let [ws    (server/notifications session)
        send  (fn [m] (when (= 1 (.-readyState ws)) (.send ws (t/encode-str m))))
        timer (js/setInterval #(send {:type :keepalive}) 30000)
        end   (fn [_] (js/clearInterval timer) (gone))]
    (set! (.-onopen ws) (fn [_] (send {:type :subscribe-file :file-id id})))
    (set! (.-onmessage ws) (fn [^js e] (let [m (try (t/decode-str (.-data e)) (catch :default _ (.close ws) nil)) sid (:session-id m)]
                                         (when (and sid (not= sid session) (not (contains? @asking sid)) (= id (:file-id m id))) (hear (:type m) sid)))))
    (set! (.-onerror ws) end)
    (set! (.-onclose ws) end)
    ws))

(defn watch-file! "With an access token alone nobody can be seen: Penpot only says it to the session of a person. An analysis is a process of this program that only
  reads: it does not say that it is there, as the program would take it for somebody else." [id]
  (or (get @watchers id)
      (when (and (server/session?) (nil? (.-send js/process)))
        (let [others (atom #{}) session (uuid/next) me (atom nil)
              ws (connect! id session
                           (fn [type sid] (case type (:join-file :presence) (swap! others conj sid) (:leave-file :disconnect) (swap! others disj sid) nil))
                           #(swap! watchers (fn [m] (if (identical? @me (get m id)) (dissoc m id) m))))]
          (reset! me {:others others :session session :ws ws})
          (swap! watchers assoc id @me)
          @me))))

(defn- answers "One more connection opens the file, and everyone who has it open answers: the set of who they are, or nil if our own watcher is not one of them." [id mine]
  (let [seen (atom #{}) ours (p/deferred) session (uuid/next) _ (swap! asking conj session)
        ws   (connect! id session
                       (fn [type sid] (when (#{:join-file :presence} type) (swap! seen conj sid) (when (= sid mine) (p/resolve ours true))))
                       #(p/resolve ours false))]
    (p/let [ok (p/race [ours (p/delay 1500 false)]) _ (when ok (p/delay 120))]
      (.close ws)
      (when ok (disj @seen mine)))))

(defn present
  "Asks again who is there. If our own watcher does not answer, the notifications are not working (they are lost when a connection ends just as another
  starts, and after a very big save) and nobody can be ruled out: it waits a little and at last says no. The watcher is changed only once: each new one is
  more work for a server that is already slow."
  [id tries]
  (p/let [{:keys [session ws]} (watch-file! id)
          _    (p/loop [n 0] (when (and (zero? (.-readyState ws)) (< n 100)) (p/do (p/delay 20) (p/recur (inc n)))))
          who  (answers id session)]
    (cond who who
          (zero? tries) (throw (ex-info "refused: the server does not say who has the file open; nothing written. If the session has ended, `penpot-cli login` again" {}))
          :else (p/do (when (= tries 8) (.close ws) (swap! watchers dissoc id)) (p/delay 1000) (present id (dec tries))))))

(defn- say-open! [name] (throw (ex-info (str "refused: \"" name "\" is open in a page; nothing written") {})))

(defn check-free! "The last look before writing." [{:keys [id name]}]
  (when (server/session?)
    ;; One who takes long to answer is still there if we saw them come: only who says that they leave is gone.
    (p/let [now (present id 10) others (:others (get @watchers id)) all (if others (swap! others into now) now)]
      (when (seq all) (say-open! name)))))

(defn seems-free! "What is known without asking again: it says no before doing work that could not be saved." [{:keys [id name]}]
  (when (some-> (watch-file! id) :others deref seq) (check-free! {:id id :name name})))

;; Files stay in memory, and on disk for the page processes. Before using one, its number of changes on the server is asked (some ms);
;; it is read again only when somebody else saved it. The ones of a folder are read again when they are written again.
(defonce in-memory (atom {}))

(defonce font-variants (atom {}))

(def most-files (if design/folder design/most-known 6))

(defonce recent (atom []))

(defn- forget-old!
  "Only the last files stay in memory; the others are let go, with their connection."
  [id]
  (let [l (conj (into [] (remove #{id}) @recent) id) old (drop-last most-files l)]
    (reset! recent (vec (take-last most-files l)))
    (doseq [o old] (swap! in-memory dissoc o) (disk/forget! o) (some-> (get @watchers o) :ws (.close)))))

(defn let-go! "Nothing stays in memory: what is asked for later is read again." []
  (doseq [id (keys @in-memory)] (disk/forget! id))
  (reset! in-memory {})
  (design/forget!))

(defn- about "What changes when a file does, as its answer and the list of its project say it." [build {:keys [id project-id revn vern name is-shared modified-at]}]
  {:build build :id id :project-id project-id :revn revn :vern vern :name name :is-shared (boolean is-shared) :modified-at (some-> modified-at inst-ms)})
(defn- there-now "What the server says now of a file whose project is known; a list of some KB instead of the whole file." [{:keys [id project-id]}]
  (p/let [[build rows] (p/all [(server/build) (server/rpc "get-project-files" {:project-id project-id})]) row (first (filter #(= id (:id %)) rows))]
    (when (and build row) (about build (assoc row :project-id project-id)))))
(defn download
  "A file as the server has it now: {:text :file}. If the one that was downloaded before is still that one it is taken from the disk; whatever is not sure is downloaded."
  [id]
  (if-not (and (cache/on?) (not design/folder)) (server/file-text id)
    (p/let [old  (cache/look id)
            now  (when old (p/catch (p/do (there-now (:about old))) (fn [_] nil)))
            text (when (and now (= now (:about old))) ((:text old)))
            file (when text (try (t/decode-str text) (catch :default _ (cache/drop! id) nil)))]
      (if file (do (log/log! "from the disk" (str id) (.toFixed (/ (count text) 1e6) 3) "MB") {:text text :file file})
          ;; the Penpot of before the answer: if it is changed meanwhile, what is kept is of nobody and is not used
          (p/let [build (p/catch (server/build) (fn [_] nil)) {:keys [text file] :as answer} (server/file-text id)]
            (when build (cache/keep! id (about build file) text))
            answer)))))

(defonce ^:private stamps (atom {}))
(defn- same? "Whether what is in memory is what there is now." [{:keys [id project-id revn vern]}]
  (if design/folder
    (= (get @stamps id) (design/stamp design/folder))
    (p/let [rows (server/rpc "get-project-files" {:project-id project-id}) row (first (filter #(= id (:id %)) rows))] (= [revn vern] [(:revn row) (:vern row)]))))

(defn read-file [id]
  (forget-old! id)
  (watch-file! id)
  (p/let [old (get @in-memory id) same (when old (same? old))]
    (if same old
      (p/let [{:keys [text file]} (download id) vs (server/rpc "get-font-variants" {:file-id id})]
        (swap! font-variants assoc id (vec vs))
        (let [now (plain file)] (turn/step! (str "reading the files, \"" (:name now) "\" is read")) (when design/folder (swap! stamps assoc id (design/stamp design/folder))) (disk/put! id (:data now) text) (swap! in-memory assoc id now) now)))))

(defn weigh "How big a file and its libraries are, in bytes, or nil if it is not known before reading them." [id]
  (when design/folder (design/weigh design/folder id)))

(defn row-of [{:keys [id project-id]}] (p/fmap (fn [l] (first (filter #(= id (:id %)) l))) (server/rpc "get-project-files" {:project-id project-id})))

(defn as-read? [file row] (and (= (:revn row) (:revn file)) (= (:vern row) (:vern file))))

(defn team-files "The files of a team that are there (not the ones in the bin), with their project." [team-id]
  (p/let [projects (server/rpc "get-projects" {:team-id team-id})
          rows     (p/all (mapv (fn [p] (p/fmap (fn [l] (mapv #(assoc % :project (:name p)) l)) (server/rpc "get-project-files" {:project-id (:id p)}))) (remove :deleted-at projects)))]
    (into [] cat rows)))

(defn all-files "The files of every team of the user." []
  (p/let [teams (server/rpc "get-teams" {}) rows (p/all (mapv (fn [t] (p/fmap (fn [l] (mapv #(assoc % :team (:name t)) l)) (team-files (:id t)))) teams))]
    (into [] cat rows)))
