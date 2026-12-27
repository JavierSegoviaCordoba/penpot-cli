;; The components that changed in the libraries of a file since a moment: what `--expect library` expects. Penpot keeps in each component when it changed the
;; last time; what has no such moment, or a library that cannot be read, is said and nothing of it is expected.
(ns penpot-cli.updates
  (:require
   [penpot-cli.files :as files]
   [penpot-cli.server :as server]
   [promesa.core :as p]))

(defn- full-name [{:keys [path name]}] (if (seq path) (str path " / " name) name))

(defn since
  "{:components [{:id :file :library :name}] :unknown [why]} of those libraries, read whole, from the moment `at` (ISO). A library that could not be read is
  {:name :why}."
  [libraries at]
  (let [from (js/Date.parse at)
        read (remove :why libraries)
        all (for [{:keys [id data] library :name} read [cid c] (:components data) :when (not (:deleted c))]
              {:id cid :file id :library library :name (full-name c) :at (some-> (:modified-at c) inst-ms)})
        dateless (remove :at all)]
    {:components (vec (sort-by (juxt :library :name) (into [] (comp (filter #(some-> (:at %) (> from))) (map #(dissoc % :at))) all)))
     :unknown (cond-> (vec (for [{:keys [name why]} libraries :when why] (str "the library \"" name "\" could not be read: " why)))
                (empty? libraries) (conj "the file has no library")
                (seq dateless) (conj (str (count dateless) " components do not say when they changed: " (pr-str (vec (take 5 (map :name dateless)))))))}))

(defn of-file
  "`since` of the libraries that the file uses, and of the file itself when it is a library."
  [file at]
  (p/let [links (server/rpc "get-file-libraries" {:file-id (:id file)})
          libraries (p/all (mapv (fn [{:keys [id name]}] (p/catch (files/read-file id) (fn [e] {:name name :why (or (ex-message e) (str e))}))) links))]
    (since (cond-> (vec libraries) (:is-shared file) (conj file)) at)))
