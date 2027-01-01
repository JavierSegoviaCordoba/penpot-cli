;; The commands of the oracle. See ../README.md.
(ns penpot-oracle.main
  (:require
   ["node:path" :as path]
   [app.common.schema :as sm]
   [app.common.types.shape]
   [cuerdas.core :as str]
   [penpot-oracle.compare :as compare]
   [penpot-oracle.disk :as disk]
   [penpot-oracle.files :as files]
   [penpot-oracle.heard :as heard]
   [penpot-oracle.small.all :as small]
   [penpot-oracle.sync :as sync]
   [penpot-oracle.tokens-file :as tokens-file]
   [penpot-oracle.world :as w]))

(defn- record! "The answer of Penpot to a case that is on the disk." [folder]
  (let [files (disk/read-files folder) {:keys [file] :as task} (disk/read-task folder) answer (sync/run task files)]
    (disk/write-answer! folder answer)
    (assoc answer :file (assoc (get files file) :data (:after answer)) :files files)))

(defn- write-small! [out only]
  (let [results (doall (for [c small/cases :when (or (nil? only) (str/includes? (:name c) only))]
                         (try (let [{:keys [task files]} (small/build c) folder (path/join out (:name c))]
                                (disk/write-input! folder task files)
                                (let [{:keys [redo file files]} (record! folder) l (w/problems file files)]
                                  (println (:name c) (count redo) "changes" (if (seq l) (str "and then it has " (pr-str l)) ""))) true)
                              (catch :default e (println "FAILED" (:name c) (or (ex-message e) (str e)) (pr-str (some->> (ex-data e) ::sm/explain :errors (take 2) (map #(select-keys % [:in :value])))) (.-stack e)) false))))]
    (println (count (filter true? results)) "of" (count results) "recorded")
    (every? true? results)))

(defn- record-all! [folder]
  (doseq [c (disk/cases folder)]
    (let [{:keys [redo seconds]} (record! c)] (println c (count redo) "changes, sync" (.toFixed (:sync seconds) 3) "s, apply" (.toFixed (:apply seconds) 3) "s")))
  true)

(defn- say-links! "The other files that the layers of a case name, and how many times each one: a library that the case has to have." [folder]
  (doseq [c (disk/cases folder)]
    (let [{:keys [file]} (disk/read-task c) data (:data (get (disk/read-files c) file)) of-library [:component-file :fill-color-ref-file :stroke-color-ref-file :typography-ref-file]
          refs (for [page (vals (:pages-index data)) s (vals (:objects page)) m (tree-seq coll? seq s) :when (map? m) k of-library :let [v (get m k)] :when (and v (not= v file))] v)]
      (println c (pr-str (update-keys (frequencies refs) str)))))
  true)

(defn- compare-all! [expected actual]
  (let [results (doall (for [c (disk/cases expected)] (compare/report! c (path/join actual (path/relative expected c)))))]
    (println (count (filter true? results)) "equal of" (count results))
    (and (seq results) (every? true? results))))

(def ^:private usage "small <folder> [name] | record <folder> | compare <folder of cases> [folder of answers] | tokens-file <folder> | links <folder> | files <before> <expected> <actual> | heard <folder of a page process> | replay <folder of page processes> <before> <out>")

(defn main []
  (let [[command a b c] (drop 2 (.-argv js/process))
        right (case command
                "small" (write-small! a b)
                "record" (record-all! a)
                "compare" (compare-all! a (or b a))
                "tokens-file" (tokens-file/write! a)
                "links" (say-links! a)
                "heard" (heard/report! a)
                "replay" (heard/replay! a b c)
                "files" (files/report! a b c)
                (do (println usage) false))]
    (set! (.-exitCode js/process) (if right 0 1))))
