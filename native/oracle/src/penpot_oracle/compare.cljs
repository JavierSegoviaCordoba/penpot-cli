;; Whether two answers to a case are the same, by the rules of FORMAT.md.
(ns penpot-oracle.compare
  (:require
   ["node:path" :as path]
   [app.common.files.helpers :as cfh]
   [app.common.types.component :as ctk]
   [cuerdas.core :as str]
   [penpot-oracle.disk :as disk]
   [penpot-oracle.pairing :as pairing]
   [penpot-oracle.plain :refer [plain differences]]
   [penpot-oracle.sequences :as sequences]
   [penpot-oracle.sync :as sync]))

(defn- objects-of "{[:page id] objects, [:component id] objects}" [data]
  (into {} (concat (for [[id p] (:pages-index data)] [[:page id] (:objects p)]) (for [[id c] (:components data) :when (:objects c)] [[:component id] (:objects c)]))))

(defn- place "Who a layer is, for a person." [data [kind id :as container] layer-id]
  (let [objects (get (objects-of data) container) layer (get objects layer-id)
        head (some #(let [s (objects %)] (when (ctk/instance-head? s) s)) (when layer (cons layer-id (cfh/get-parent-ids objects layer-id))))]
    {:container (or (get-in data [(case kind :page :pages-index :component :components) id :name]) (str id)) :component (:name head) :layer (:name layer) :id layer-id}))

(defn- layer-differences
  "Layer by layer. Both come from the same file, so what was not changed is the same thing in memory and is not looked at."
  [a b names]
  (let [as (objects-of a) bs (objects-of b)]
    (for [container (distinct (concat (keys as) (keys bs)))
          :when (not (identical? (get as container) (get bs container)))
          :let [x (get as container) y (into {} (map (fn [[k v]] [(get names k k) v])) (get bs container))]
          id (distinct (concat (keys x) (keys y)))
          :let [s (get x id) t (get y id)]
          :when (not (identical? s t))
          d (differences (plain s {}) (plain t names))]
      (merge (place (if s a b) container id) {:attr (first (:path d)) :path (vec (rest (:path d)))} (select-keys d [:expected :actual :near])))))

(defn- rest-of "The file without its layers." [data]
  (-> data (update :pages-index update-vals #(dissoc % :objects)) (cond-> (:components data) (update :components update-vals #(dissoc % :objects)))))

(defn result-differences "Two states of the data of a file, whose layers may have other ids: see `names` in plain.cljs." [a b names]
  (concat (layer-differences a b names)
          (map (fn [d] (-> d (assoc :attr (first (:path d))) (update :path #(vec (rest %))))) (differences (plain (rest-of a) {}) (plain (rest-of b) names)))))

(defn- kind [k] (fn [d] (assoc (dissoc d :near) :kind (if (:near d) :float k))))

(defn compare-answers
  "Every difference between two answers {:redo :undo} to the same file: [{:kind :container :component :layer :attr :path :expected :actual}].
  :kind is :result, :changes, :measured, :undo or, if two numbers are almost the same, :float."
  [data expected actual]
  (let [names (pairing/pairs data (:redo expected) (:redo actual))
        a     (sync/apply-changes data (:redo expected))
        b     (sync/apply-changes data (:redo actual))]
    (concat (map (kind :result) (result-differences a b names))
            (map (fn [d] ((kind (:kind d)) (merge (when-let [[container id] (:at d)] (place a container id)) (dissoc d :at))))
                 (sequences/differences-of data (:redo expected) (:redo actual) names))
            (map #(assoc (dissoc % :near) :kind :undo) (result-differences (sync/apply-changes a (:undo expected)) (sync/apply-changes b (:undo actual)) names)))))

(defn- short-value [v] (let [s (pr-str v)] (if (> (count s) 160) (str (subs s 0 160) "...") s)))
(defn line [{:keys [kind container component layer id attr path expected actual]}]
  (str "  " (name kind) ": " (str/join " > " (remove nil? [container component layer])) (when id (str " (" id ")")) " " (pr-str attr) (when (seq path) (str " " (pr-str path)))
       "\n    expected " (short-value expected) "\n    actual   " (short-value actual)))

(def ^:private shown 10)
(defn report!
  "Compares the answer in `actual-folder` (`actual.transit`) with the one of a case, and says it. True if they are equal; the undo alone does not count."
  [case-folder actual-folder]
  (if-not (disk/there? actual-folder "actual.transit")
    (do (println "MISSING" actual-folder) false)
    (let [answer (fn [folder name] (let [m (disk/read-transit (path/join folder name))] {:redo (:redo-changes m) :undo (:undo-changes m)}))
          _      (sync/fixed! (disk/read-task case-folder))
          data   (:data (disk/plain (disk/read-transit (path/join case-folder "file.transit"))))
          found  (try (vec (compare-answers data (answer case-folder "expected.transit") (answer actual-folder "actual.transit")))
                      (catch :default e [{:kind :broken :attr (ex-message e)}]))
          counts (frequencies (map :kind found))
          equal  (empty? (dissoc counts :undo))]
      (println (if equal "equal" "DIFFERENT") case-folder (if (seq found) (pr-str counts) ""))
      (doseq [d (take shown (sort-by #(= :undo (:kind %)) found))] (println (line d)))
      equal)))
