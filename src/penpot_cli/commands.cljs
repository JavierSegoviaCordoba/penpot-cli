;; The commands, by name.
(ns penpot-cli.commands
  (:require
   [app.common.files.changes :as ch]
   [app.common.uuid :as uuid]
   [penpot-cli.engine :as engine]
   [penpot-cli.files :as files]
   [penpot-cli.guard :as guard]
   [penpot-cli.history :as history]
   [penpot-cli.jobs :as jobs]
   [penpot-cli.libraries :as libraries]
   [penpot-cli.log :as log]
   [penpot-cli.looking :as looking]
   [penpot-cli.manage :as manage]
   [penpot-cli.pieces :as pieces]
   [penpot-cli.work :as work]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

(defn- end-of
  "Writes what a job in memory has, all its files as one thing."
  [w what {:keys [kinds-of-pieces] :as opts}]
  (write/finish (mapv (fn [[id f]] {:file f :data (get-in w [:now id :data]) :redo (get-in w [:redo id]) :asked (get-in w [:asked id]) :what what}) (:first w))
          (assoc opts :allow (into (vec (:allow opts)) kinds-of-pieces) :after (fn [] (p/all (mapv #(%) (:after w)))))))

(defn- alone
  "A command that is a job of one piece."
  [work what {:keys [file dry] :as opts}]
  (p/let [t0 (log/now)
          _ (when-not dry (p/all (mapv #(p/let [f (files/read-file (uuid/uuid %))] (files/seems-free! f)) [file])))
          [w info] (work {} opts)
          t1 (log/now)
          end (end-of w what (-> opts (update :allow #(remove #{"content"} %)) (assoc :record {:name (or what "edit") :ask (:ask opts)})))
          id (uuid/uuid file) of (fn [id edits] (work/report (get-in w [:first id]) (get-in w [:first id :data]) (get-in w [:now id :data]) (get-in w [:redo id]) edits))]
    (-> (merge info end {:dry (boolean dry) :save (log/secs t1) :seconds (log/secs t0) :total (log/secs t0) :report (of id (:edits info))
                         :files (mapv (fn [{:keys [id] :as r}] (-> r (dissoc :id) (assoc :report (when (seq (get-in w [:redo id])) (of id []))))) (:files info))})
        (dissoc :edits)
        (cond-> (seq (:problems w)) (update :problems #(into (:problems w) %))))))

(defn undo
  "Puts back what a job or a command wrote, in all its files. What somebody changed after in the same place stops it, and it says where."
  [{:keys [job dry ask]}]
  (p/let [r (or (history/record job) (write/nothing! "no job " job))
          _ (when-not (contains? #{"SAVED" "ROLLBACK FAILED"} (:state r)) (write/nothing! "\"" job "\" ended in " (:state r) ": there is nothing to undo"))
          _ (when (:undone r) (write/nothing! "\"" job "\" is undone already by " (:undone r)))
          rows (p/all (mapv (fn [{:keys [id n name]}]
                              (p/let [f (files/read-file (uuid/uuid id)) {:keys [changes conflicts]} (history/back (:data f) (history/read-delta job n))]
                                {:file f :redo (vec (write/open-changes (:data f) changes)) :bad (map #(assoc % :file name) conflicts)}))
                            (reverse (filter #(contains? #{"saved" "not back"} (:state %)) (:files r)))))
          bad (into [] (mapcat :bad) rows)
          _ (when (seq bad) (write/stop! "NOTHING WRITTEN" (str (count bad) " things were changed by somebody after it") {:problems bad}))
          end (write/finish (mapv (fn [{:keys [file redo]}] {:file file :redo redo :data (ch/process-changes (:data file) redo false) :what "undo"}) rows)
                      {:dry dry :allow guard/kinds :record {:name (str "undo " (:name r)) :undoes job :ask ask}})]
    (when (= "SAVED" (:state end)) (history/put-record! (assoc (history/record job) :undone (:job end))))
    (assoc end :undoes job)))

(def ^:private kinds-of-piece
  {"update" (libraries/whole libraries/work-update :behind? true) "accept" (libraries/whole pieces/work-accept :behind? true) "reset" (libraries/whole pieces/work-copies) "switch" (libraries/whole (fn [w {:keys [id values] :as p}] (pieces/work-copies w (assoc p :one {:id id :values values}))))
   "swap" (libraries/whole (fn [w {:keys [id component values] :as p}] (pieces/work-copies w (assoc p :one {:id id :component component :values values}))))
   "ops" (libraries/whole pieces/work-ops) "edit" (libraries/whole pieces/work-edit) "themes" (libraries/whole pieces/work-themes) "mend" (libraries/whole pieces/work-mend)})

(def ^:private doors
  "What jobs.cljs needs of this file."
  {:kinds kinds-of-piece :stop! write/stop! :secs log/secs :now log/now :end end-of
   :open (fn [ids dry] (p/all (mapv (fn [id] (p/let [f (files/read-file (uuid/uuid id)) _ (when-not dry (files/seems-free! f))] [(str (:id f)) [(:revn f) (:vern f)]])) ids)))
   ;; what this piece alone does: from the file as the piece before left it
   :guard (fn [w0 w allow]
            (write/guarded (into [] (keep (fn [[id f]] (let [was (or (get-in w0 [:now id]) (get-in w [:first id]))]
                                                   (when-not (identical? (:data was) (:data f)) {:file was :data (:data f) :asked (get-in w [:asked id])})))) (:now w))
                     (into #{} (map keyword) allow) w))
   :verify (fn [w id] (looking/verify-in-job w (uuid/uuid id)))
   :report (fn [w] (mapv (fn [[id f]] (work/report f (:data f) (get-in w [:now id :data]) (get-in w [:redo id]) [])) (:first w)))})

(defn warm
  "Everything ready for the first change: files, values of the tokens, fonts, renderer."
  [{:keys [files]}]
  (p/let [t0 (log/now)
          l (p/loop [todo files out []]
              (if-let [id (first todo)]
                (p/let [a (log/now) f (files/read-file (uuid/uuid id))
                        _ (p/catch (work/tokens-of f) (fn [_] nil))
                        _ (engine/load-fonts! (get @files/font-variants (:id f)) (mapcat #(vals (:objects %)) (vals (get-in f [:data :pages-index]))))]
                  (p/recur (rest todo) (conj out {:name (:name f) :seconds (log/secs a)})))
                out))]
    {:warm l :memory (js/Math.round (/ (.-rss (js/process.memoryUsage)) 1048576)) :seconds (log/secs t0)}))

(defn handle [{:keys [cmd] :as json}]
  (case cmd
    "edit" (alone (libraries/whole pieces/work-edit) nil json)
    "do" (alone (libraries/whole pieces/work-ops) "do" json)
    "themes" (alone (libraries/whole pieces/work-themes) "themes" json)
    "mend" (alone (libraries/whole pieces/work-mend) "mend" json)
    "status" (libraries/status json)
    "update" (if (:file json) (alone (libraries/whole libraries/work-update :behind? true) "update" json)
                 (p/let [l (libraries/all-linked json)] (jobs/run doors {:dry (:dry json) :ask (:ask json) :request {:name "update all" :verify false :pieces (mapv (fn [f] {:piece (str (:project f) "/" (:name f) " " (subs (str (:id f)) 32)) :do "update" :file (str (:id f))}) l)}})))
    "run" (jobs/run doors json)
    "resume" (jobs/again doors json)
    "undo" (undo json)
    "jobs" (jobs/listing json)
    "job" (jobs/one json)
    "after-crash" (jobs/after-crash json)
    "picture" (looking/picture json)
    "find" (looking/find-layers json)
    "verify" (looking/verify json)
    "check" (looking/check (uuid/uuid (:file json)))
    "accept" (alone (libraries/whole pieces/work-accept :behind? true) "library" json)
    "copies" (alone (libraries/whole pieces/work-copies) (if (:one json) "swap" "reset") json)
    "warm" (warm json)
    "read" (looking/reading json)
    "server" (manage/on-server json)
    "files" (manage/listing json)
    "layers" (looking/layers-named json)
    "versions" (write/versions json)
    "restore" (write/restore json)
    (p/resolved {:error (str "unknown: " cmd)})))
