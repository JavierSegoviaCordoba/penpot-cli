;; What changed in several files since a version of each one. The version is found in all of them before anything is looked at.
(ns penpot-cli.since
  (:require
   [app.common.uuid :as uuid]
   [clojure.string :as str]
   [penpot-cli.analysis :as analysis]
   [penpot-cli.design :as design]
   [penpot-cli.expected :as expected]
   [penpot-cli.log :as log]
   [penpot-cli.named :as named]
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

(defn- found
  "All that the files say of the `i` one of `k`, the boards or layers that something written can be."
  [looks path]
  (into {} (map #(get-in % path)) looks))

(defn answered
  "The answer of all the files. A name that several boards or layers have is refused, and a `--board` that is none."
  [{:keys [from expect board]} looks failed]
  (let [sum (fn [k] (reduce + 0 (map k looks)))
        rules (vec (for [[i text] (map-indexed vector expect)
                         :let [r (expected/rule text)]]
                     (let [all (found looks [:expect i :found])]
                       (when (contains? #{:layer :board} (:kind r)) (named/one! "--expect" (:text r) all false))
                       {:rule (:text r) :layers (max (count all) (sum #(get-in % [:expect i :layers] 0)))})))]
    (doseq [t board] (named/one! "--board" t (found looks [:chosen t]) (empty? failed)))
    (cond-> {:from from :files (mapv #(dissoc % :chosen :expect :library) looks) :boards (sum :boards) :painted (sum :painted) :equal (sum :equal)
             :changed (sum (comp count :changed)) :failed failed}
      (seq board) (assoc :others (sum :others))
      (seq expect) (assoc :hidden (sum :hidden) :surprises (sum (fn [f] (count (remove :expected (:changed f))))) :expect rules)
      (some :library looks) (assoc :library {:components (vec (sort-by (juxt :library :name) (into #{} (mapcat #(get-in % [:library :components])) looks)))
                                             :unknown (vec (distinct (mapcat #(get-in % [:library :unknown]) looks)))}))))

(defn diff
  "What looks different in each file since that version: {:files [what `changed/look-at` says of each] :boards :equal :changed :failed}. With `expect`, the rules of
  what may be different, also :surprises, how many boards have something that they do not say, :expect, how many layers each one is about, :hidden and, for
  `library`, :library. With `board`, only those boards are compared, and :others says how many are not. Nothing is written in Penpot."
  [{:keys [files from names expect] :as asked}]
  (p/let [t0    (log/now)
          _     (when design/folder (no! "a folder has no versions: the files have to be the ones of the server"))
          _     (run! expected/rule expect) ; a rule that is not clear is refused before anything is looked at
          files (vec (distinct files))
          since (analysis/one-by-one (fn [id] (p/fmap #(version-of (get names (keyword id) id) % from) (server/rpc "get-file-snapshots" {:file-id (uuid/uuid id)}))) files)
          {:keys [looks failed]} (analysis/of-files (assoc asked :look "changed" :kind :comparison :versions (zipmap (map keyword files) since)))]
    (assoc (answered asked looks failed) :seconds (log/secs t0))))
