;; In a job of many files, each one that is done is looked at and made ready to be sent while it is in memory, and then it rests on disk (resting.cljs).
(ns penpot-cli.rests
  (:require
   ["node:fs" :as fs]
   [app.common.files.changes :as ch]
   [app.common.transit :as t]
   [penpot-cli.disk :as disk]
   [penpot-cli.files :as files]
   [penpot-cli.resting :as resting]
   [penpot-cli.work :as work]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

(defn- on-disk [file]
  (if (resting/resting? file) file
      (let [path (disk/copy-of file)] (resting/resting file #(:data (files/plain (t/decode-str (fs/readFileSync path "utf8"))))))))

(defn rest!
  "The job with that file at rest, if it changes it: {:ahead {id what write.cljs has ready} :reports {id {:redo :report}}} too. Both are of those changes: with other ones they are made again."
  [w id]
  (swap! files/in-memory dissoc id)
  (if-let [f (get-in w [:first id])]
    (p/let [now (get-in w [:now id]) redo (get-in w [:redo id]) before (on-disk f)
            with  (fn [data redo] (resting/resting (assoc now :data data) #(ch/process-changes (:data before) (vec redo) false)))
            ahead (write/ahead {:file f :now now :redo redo :asked (get-in w [:asked id])})]
      (-> w (assoc-in [:first id] before) (assoc-in [:now id] (with (:data now) redo))
          (assoc-in [:ahead id] (update ahead :job (fn [job] (-> (dissoc job :data) (assoc :file before :now (with (:data job) (:redo job)))))))
          (assoc-in [:reports id] {:redo redo :report (work/report f (:data f) (:data now) redo [])})))
    w))

(defn report-of "What a job did to a file, or nil if it has to be looked at." [w id]
  (let [{:keys [redo report]} (get-in w [:reports id])] (when (and report (identical? redo (get-in w [:redo id]))) report)))

(defn end! "The job has ended." [] (disk/drop-copies!) (resting/forget!))
