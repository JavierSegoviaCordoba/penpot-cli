;; A design that was downloaded before, read instead of a server: a folder with `files.json`, [{"id", "name", "file"}], one JSON for each file, that is
;; the answer of `get-file` to `Accept: application/json`, `images/` and `fonts/`. Nothing here goes out.
;;
;; That JSON has the names of the attributes in another form and does not say the types of the values, so they are given back with Penpot's own decoders, the
;; ones with which it reads a .penpot file. What JSON loses and nothing gives back: the ids and dates of the tokens and their sets (see
;; `status-of`), the order of the ones of different groups in a set, and the namespace of the data of plugins (`shared/my-data` is only `myData` there). Nothing that is read here depends on them.
(ns penpot-cli.design
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [app.common.json :as json]
   [app.common.schema :as sm]
   [app.common.time :as ct]
   [app.common.types.color :as ctc]
   [app.common.types.component :as ctk]
   [app.common.types.page :as ctp]
   [app.common.types.shape :as cts]
   [app.common.types.tokens-lib :as ctob]
   [app.common.types.tokens-status :as ctos]
   [app.common.types.typography :as cty]
   [app.common.uuid :as uuid]
   [cuerdas.core :as str]
   [penpot-cli.log :as log]))

(defn- no [& xs] (throw (ex-info (str "refused: " (apply str xs)) {})))

;; --- the types

(defn- kebab-key [k] (if (re-matches uuid/regex k) k (json/read-kebab-key k)))
(defn- plain [x] (json/->clj x :key-fn kebab-key))
(defn- decoder [schema] (sm/lazy-decoder schema sm/json-transformer))
(def ^:private as-shape (decoder cts/schema:shape))
(def ^:private as-page (decoder ctp/schema:page))
(def ^:private as-component (decoder ctk/schema:component))
(def ^:private as-color (decoder ctc/schema:library-color))
(def ^:private as-typography (decoder cty/schema:typography))

(defn- by-id "An object of JSON whose keys are ids." [^js o f]
  (when o (persistent! (reduce (fn [m k] (assoc! m (uuid/uuid k) (f (unchecked-get o k)))) (transient {}) (js/Object.keys o)))))
(defn- without [^js o & ks] (let [o (js/Object.assign #js {} o)] (doseq [k ks] (js-delete o k)) o))

(defn- plugin-data "Its names stay as they are in JSON: how they were written cannot be known from them." [^js o]
  (into {} (map (fn [k] [(keyword k) (into {} (js->clj (unchecked-get o k)))])) (js/Object.keys o)))
(defn- with-objects "Something with layers inside." [^js o as]
  (cond-> (as (plain (without o "objects" "pluginData")))
    (.-objects o) (assoc :objects (by-id (.-objects o) (fn [s] (cond-> (as-shape (plain (without s "pluginData" "appliedTokens")))
                                                                 (.-appliedTokens ^js s) (assoc :applied-tokens (plain (.-appliedTokens ^js s)))
                                                                 (.-pluginData ^js s) (assoc :plugin-data (plugin-data (.-pluginData ^js s)))))))
    (.-pluginData o) (assoc :plugin-data (plugin-data (.-pluginData o)))))

;; A set of tokens has no id in JSON, only its name. The same name always gives the same one here, in every file.
(defn- set-id [name]
  (let [hex (.toString (reduce (fn [h i] (mod (+ (* 31 h) (.charCodeAt name i)) 0xfffffffffff)) 7 (range (count name))) 16)]
    (uuid/uuid (str "00000000-0000-8000-8000-" (.padStart hex 12 "0")))))
(defn- tokens-of [^js o]
  (when (seq (js/Object.keys o))
    (let [lib (ctob/read-multi-set-dtcg o) lib' (reduce (fn [l s] (ctob/add-set l (ctob/reid s (set-id (ctob/get-name s))))) (ctob/make-tokens-lib) (ctob/get-sets lib))]
      (reduce ctob/add-theme lib' (remove #(str/starts-with? (:name %) "__PENPOT__") (ctob/get-themes lib))))))

(defn- status-of
  "Which themes and sets are on. The themes keep their id; the ids of the sets are of nobody any more, so they are the sets of those themes, that is what
  Penpot puts there when a theme is turned on. With another number of them, somebody turned one on by hand and nobody can say which."
  [name status lib]
  (let [themes (into #{} (map uuid/uuid) (:active-theme-ids status))
        found  (filterv #(themes (ctob/get-id %)) (ctob/get-themes lib))
        sets   (into #{} (mapcat :sets) found)]
    (when (or (not= (count found) (count themes)) (not= (count sets) (count (:active-set-ids status))))
      (no "\"" name "\" has sets of tokens turned on one by one, and JSON does not say which ones: turn on a theme that has them"))
    (ctos/make-tokens-status :active-theme-ids themes :active-set-ids (into #{} (map set-id) sets))))

(defn- file-of [text]
  (let [^js o (js/JSON.parse text) ^js data (.-data o) head (plain (without o "data"))]
    (when-not (and (.-id o) data) (no "it is not the answer of `get-file` in JSON"))
    (-> head
        (update :id uuid/uuid) (update :project-id #(some-> % uuid/uuid)) (update :team-id #(some-> % uuid/uuid))
        (update :created-at #(some-> % ct/inst)) (update :modified-at #(some-> % ct/inst))
        (update :features #(into #{} %)) (update :migrations #(into (sorted-set) %))
        (assoc :data (cond-> {:id (uuid/uuid (.-id data)) :pages (mapv uuid/uuid (.-pages data)) :pages-index (by-id (.-pagesIndex data) #(with-objects % as-page))}
                       (.-options data) (assoc :options (plain (.-options data)))
                       (.-components data) (assoc :components (by-id (.-components data) #(with-objects % as-component)))
                       (.-colors data) (assoc :colors (by-id (.-colors data) (comp as-color plain)))
                       (.-typographies data) (assoc :typographies (by-id (.-typographies data) (comp as-typography plain)))
                       (.-pluginData data) (assoc :plugin-data (plugin-data (.-pluginData data)))
                       (.-tokensSource data) (assoc :tokens-source (uuid/uuid (.-tokensSource data)))
                       (.-tokensLib data) (assoc :tokens-lib (tokens-of (.-tokensLib data)))
                       (.-tokensStatus data) (assoc :tokens-status (plain (.-tokensStatus data)))
                       (.-ownTokensStatus data) (assoc :own-tokens-status (plain (.-ownTokensStatus data))))))))

;; --- the folder

(def folder "The one of this program, when it works with a folder and not with a server." (not-empty (.. js/process -env -PENPOT_CLI_DESIGN)))

(defn listed "The files of a folder: [{:id :name :file}]." [folder]
  (let [where (path/join folder "files.json")]
    (when-not (fs/existsSync where) (no "there is no " where))
    (mapv #(update % :id uuid/uuid) (js->clj (js/JSON.parse (fs/readFileSync where "utf8")) :keywordize-keys true))))

;; A big file takes hundreds of MB of memory: only the last ones are kept. A design is looked at file by file, and with each one go its library and the one of its tokens.
(def most-known 3)
(defonce ^:private known (atom [])) ;; [{:where path :at when it was written :file}], the last one used at the end
(defn- keep! [{:keys [where] :as one}] (swap! known (fn [l] (vec (take-last most-known (conj (filterv #(not= where (:where %)) l) one))))) (:file one))
(defn- parsed "A file as its JSON says it; it is read again when it is written again." [where]
  (let [at (.-mtimeMs (fs/statSync where)) one (first (filter #(= [where at] ((juxt :where :at) %)) @known))]
    (if one (keep! one)
        (let [t (log/now) file (try (file-of (fs/readFileSync where "utf8")) (catch :default e (throw (ex-info (str "refused: " where " cannot be read: " (ex-message e)) {} e))))]
          (log/log! "read" where (log/secs t)) (keep! {:where where :at at :file file})))))
(defn forget! [] (reset! known []))
(defn in-memory "The paths of the files that are kept." [] (mapv :where @known))

(defn- row [folder id] (first (filter #(= id (:id %)) (listed folder))))
(defn stamp "It is another one when any file of the folder is written again." [folder]
  (mapv (fn [{:keys [file]}] (.-mtimeMs (fs/statSync (path/join folder file)))) (listed folder)))
(defn weigh "How big a file and its libraries are here, in bytes, without reading them." [folder id]
  (let [{:keys [file libraries]} (row folder id) all (cons file (keep #(:file (row folder (uuid/uuid %))) libraries))]
    (reduce + (map #(.-size (fs/statSync (path/join folder %))) all))))
(defn read-file "A file of the folder, or nil." [folder id]
  (when-let [{:keys [file]} (row folder id)]
    (let [{:keys [data] :as f} (parsed (path/join folder file)) status (:tokens-status data)
          ;; what was on in its own tokens, that wait while it uses the ones of a library
          f (cond-> f (:own-tokens-status data) (update-in [:data :own-tokens-status] #(if (:tokens-lib data) (status-of (:name f) % (:tokens-lib data)) (ctos/make-tokens-status))))]
      (if-not status f
        (let [source (:tokens-source data id) lib (if (= source id) (:tokens-lib data) (some->> (row folder source) :file (path/join folder) parsed :data :tokens-lib))]
          (assoc-in f [:data :tokens-status]
                    (cond (instance? ctos/TokensStatus status) status
                          lib (status-of (:name f) status lib)
                          (seq (:active-theme-ids status)) (no "the tokens of \"" (:name f) "\" are in another file, " source ", that is not in the folder")
                          :else (ctos/make-tokens-status))))))))

(defn uses "The files of other ids that a file names: components, colours, typographies and tokens." [{:keys [id data]}]
  (let [out (volatile! (transient #{})) add (fn [v] (when (and v (not= v id)) (vswap! out conj! v)))
        node (fn node [m] (add (:fill-color-ref-file m)) (add (:stroke-color-ref-file m)) (add (:typography-ref-file m)) (run! node (:fills m)) (run! node (:children m)))]
    (add (:tokens-source data))
    (doseq [{:keys [objects]} (vals (:pages-index data)) s (vals objects)]
      (add (:component-file s)) (run! node (:fills s)) (run! node (:strokes s)) (when (map? (:content s)) (node (:content s)))
      (doseq [x (:shadow s)] (add (get-in x [:color :ref-file]))))
    (persistent! @out)))

(defn- libraries
  "What `get-file-libraries` answers, as if each file had taken all that its libraries have new: only the server knows when it did it. The libraries are
  `libraries` of files.json when it is there; if not, the ones that the file uses, and what those use."
  [folder id]
  (let [said (:libraries (row folder id)) head (fn [f] (-> (dissoc f :data) (assoc :synced-at (ct/now))))
        own  (if said (into #{} (map uuid/uuid) said) (uses (read-file folder id)))]
    (loop [todo (map #(vector % false) own) seen {}]
      (if-let [[lib indirect?] (first todo)]
        (if (or (= lib id) (contains? seen lib)) (recur (next todo) seen)
            (let [f (read-file folder lib)] (recur (concat (next todo) (when f (map #(vector % true) (uses f)))) (assoc seen lib (when f (assoc (head f) :is-indirect indirect?))))))
        (filterv some? (vals seen))))))

(defn- variants [folder id]
  (let [where (path/join folder "fonts" "variants.json")]
    (when (fs/existsSync where)
      (mapv (fn [v] (reduce (fn [v k] (cond-> v (get v k) (update k uuid/uuid))) v [:id :font-id :team-id :ttf-file-id :otf-file-id :woff1-file-id :woff2-file-id]))
            (plain (unchecked-get (js/JSON.parse (fs/readFileSync where "utf8")) (str id)))))))

(defn answer "What the server would answer to a question that only reads." [cmd {:keys [id file-id]}]
  (case cmd
    "get-file" (or (read-file folder id) (throw (ex-info (str "get-file 404 " id " is not in the folder of the design") {})))
    "get-file-libraries" (libraries folder file-id)
    "get-font-variants" (vec (variants folder file-id))
    (no "this needs the server, and with --design nothing is asked to it (" cmd ")")))

;; --- images and fonts

(defn font-file "Where the font of an address of the server is kept in the folder: /fonts/a.ttf -> fonts/a.ttf." [folder address]
  (path/join folder "fonts" (-> address (str/replace #"^/(fonts|internal/gfonts/font)/" "") (str/replace #"[^A-Za-z0-9._-]+" "-") (str/replace #"^-+" ""))))
(defn- image-file [folder id]
  (let [dir (path/join folder "images")]
    (when (fs/existsSync dir) (some->> (first (filter #(= (str id) (.-name (path/parse %))) (fs/readdirSync dir))) (path/join dir)))))

(defn asset "The bytes of an address of the server, or nil." [address]
  (let [image (second (re-find #"^/assets/by-file-media-id/([0-9a-f-]+)" address)) where (if image (image-file folder image) (font-file folder address))]
    (if (and where (fs/existsSync where)) (let [b (fs/readFileSync where)] (.slice (.-buffer b) (.-byteOffset b) (+ (.-byteOffset b) (.-byteLength b))))
        (no (if image (str "the image " image " is not in the folder `images`") (str "the font " (path/basename where) " is not in the folder `fonts`: `penpot-cli fonts` brings it"))))))
