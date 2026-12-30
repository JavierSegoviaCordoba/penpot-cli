;; A Penpot in memory with one file, for the tests of a write. It takes changes, keeps versions and gives what it has, through the same door as the real one,
;; and it can say no, lose an answer or be saved by somebody else just then.
(ns penpot-cli.fake-server
  (:require
   [app.common.files.changes :as ch]
   [app.common.transit :as t]
   [app.common.uuid :as uuid]
   [penpot-cli.files :as files]
   [penpot-cli.server :as server]
   [promesa.core :as p]))

(defn start "`file`, with `versions` as {id data}." [file] (atom {:file (assoc file :revn 1 :vern 0 :project-id (uuid/next)) :versions {} :asked []}))

(defn data-of [there] (get-in @there [:file :data]))
(defn save! "A save, of ours or of somebody else." [there changes]
  (swap! there update :file (fn [f] (-> f (update :revn inc) (update :data ch/process-changes (vec changes) false)))))
(defn version! "How the file is now, kept with an id." [there] (let [id (uuid/next)] (swap! there assoc-in [:versions id] (data-of there)) id))

(defn- does [there cmd {:keys [id changes]}]
  (let [{:keys [file versions]} @there]
    (case cmd
      "get-file" file
      "get-page" {:objects (:objects (get-in file [:data :pages-index (first (:pages (:data file)))]))}
      "get-project-files" [(select-keys file [:id :revn :vern :name])]
      "get-file-snapshots" (mapv (fn [[id _]] {:id id :label (str "version " id)}) versions)
      "get-file-snapshot" (assoc file :data (get versions id))
      "get-font-variants" []
      "update-file" (do (save! there changes) {:lagged []})
      "create-file-snapshot" {:id (version! there)}
      "restore-file-snapshot" (do (swap! there update :file (fn [f] (-> f (update :revn inc) (assoc :data (get versions id))))) nil)
      nil)))

(defn- answer [status x] (js/Response. (when (some? x) (t/encode-str x)) #js {:status status}))

(defn with
  "Runs `work`, that gives a promise, with this server. `plan` says what is different of a command, by its name and which time it is asked: :refuse, :break, :lose (it is
  done and nobody hears it), :lose-later (the same, done some time after) or a function, that runs just before."
  [there plan work]
  (let [ask server/ask]
    (set! server/ask
          (fn [path & [{:keys [body]}]]
            (let [cmd (last (.split path "/")) odd (get plan [cmd (inc (count (filter #{cmd} (:asked @there))))])]
              (swap! there update :asked conj cmd)
              (when (fn? odd) (odd))
              (case odd
                  :refuse (p/resolved (answer 400 "no"))
                  :break (p/resolved (answer 500 "broken"))
                  :lose-later (do (js/setTimeout #(does there cmd (t/decode-str body)) 300) (p/rejected (ex-info "the answer was lost" {})))
                  (let [r (does there cmd (t/decode-str body))] (if (= :lose odd) (p/rejected (ex-info "the answer was lost" {})) (p/resolved (answer 200 r))))))))
    (p/fnly (fn [_ _] (set! server/ask ask) (reset! files/in-memory {})) (p/do (work)))))
