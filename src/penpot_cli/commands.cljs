;; The commands, by name.
(ns penpot-cli.commands
  (:require
   [app.common.files.changes :as ch]
   [app.common.uuid :as uuid]
   [cuerdas.core :as str]
   [penpot-cli.doors :as doors]
   [penpot-cli.engine :as engine]
   [penpot-cli.files :as files]
   [penpot-cli.folder :as folder]
   [penpot-cli.guard :as guard]
   [penpot-cli.history :as history]
   [penpot-cli.jobs :as jobs]
   [penpot-cli.libraries :as libraries]
   [penpot-cli.log :as log]
   [penpot-cli.looking :as looking]
   [penpot-cli.manage :as manage]
   [penpot-cli.repairs :as repairs]
   [penpot-cli.server :as server]
   [penpot-cli.since :as since]
   [penpot-cli.work :as work]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

(defn- alone
  "A command that is a job of one piece."
  [kind {:keys [file dry allow ask] :as asked}]
  (p/let [t0 (log/now) id (uuid/uuid file)
          _ (when (and (#{"ops" "edit"} kind) (empty? (if (= "ops" kind) (:ops asked) (:edits asked)))) (write/nothing! "there is nothing in the list: a piece " kind " needs its " (if (= "ops" kind) "ops" "edits")))
          _ (p/let [f (files/read-file id)] (when-not dry (files/seems-free! f)))
          {:keys [w rows]} (doors/work-out [(-> (dissoc asked :cmd :dry :ask) (assoc :path kind :do kind))] {:dry dry})
          bad (filterv #(not= "good" (:state %)) rows)
          _ (when (seq bad) (throw (ex-info (str/join "; " (distinct (map :why bad))) {:state "NOTHING WRITTEN" :problems (into [] (mapcat :problems) bad) :stack (some :stack bad) :lacks (some (comp :lacks :engine) bad)})))
          t1 (log/now) compute (log/secs t0)
          end (doors/end-of w (when-not (= "edit" kind) kind) {:dry dry :allow allow :record {:name kind :ask ask}})
          of (fn [id] (work/report (get-in w [:first id]) (get-in w [:first id :data]) (get-in w [:now id :data]) (get-in w [:redo id]) (or (:ops asked) (:edits asked))))]
    (merge end {:dry (boolean dry) :names (or (:names w) {}) :returned (some :returned rows) :compute compute :save (log/secs t1) :seconds (log/secs t0)
                :pieces (mapv #(dissoc % :def) rows) :reports (mapv of (sort-by #(not= id %) (keys (:first w))))})))

(defn undo
  "Puts back what a job or a command wrote, in all its files; without a job, the last one that is not undone. What somebody changed after in the same place stops it, and it says where.
  `marks`: see `history/marks-of`."
  [{:keys [job dry ask marks]}]
  (p/let [marks (history/marks-of marks)
          job (or job (:id (last (remove #(or (:undone %) (:undoes %) (not= "SAVED" (:state %))) (history/records)))) (write/nothing! "there is nothing to undo"))
          r (or (history/record job) (write/nothing! "no job " job))
          _ (when-not (contains? #{"SAVED" "ROLLBACK FAILED"} (:state r)) (write/nothing! "\"" job "\" ended in " (:state r) ": there is nothing to undo"))
          _ (when (:undone r) (write/nothing! "\"" job "\" is undone already by " (:undone r)))
          files (reverse (filter #(contains? #{"saved" "not back"} (:state %)) (:files r)))
          gone (remove #(history/delta? job (:n %)) files)
          left (when (seq gone) (p/all (mapv (fn [{:keys [id version name]}]
                                               (->> (server/rpc "get-file-snapshots" {:file-id (uuid/uuid id)})
                                                    (p/fmap (fn [l] (if (some #(= version (str (:id %))) l) (str "penpot-cli restore " id " " version "   (" name ")") (str name ": its version of before is not in Penpot either"))))))
                                             files)))
          _ (when left (write/nothing! "what \"" job "\" changed is not kept any more, so it cannot be undone layer by layer. A version of the whole file can come back, and what was changed after it goes too:\n  " (str/join "\n  " left)))
          rows (p/all (mapv (fn [{:keys [id n name]}]
                              (p/let [f (files/read-file (uuid/uuid id)) {:keys [changes conflicts]} (history/back (:data f) (history/read-delta job n) false marks)]
                                {:file f :redo (vec (write/to-put-back (:data f) changes)) :bad (map #(assoc % :file name) conflicts)}))
                            files))
          bad (into [] (mapcat :bad) rows)
          _ (when (seq bad) (write/stop! "NOTHING WRITTEN" (str (count bad) " things were changed by somebody after it") {:problems bad}))
          end (write/finish (mapv (fn [{:keys [file redo]}] {:file file :redo redo :data (ch/process-changes (:data file) redo false) :what "undo" :exact true}) rows)
                      {:dry dry :allow guard/kinds :record {:name (str "undo " (:name r)) :undoes job :ask ask}})]
    (when (= "SAVED" (:state end)) (history/put-record! (assoc (history/record job) :undone (:job end))))
    (assoc end :undoes job)))

(defn warm
  "Everything ready for the first change: files, values of the tokens, fonts, renderer."
  [{:keys [files]}]
  (p/let [t0 (log/now)
          l (p/loop [todo files out []]
              (if-let [id (first todo)]
                (p/let [a (log/now) f (files/read-file (uuid/uuid id))
                        _ (work/values-or-none f)
                        _ (engine/load-fonts! (get @files/font-variants (:id f)) (mapcat #(vals (:objects %)) (vals (get-in f [:data :pages-index]))))]
                  (p/recur (rest todo) (conj out {:name (:name f) :seconds (log/secs a)})))
                out))]
    {:warm l :memory (js/Math.round (/ (.-rss (js/process.memoryUsage)) 1048576)) :seconds (log/secs t0)}))

(defn- update-all [{:keys [dry ask independent] :as json}]
  (p/let [l (libraries/all-linked json)]
    (jobs/run doors/doors {:dry dry :ask ask :independent independent
                           :request {:name "update all" :verify false
                                     :pieces (mapv (fn [f] {:piece (str (:project f) "/" (:name f) " " (subs (str (:id f)) 32)) :do "update" :file (str (:id f))}) l)}})))

(defn handle [{:keys [cmd] :as json}]
  (case cmd
    ("edit" "ops" "script" "themes" "mend" "accept" "reset" "switch" "swap") (alone cmd json)
    "status" (libraries/status json)
    "update" (if (:file json) (alone cmd json) (update-all json))
    "run" (jobs/run doors/doors json)
    "resume" (jobs/again doors/doors json)
    "undo" (undo json)
    "jobs" (jobs/listing json)
    "job" (jobs/one json)
    "after-crash" (jobs/after-crash json)
    "picture" (if (:boards json) (looking/picture-of-boards json) (looking/picture json))
    "diff" (since/diff json)
    "fixes" (repairs/find-fixes json)
    "fix" (repairs/fix json)
    "find" (looking/find-layers json)
    "layers" (looking/layers-named json)
    "verify" (looking/verify json)
    "read" (looking/reading json)
    "files" (manage/listing json)
    "server" (manage/on-server json)
    "tag" (write/tag json)
    "fonts" (folder/fonts json)
    "compare" (folder/same? json)
    "versions" (write/versions json)
    "restore" (write/restore json)
    "warm" (warm json)
    (p/resolved {:error (str "unknown: " cmd)})))
