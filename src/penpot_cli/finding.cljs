;; The components, colours and typographies that an operation names, in the file that is open and in its libraries.
(ns penpot-cli.finding
  (:require
   [app.common.path-names :as cpn]
   [app.common.types.components-list :as ctkl]
   [cuerdas.core :as str]
   [penpot-cli.opened :refer [no file-id id-of layer]]
   [penpot-cli.page :as page]))

(defn- open-files "Own file first." [] (let [fs (:files (page/state)) own (file-id)] (cons (get fs own) (vals (dissoc fs own)))))
(defn- in-library [library l] (if library (or (seq (filter #(or (= library (:name %)) (= library (str (:id %)))) l)) (no "no library " library)) l))
(defn- full [c] (cpn/merge-path-item (:path c) (:name c)))
(defn- near [s] (str/replace (str/lower s) #"\s*/\s*" "/"))

(defn find-component [v {:keys [library props own like]}]
  (let [v (if (str/starts-with? (str v) "$") (str (id-of v)) (str v)) from (when like (:component-file (or (layer (id-of like)) (no "no layer " like))))
        l (cond own (take 1 (open-files)) library (in-library library (open-files)) from (filter #(= from (:id %)) (open-files)) :else (open-files))
        props (into {} (map (fn [[k v]] [(str/lower (name k)) (str v)])) props)
        all (for [f l c (vals (get-in f [:data :components])) :when (and (not (:deleted c)) (or (= v (str (:id c))) (= (near v) (near (full c)))))] [f c])
        all (cond->> all (seq props) (filter (fn [[_ c]] (let [m (into {} (map (juxt (comp str/lower :name) :value)) (:variant-properties c))] (every? (fn [[k v]] (= v (get m k))) props)))))]
    (case (count all) 0 (no "no component " v (when (seq props) (str " with " (pr-str props)))) 1 (first all)
          (no (count all) " components are called " v ": add props, library or use its id. " (str/join "; " (map (fn [[f c]] (str (:name f) " " (str/join ", " (map #(str (:name %) "=" (:value %)) (:variant-properties c))))) (take 12 all)))))))

(defn find-asset [kind v library word]
  (let [v (if (str/starts-with? (str v) "$") (str (id-of v)) (str v))
        l (for [f (if library (in-library library (open-files)) (take 1 (open-files))) [id c] (get-in f [:data kind]) :when (or (= v (str id)) (= (near v) (near (full c))))] [f id])]
    (case (count l) 1 (first l) 0 (no "no " word " " v) (no (count l) " " word "s are called " v ": use the id"))))

(defn component-at [id] (let [s (layer id) f (get (:files (page/state)) (:component-file s))] (when (:component-id s) (ctkl/get-component (:data f) (:component-id s) true))))
(defn props-of [id] (clj->js (mapv #(select-keys % [:name :value]) (:variant-properties (component-at id)))))
