;; The recorder of the cases of the checks. See ../../README.md.
(ns penpot-checks.main
  (:require
   ["node:fs" :as fs]
   [cuerdas.core :as str]
   [penpot-checks.broken :as broken]
   [penpot-checks.disk :as disk]
   [penpot-checks.mixed :as mixed]
   [penpot-checks.must :as must]
   [penpot-checks.tested :as tested]))

(defn- record! [folder {:keys [make] :as c}]
  (try (let [c (if make (assoc c :input (make)) c) wrong (must/wrong (:must c) (disk/record! folder c))]
         (when wrong (println "NOT AS IT MUST BE" (:name c) wrong))
         (nil? wrong))
       (catch :default e (println "FAILED" (:name c) (or (ex-message e) (str e)) (.-stack e)) false)))

(defn main []
  (let [[folder seeds only] (drop 2 (.-argv js/process))]
    (if-not folder (println "<folder> [how many random ones of each small case] [only the ones with this in the name]")
      (let [all     (concat (tested/cases) (broken/cases) (mixed/cases (js/parseInt (or seeds "20") 10)))
            _       (fs/rmSync folder #js {:recursive true :force true})
            results (doall (map #(record! folder %) (filter #(or (nil? only) (str/includes? (:name %) only)) all)))]
        (println (count (filter true? results)) "of" (count results) "recorded")
        (.exit js/process (if (every? true? results) 0 1))))))
