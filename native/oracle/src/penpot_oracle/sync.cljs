;; The sync of a library as Penpot works it out, without the page. It calls its shared code as the event `sync-file` of its page does
;; (frontend/src/app/main/data/workspace/libraries.cljs, MPL 2.0, Copyright (c) KALEIDOS SUBSIDIARY SL).
(ns penpot-oracle.sync
  (:require
   [app.common.files.changes :as ch]
   [app.common.files.changes-builder :as pcb]
   [app.common.logic.libraries :as cll]
   [app.common.uuid :as uuid]
   [penpot-oracle.ids :as ids]))

(defn apply-changes [data changes] (ch/process-changes data changes false))

(defn fixed! "The ids and the clock of a case." [{:keys [now]}] (ids/fixed! "ffffffff-ffff-4fff-8fff-" now))

(defn- timed [f] (let [t (js/performance.now) r (f)] [r (/ (- (js/performance.now) t) 1000)]))

(defn new-names "The new id of every layer that is added, in the order in which they are added: {id id}." [redo]
  (into {} (map-indexed (fn [i id] [id (ids/added (inc i))])) (distinct (keep #(when (= :add-obj (:type %)) (:id %)) redo))))

(defn- frames "The boards that the layout is asked for after the sync." [data redo]
  (into [] (comp (mapcat (fn [c] (map (fn [f] [(:page-id c) (:id f)]) (ch/frames-changed data c)))) (distinct)) redo))

(defn run
  "{:redo :undo :after :frames :seconds {:sync :apply}}. `files`: {id file}, whole and plain."
  [{:keys [file library asset-type asset-id] :as task} files]
  (fixed! task)
  (let [data (get-in files [file :data])
        [changes sync-s] (timed #(let [c (cll/generate-sync-file-changes (pcb/empty-changes) (uuid/next) asset-type file asset-id library files file)]
                                   (assoc c :undo-changes (vec (:undo-changes c)))))
        names (new-names (:redo-changes changes))
        redo  (ids/rename (:redo-changes changes) names)
        [after apply-s] (timed #(apply-changes data redo))]
    {:redo redo :undo (ids/rename (:undo-changes changes) names) :after after :frames (frames data redo) :seconds {:sync sync-s :apply apply-s}}))
