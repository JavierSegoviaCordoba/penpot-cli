;; What the work of a job (jobs.cljs, which pieces; tree.cljs, which files and in which order) needs of the rest.
(ns penpot-cli.doors
  (:require
   [app.common.files.tokens :as cfo]
   [app.common.uuid :as uuid]
   [penpot-cli.files :as files]
   [penpot-cli.libraries :as libraries]
   [penpot-cli.log :as log]
   [penpot-cli.looking :as looking]
   [penpot-cli.rests :as rests]
   [penpot-cli.server :as server]
   [penpot-cli.tree :as tree]
   [penpot-cli.work :as work]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

(defn end-of
  "Writes what a job in memory has, all its files as one thing."
  [w what {:keys [kinds-of-pieces] :as opts}]
  (write/finish (mapv (fn [[id f]] {:file f :now (get-in w [:now id]) :ahead (get-in w [:ahead id]) :redo (get-in w [:redo id]) :asked (get-in w [:asked id]) :what what}) (:first w))
          (assoc opts :allow (into (vec (:allow opts)) kinds-of-pieces) :after (fn [] (p/all (mapv #(%) (:after w)))))))

(def ^:private tree-doors
  {:look work/look :rest! rests/rest! :free! files/seems-free! :put work/put-in :users-of libraries/users-of :links libraries/links :changed libraries/changed-assets :behind libraries/behind :stale? libraries/old-values? :odd looking/odd-copies
   :source-of (fn [f] (cfo/get-effective-tokens-source (:data f)))
   :with-pictures work/with-pictures :mark! (fn [file library] (server/rpc "update-file-library-sync-status" {:file-id file :library-id library}))})

(defn work-out [pieces {:keys [dry verify alone] :as opts}] (tree/work-out tree-doors {} pieces {:dry dry :alone alone :first (:first opts) :verify verify :rules (work/rules)}))

(def doors
  "What jobs.cljs needs."
  {:compute work-out :stop! write/stop! :secs log/secs :now log/now :end end-of
   ;; more files than the ones that stay in memory would be read twice: each one is read, and looked at, when its turn comes
   :open (fn [ids dry] (if (> (count ids) files/most-files) (p/resolved ids) (p/all (mapv (fn [id] (p/let [f (files/read-file (uuid/uuid id)) _ (when-not dry (files/seems-free! f))] (:id f))) ids))))
   ;; what branches.cljs asks of the files of the pieces, as they are before the job
   :known (fn [ids] (p/let [l (p/all (mapv (fn [id] (p/let [f (files/read-file (uuid/uuid id)) libs (libraries/links (:id f))] [id f (mapv (comp str :id) libs)])) ids))]
                      {:files (into {} (map (fn [[id f]] [id f])) l) :libraries (into {} (map (fn [[id _ libs]] [id libs])) l)}))
   :verify (fn [w id] (looking/verify-in-job w (uuid/uuid id)))
   :report (fn [w] (mapv (fn [[id f]] (or (rests/report-of w id) (work/report f (:data f) (get-in w [:now id :data]) (get-in w [:redo id]) []))) (:first w)))})
