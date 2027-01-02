;; What a folder with a design (design.cljs) needs from the server, asked for before: its fonts. And whether it says the same as the server.
(ns penpot-cli.folder
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [app.common.data :as d]
   [app.common.json :as json]
   [app.common.types.tokens-lib :as ctob]
   [app.common.types.tokens-status :as ctos]
   [penpot-cli.design :as design]
   [penpot-cli.engine :as engine]
   [penpot-cli.files :as files]
   [penpot-cli.font-texts :as texts]
   [penpot-cli.server :as server]
   [promesa.core :as p]))

(defn fonts
  "Brings to the folder `design` the fonts of its files that are not there yet. The ones that somebody has uploaded need `fonts/variants.json`, that says which
  are of each file."
  [{:keys [design]}]
  (p/let [rows (design/listed design)
          ids  (mapv :id rows)
          vars (p/all (mapv (fn [id] (p/fmap (fn [l] [id (vec l)]) (server/rpc "get-font-variants" {:file-id id}))) ids))
          _    (fs/mkdirSync (path/join design "fonts") #js {:recursive true})
          _    (fs/writeFileSync (path/join design "fonts" "variants.json") (json/encode (into {} (map (fn [[id l]] [(str id) l])) vars)))
          vars (into {} vars)
          all  (into #{} (mapcat (fn [{:keys [id file]}] (engine/font-addresses (get vars id) [(texts/of-file (path/join design file))]))) rows)
          none (remove string? all)
          _    (when (seq none) (throw (ex-info (str "refused: fonts without a file: " (pr-str (vec none))) {})))
          new  (into [] (remove #(fs/existsSync (design/font-file design %))) all)]
    (p/loop [l new]
      (if-let [address (first l)]
        (p/let [bytes (server/asset address (str "the font " address))] (fs/writeFileSync (design/font-file design address) (js/Buffer.from bytes)) (p/recur (rest l)))
        {:fonts (count all) :new (count new)}))))

(defn- unlike "Where two values are different: [path a b], the first ones." [a b way]
  (cond (and (number? a) (number? b)) (when-not (js/Object.is a b) [[way a b]])
        (and (record? a) (record? b) (= a b)) (mapcat (fn [k] (unlike (get a k) (get b k) (conj way k))) (keys a))
        (and (= a b) (or (not (coll? a)) (set? a))) nil
        (and (map? a) (map? b)) (mapcat (fn [k] (unlike (get a k) (get b k) (conj way k))) (into (set (keys a)) (keys b)))
        (and (sequential? a) (sequential? b) (= (count a) (count b))) (mapcat (fn [i x y] (unlike x y (conj way i))) (range) a b)
        :else [[way a b]]))

(defn- comparable
  "Without what JSON does not have (design.cljs): the tokens by their names and values, the sets that are on by their name, and how many data of plugins."
  [data source]
  (let [bare (fn [x] (cond-> x (:plugin-data x) (update :plugin-data (fn [m] (sort (map (comp vec sort vals) (vals m)))))))
        in   (fn [x] (cond-> (bare x) (:objects x) (update :objects update-vals bare))) lib (:tokens-lib data)]
    (cond-> (-> (bare data) (update :pages-index update-vals in) (dissoc :tokens-lib :tokens-status))
      (:components data) (update :components update-vals in)
      ;; what the library itself says that is on is of old versions of Penpot; now the file says it, `:on`
      lib (assoc :tokens (update (ctob/export-dtcg-json lib) "$metadata" dissoc "activeThemes" "activeSets"))
      (:own-tokens-status data) (update :own-tokens-status (fn [s] [(set (ctos/get-active-theme-ids s)) (count (ctos/get-active-set-ids s))]))
      (:tokens-status data) (assoc :on (let [s (:tokens-status data) names (into {} (map (juxt ctob/get-id ctob/get-name)) (some-> source ctob/get-sets))]
                                         [(set (ctos/get-active-theme-ids s)) (into #{} (map names) (ctos/get-active-set-ids s))])))))

(defn same?
  "Whether a file of the folder says the same as the server: every attribute of every layer, component, colour, token and page."
  [{:keys [design file]}]
  (p/let [id (d/parse-uuid file) there (files/read-file id) here (files/plain (design/read-file design id)) all (unlike (comparable (:data there) (:tokens-lib (:data there))) (comparable (:data here) (:tokens-lib (:data here))) [])]
    {:same (empty? all) :revn [(:revn there) (:revn here)] :layers (reduce + (map (comp count :objects) (vals (get-in here [:data :pages-index]))))
     :kinds (frequencies (map (fn [[way]] (pr-str (mapv #(if (uuid? %) '* %) way))) all))
     :first (mapv (fn [[way a b]] {:where (pr-str way) :server (subs (pr-str a) 0 (min 300 (count (pr-str a)))) :folder (subs (pr-str b) 0 (min 300 (count (pr-str b))))}) (take 40 all))}))
