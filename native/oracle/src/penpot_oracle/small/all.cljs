;; Every small case, by name.
(ns penpot-oracle.small.all
  (:require
   [penpot-oracle.ids :as ids]
   [penpot-oracle.small.assets :as assets]
   [penpot-oracle.small.attributes :as attributes]
   [penpot-oracle.small.boards :as boards]
   [penpot-oracle.small.layers :as layers]
   [penpot-oracle.small.nested :as nested]
   [penpot-oracle.small.touched :as touched]
   [penpot-oracle.world :as w]))

(def now "The clock of every invented case." 1577836800000)
(def cases
  (into [] (mapcat (fn [[group cases]] (map (fn [[name about & more]] {:name (str group "/" name) :about about :options (if (map? (first more)) (first more) {}) :draw (last more)}) cases)))
        [["attributes" attributes/cases] ["layers" layers/cases] ["touched" touched/cases] ["nested" nested/cases] ["assets" assets/cases] ["boards" boards/cases]]))

(defn task "{:task :files} of a world: what `disk/write-input!` takes." [w about {:keys [library asset asset-type] :or {library :kit}}]
  {:task {:file (w/id w :app) :library (w/id w library) :asset-type asset-type :asset-id (when asset (w/id w asset)) :now now :about about}
   :files (into {} (map (juxt :id identity)) (vals (:files w)))})

(defn build "The files of a case, always with the same ids." [{:keys [draw about options]}]
  (ids/fixed! "00000000-0000-8000-8000-" now)
  (let [{:keys [files task] :as built} (task (draw) about options)]
    ;; the file that takes the update is behind its library, so Penpot can only look at it after the sync
    (doseq [f (vals files) :when (or (not= (:id f) (:file task)) (= (:library task) (:file task))) :let [l (w/problems f files)]]
      (when (seq l) (throw (ex-info (str (:name f) " is not right: " (pr-str l)) {}))))
    built))
