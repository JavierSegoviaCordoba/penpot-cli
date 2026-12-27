;; Boards and layers by what a person writes for them in `diff`: an id, a name or the end of the way to it. A name that several have is said, never guessed.
(ns penpot-cli.named
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.uuid :as uuid]
   [clojure.string :as str]))

(defn way
  "\"Page > Board > Row > Label\", of the layer `id` of {:page :objects}."
  [{:keys [page objects]} id]
  (str/join " > " (into [page] (map #(:name (get objects %))) (concat (reverse (remove #{uuid/zero} (cfh/get-parent-ids objects id))) [id]))))

(defn called?
  "Whether `called` is the id of the layer, its name, or the end of the way to it."
  [{:keys [objects] :as state} id called]
  (let [s (get objects id) names (mapv str/trim (str/split called #" > "))]
    (or (= called (str id)) (= called (:name s))
        (boolean (and (next names) (= (last names) (:name s))
                      (= names (mapv str/trim (take-last (count names) (str/split (way state id) #" > ")))))))))

(defn one!
  "Refuses what was written when it can be several boards or layers, or, with `needed`, none. `found`: {id way} of all the files."
  [option typed found needed]
  (cond
    (next found) (throw (ex-info (str "refused: " option " " typed " can be " (count found) " of them, say its id: "
                                      (str/join "; " (map (fn [[id way]] (str way " (" id ")")) (take 10 (sort-by val found))))
                                      (when (> (count found) 10) "; ...")) {}))
    (and needed (empty? found)) (throw (ex-info (str "refused: " option " " typed ": there is no board with that name or id that is seen") {}))))
