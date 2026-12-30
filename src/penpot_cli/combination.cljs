;; A combination of themes: the ones that are on at the same time, one of each group. A file has as many groups as it needs, with the names that it wants.
(ns penpot-cli.combination
  (:require
   [app.common.files.tokens :as cfo]
   [app.common.types.tokens-lib :as ctob]
   [app.common.types.tokens-status :as ctos]
   [clojure.string :as str]))

(defn- no! [& words] (throw (ex-info (apply str "refused: " words) {})))
(defn- group-of [theme] (or (:group theme) ""))
(defn written "A theme as a person writes it: its group and its name, or its name alone when it has no group." [theme]
  (str (group-of theme) (when (seq (group-of theme)) "/") (:name theme)))
(defn- own? "Penpot keeps a theme of its own, that nobody made." [theme] (str/starts-with? (:name theme) "__PENPOT__"))

(defn- called
  "The theme that was asked for: with its group and its name, as a program says it, or as a person writes it. A name can have any letter, so nothing is cut."
  [all asked]
  (let [is?   (if (string? asked) #(= asked (written %)) #(and (= (:name asked) (:name %)) (= (or (:group asked) "") (group-of %))))
        found (filterv is? all) said (if (string? asked) asked (written asked))]
    (case (count found)
      0 (no! "there is no theme \"" said "\"; there are: " (str/join ", " (map #(str "\"" (written %) "\"") all)))
      1 (first found)
      (no! "\"" said "\" can be " (count found) " themes"))))

(defn file-with
  "The file with those themes on, only in memory: {:file :themes [{:group :name}] all the ones that are on}. A group that is not said stays as the file has it."
  [file source asked]
  (let [lib    (cfo/get-tokens-lib (:data source))
        all    (into [] (remove own?) (when lib (ctob/get-themes lib)))
        wanted (mapv #(called all %) asked)
        twice  (first (filter #(next (val %)) (group-by group-of wanted)))
        _      (when twice (no! "a picture has one theme of each group, and " (str/join " and " (map #(str "\"" (written %) "\"") (val twice))) " are of the same one"))
        groups (into #{} (map group-of) wanted)
        active (ctos/get-active-theme-ids (cfo/get-tokens-status (:data file)))
        chosen (into #{} (map ctob/get-id) wanted)
        on     (filterv #(or (chosen (ctob/get-id %)) (and (contains? active (ctob/get-id %)) (not (groups (group-of %))))) all)
        names  (into #{} (mapcat :sets) on)
        sets   (into #{} (comp (filter #(contains? names (ctob/get-name %))) (map ctob/get-id)) (ctob/get-sets lib))]
    {:file   (assoc-in file [:data :tokens-status] (ctos/make-tokens-status :active-theme-ids (into #{} (map ctob/get-id) on) :active-set-ids sets))
     :themes (mapv (fn [t] {:group (group-of t) :name (:name t)}) on)}))

(defn suffix "What the name of a picture has of the themes that were asked for: `.dark-compact`." [asked]
  (when (seq asked)
    (str "." (str/join "-" (map #(-> (if (string? %) (last (str/split % #"/")) (:name %)) .toLowerCase (.replace (js/RegExp. "[^\\p{L}\\p{N}]+" "gu") "-")) asked)))))

(defn free!
  "The first name that no other picture has yet, and it is taken: two groups can have a theme with the same name, and two boards the same name and end of id.
  `called`: the name with something more, that is nothing the first time."
  [taken called]
  (let [path (first (remove @taken (map #(called (when (pos? %) (str "-" (inc %)))) (range))))] (vswap! taken conj path) path))
