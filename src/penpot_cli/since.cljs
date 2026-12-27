;; What changed in several files since a version of each one. The version is found in all of them before anything is looked at.
(ns penpot-cli.since
  (:require
   [app.common.uuid :as uuid]
   [clojure.string :as str]
   [penpot-cli.analysis :as analysis]
   [penpot-cli.design :as design]
   [penpot-cli.log :as log]
   [penpot-cli.server :as server]
   [promesa.core :as p]))

(defn- no! [& words] (throw (ex-info (apply str "refused: " words) {})))
(defn- at [v] (.toISOString (js/Date. (.valueOf (:created-at v)))))

(defn version-of "The version of a file that a person named: by its id, by its whole name, or \"last\", the one of before the last write of this program." [file-name l from]
  (let [named (cond (= "last" from) (take 1 (filter #(str/starts-with? (or (:label %) "") "before penpot-cli") l))
                    :else (or (seq (filter #(= from (str (:id %))) l)) (filter #(= from (:label %)) l)))]
    (cond (empty? named) (no! "\"" file-name "\" has no version " (pr-str from) ": `penpot-cli versions` says the ones that it has")
          (next named)   (no! "\"" file-name "\" has " (count named) " versions " (pr-str from) ", say the id of one: " (str/join ", " (map #(str (:id %) " (" (at %) ")") named)))
          :else (let [v (first named)] {:id (str (:id v)) :label (:label v) :at (at v)}))))

(defn diff
  "What looks different in each file since that version: {:files [what `changed/look-at` says of each] :boards :equal :changed :failed}. Nothing is written in Penpot."
  [{:keys [files from names] :as asked}]
  (p/let [t0    (log/now)
          _     (when design/folder (no! "a folder has no versions: the files have to be the ones of the server"))
          files (vec (distinct files))
          since (analysis/one-by-one (fn [id] (p/fmap #(version-of (get names (keyword id) id) % from) (server/rpc "get-file-snapshots" {:file-id (uuid/uuid id)}))) files)
          {:keys [looks failed]} (analysis/of-files (assoc asked :look "changed" :kind :comparison :versions (zipmap (map keyword files) since)))
          sum   (fn [k] (reduce + 0 (map k looks)))]
    {:from from :files looks :boards (sum :boards) :painted (sum :painted) :equal (sum :equal) :changed (sum (comp count :changed)) :failed failed :seconds (log/secs t0)}))
