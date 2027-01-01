;; Whole files as the server gives them, after a job: the ones of Penpot against the ones of another engine.
(ns penpot-oracle.files
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [cuerdas.core :as str]
   [penpot-oracle.compare :as compare]
   [penpot-oracle.disk :as disk]
   [penpot-oracle.places :as places]
   [penpot-oracle.plain :refer [plain differences]]))

(def of-the-server
  "What the server writes by itself and no engine has to give. Nothing else is left out, and `report!` says each one that was different."
  {:revn "the number of the revision" :vern "the number that guards the version" :modified-at "the date of the save"})

(defn- read-folder "{id file}" [folder]
  (into {} (comp (filter #(str/ends-with? % ".transit")) (map #(disk/plain (disk/read-transit (path/join folder %)))) (map (juxt :id identity))) (fs/readdirSync folder)))

(defn- date? "Penpot writes in a component, a token and its set and theme when it was changed for the last time: both have one, and it is another one."
  [{:keys [attr path]}] (= [:modified-at :ms] (take-last 2 (cons attr path))))

(defn compare-files "{id of a file, its differences}, and {:left-out {id the fields}}." [before expected actual]
  (let [data  (fn [files] (update-vals files :data)) names (places/pairs (data before) (data expected) (data actual))
        outer (fn [f names] (plain (apply dissoc f :data (keys of-the-server)) names))]
    (into {} (for [id (distinct (concat (keys expected) (keys actual))) :let [a (get expected id) b (get actual id)]]
               (let [all (if (and a b)
                               (into (mapv #(assoc % :attr (first (:path %)) :path (vec (rest (:path %)))) (differences (outer a {}) (outer b names))) (compare/result-differences (:data a) (:data b) names))
                               [{:kind :missing :attr (if a "the actual one is missing" "nobody expected it")}])]
                 [id {:name (:name (or a b)) :left-out (filterv #(not= (get a %) (get b %)) (keys of-the-server)) :dates (count (filter date? all)) :found (into [] (remove date?) all)}])))))

(def ^:private shown 20)
(defn report! "True if all the files are equal." [before expected actual]
  (let [results (compare-files (read-folder before) (read-folder expected) (read-folder actual))]
    (doseq [[id {:keys [name left-out found dates]}] results :let [found (map (fn [d] (assoc d :kind (cond (:near d) :float (:kind d) (:kind d) :else :result))) found)]]
      (println (if (seq found) "DIFFERENT" "equal") name (str "(" id ")") (if (seq found) (pr-str (frequencies (map :kind found))) ""))
      (doseq [k left-out] (println "  left out:" (clojure.core/name k) "-" (of-the-server k)))
      (when (pos? dates) (println "  left out:" dates "dates of components and tokens that were changed"))
      (doseq [[attr l] (sort-by (comp - count val) (group-by :attr found))
              :let [far (keep (fn [{:keys [expected actual]}] (when (and (number? expected) (number? actual)) (abs (- expected actual)))) l)]]
        (println "  " (count l) (pr-str attr) (if (seq far) (str "numbers: " (count far) ", the farthest " (.toFixed (reduce max far) 6)) "")))
      (doseq [d (take shown (sort-by #(number? (:expected %)) found))] (println (compare/line d))))
    (and (seq results) (every? #(empty? (:found %)) (vals results)))))
