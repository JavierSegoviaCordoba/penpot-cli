;; The words of a file of a folder (design.cljs) and their fonts, without the rest of it: a file is some tens of MB and its texts are a small part.
(ns penpot-cli.font-texts
  (:require
   ["node:fs" :as fs]))

(defn- node-of "A piece of text as Penpot has it. What is not said stays out, so that who reads it puts its own." [^js n]
  (cond-> {:text (.-text n)}
    (some? (.-fontId n)) (assoc :font-id (.-fontId n))
    (some? (.-fontWeight n)) (assoc :font-weight (.-fontWeight n))
    (some? (.-fontStyle n)) (assoc :font-style (.-fontStyle n))))

(defn- pieces! "Gives to `found` each piece with words that there is under `n`." [^js n found]
  (when n
    (when (string? (.-text n)) (found n))
    (when-let [children (.-children n)] (doseq [child children] (pieces! child found)))))

(defn of-json "Every different piece of text of an answer of `get-file`, as one layer." [^js file]
  (let [all (volatile! (transient #{})) pages (.-pagesIndex ^js (.-data file))]
    (doseq [page (js/Object.values pages) layer (js/Object.values (.-objects ^js page))]
      (when (= "text" (.-type ^js layer)) (pieces! (.-content ^js layer) #(vswap! all conj! (node-of %)))))
    {:type :text :content {:children (vec (persistent! @all))}}))

(defn of-file [where]
  (try (of-json (js/JSON.parse (fs/readFileSync where "utf8")))
       (catch :default e (throw (ex-info (str "refused: " where " cannot be read: " (ex-message e)) {} e)))))
