;; What a page process left (see ../../page). Whether the pure answer is the one of the real page: its commit against
;; the sync of sync.cljs over the same files. And the files that its commits give.
(ns penpot-oracle.heard
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [app.common.transit :as t]
   [app.common.uuid :as uuid]
   [cuerdas.core :as str]
   [penpot-oracle.compare :as compare]
   [penpot-oracle.disk :as disk]
   [penpot-oracle.sync :as sync]))

(defn- given "The files that the process was given: {id file}." [folder]
  (into {} (comp (map #(disk/plain (disk/read-transit (path/join folder "given" %)))) (map (juxt :id identity))) (fs/readdirSync (path/join folder "given"))))

(defn- syncs "The syncs with changes of an update: the numbers of their commits. The first one is the whole library; after it, in a library that takes its own update, the
  page syncs each component that changed."
  [commits] (keep-indexed (fn [i c] (when (and (= "event sync-file" (:part c)) (str/ends-with? (str (:origin c)) "/sync-file")) i)) commits))

(defn report! "`folder`: what one page process left. Its task has one update of one library." [folder]
  (let [task    (js->clj (js/JSON.parse (fs/readFileSync (path/join folder "task.json") "utf8")) :keywordize-keys true)
        file    (uuid/uuid (:file task))
        updates (filter #(= "update" (:do %)) (:steps task))
        library (uuid/uuid (first (:libraries (first updates))))
        commits (disk/read-transit (path/join folder "commits.transit"))
        files   (given folder)
        found   (vec (syncs commits))]
    (when-not (and (= 1 (count updates) (count (:libraries (first updates)))) (seq found)) (throw (ex-info "it has to be one update of one library, with changes" {})))
    (let [before (subvec commits 0 (first found)) commit (nth commits (first found))
          data   (reduce (fn [d c] (sync/apply-changes d (:redo c))) (get-in files [file :data]) before)
          pure   (sync/run {:file file :library library :now 1577836800000} (assoc-in files [file :data] data))
          all    (compare/compare-answers data {:redo (:redo commit) :undo (:undo commit)} pure)]
      (println (if (seq all) "DIFFERENT" "equal") (count (:redo commit)) "changes of the page," (count (:redo pure)) "of the pure sync, after" (count before) "commits of opening, and" (dec (count found)) "syncs of one component after it;" (pr-str (frequencies (map :kind all))))
      (doseq [d (take 20 all)] (println (compare/line d)))
      (empty? all))))

(defn replay! "Writes in `out` the files of `before` with every commit of the page processes in `folder` applied, in their order." [folder before out]
  (let [commits (mapcat #(disk/read-transit (path/join folder % "commits.transit")) (sort (fs/readdirSync folder)))
        of-file (group-by :file-id commits)]
    (fs/mkdirSync out #js {:recursive true})
    (doseq [name (fs/readdirSync before) :when (str/ends-with? name ".transit")
            :let [file (disk/plain (disk/read-transit (path/join before name))) mine (get of-file (:id file))]]
      (fs/writeFileSync (path/join out name) (t/encode-str (update file :data (fn [d] (reduce (fn [d c] (sync/apply-changes d (:redo c))) d mine)))))
      (println name (count mine) "commits," (reduce + (map (comp count :redo) mine)) "changes"))
    true))
