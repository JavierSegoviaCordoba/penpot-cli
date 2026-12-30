;; A job in memory: {:first {id file as it was read} :now {id file as the job has it} :redo {id [changes]} :asked {id {layer #{kinds}}}
;; :names {"$x" id} :declared {layer #{attributes}} :after [what is done once it is all saved]}. A command alone is a job of one piece.
(ns penpot-cli.work
  (:require
   ["node:crypto" :as crypto]
   ["node:fs" :as fs]
   [app.common.files.helpers :as cfh]
   [app.common.files.tokens :as cfo]
   [app.common.types.file :as ctf]
   [app.common.uuid :as uuid]
   [clojure.walk :as walk]
   [cuerdas.core :as str]
   [penpot-cli.files :as files]
   [penpot-cli.log :as log]
   [penpot-cli.server :as server]
   [penpot-cli.values :as values]
   [promesa.core :as p]))

(defn look [w id] (or (get-in w [:now id]) (files/read-file id)))

(defn put-in [w {:keys [id] :as file} data redo asked]
  (-> w (update-in [:first id] #(or % file)) (assoc-in [:now id] (assoc file :data data)) (update-in [:redo id] (fnil into []) redo) (update-in [:asked id] #(merge-with into % asked))))

(defn not-there "Only what is not there any more is left out; a server that does not answer is said, never taken for nothing." [e]
  (if (contains? #{403 404} (:status (ex-data e))) nil (throw e)))

(defn libs-of
  "The libraries of a file and the ones that these use, in memory: id -> file."
  [file & [w]]
  (p/loop [todo [file] libs {}]
    (if-let [f (first todo)]
      (p/let [ids (into #{} (comp (mapcat (comp vals :objects)) (keep :component-file) (remove #(or (= % (:id file)) (contains? libs %)))) (vals (get-in f [:data :pages-index])))
              new (p/all (mapv (fn [id] (p/catch (p/do (look w id)) not-there)) ids))
              new (filterv some? new)]
        (p/recur (into (vec (rest todo)) new) (into libs (map (juxt :id identity)) new)))
      libs)))

(defn rules
  "The file of PENPOT_CLI_RULES: what a design chooses screen by screen and is not a fault, when it has no `@own` marks for it."
  []
  (if-let [where (not-empty (.. js/process -env -PENPOT_CLI_RULES))]
    (try (js->clj (js/JSON.parse (fs/readFileSync where "utf8")) :keywordize-keys true) (catch :default e (throw (ex-info (str "refused: " where ": " (ex-message e)) {}))))
    {}))

(defn locate [file id]
  (or (some (fn [[p {:keys [objects]}]] (when (contains? objects id) p)) (get-in file [:data :pages-index]))
      (throw (ex-info (str "no layer " id) {}))))

;; The values of the tokens and the fonts already used: kept while the file that has the tokens does not change.
(defonce token-cache (atom {}))

(defn tokens-of [file & [w]]
  (p/let [sid    (cfo/get-effective-tokens-source (:data file))
          source (if (= sid (:id file)) file (look w sid))
          lib    (cfo/get-tokens-lib (:data source))
          key    [sid (:revn source) (cfo/get-tokens-status (:data file))]
          known  (get @token-cache key)]
    (or (when (identical? lib (:lib known)) known)
        (p/let [_ (when (or (nil? (cfo/get-tokens-status (:data file))) (nil? lib) (empty? (cfo/get-tokens-in-active-sets (cfo/get-tokens-status (:data file)) lib)))
                    (throw (ex-info (str "refused: \"" (:name file) "\" has no active theme, so its tokens have no value (see `themes` in the README)") {:type :no-theme})))
                values (values/token-values file source)]
          (log/log! "tokens" (count values) "source" sid "file" (:id file) (pr-str (take 3 (keys values))) (pr-str (count (cfo/get-tokens-in-active-sets (cfo/get-tokens-status (:data file)) (cfo/get-tokens-lib (:data source))))))
          (let [r {:tokens values :fonts (values/known-fonts [source file] (get @files/font-variants (:id file))) :lib lib}] (reset! token-cache {key r}) r)))))

(defn values-or-none
  "The values of the tokens, or nil when the file has no theme on. Any other fault is said."
  [file & [w]]
  (p/catch (tokens-of file w) (fn [e] (if (= :no-theme (:type (ex-data e))) nil (throw e)))))

(defn uses-tokens? "Without a theme on, the tokens of these files have no value: that is said, never taken for right." [file]
  (boolean (some (fn [{:keys [objects]}] (some #(seq (:applied-tokens %)) (vals objects))) (vals (get-in file [:data :pages-index])))))

(defn pending?
  "Whether `file` has updates of `library` still to accept."
  [file library synced-at]
  (boolean (seq (ctf/used-assets-changed-since (:data file) library synced-at))))

(defn report
  "What a set of changes does to one file, layer by layer."
  [file before after redo asked]
  (let [ids   (into [] (comp (filter #(= :mod-obj (:type %))) (map (juxt :page-id :id)) (distinct)) redo)
        shape (fn [d [p id]] (get-in d [:pages-index p :objects id]))
        r1    (fn [n] (/ (js/Math.round (* 10 n)) 10))
        box   (fn [s] (let [{:keys [x y width height]} (:selrect s)] [(r1 x) (r1 y) (r1 width) (r1 height)]))
        rows  (map (fn [[p id :as k]] (let [a (shape before k) b (shape after k)]
                                        {:page (get-in before [:pages-index p :name]) :id (str id) :name (:name a) :a a :b b :from (box a) :to (box b)})) ids)
        ;; every layer that is only on one side, also the ones that come or go inside another
        only  (fn [x y] (reduce + (map (fn [[p {:keys [objects]}]] (let [o (get-in y [:pages-index p :objects])] (if (identical? o objects) 0 (count (remove #(contains? o %) (keys objects)))))) (:pages-index x))))
        rows  (filter #(and (:a %) (:b %)) rows)
        far?  (fn [i j {:keys [from to]}] (or (> (abs (- (nth from i) (nth to i))) 0.6) (> (abs (- (nth from j) (nth to j))) 0.6)))
        text  (fn [s] (when (cfh/text-shape? s) (apply str (keep :text (tree-seq :children :children (:content s))))))]
    {:file (:name file) :asked (count asked) :new (only after before) :gone (only before after)
     :resized (into [] (comp (filter #(far? 2 3 %)) (map #(select-keys % [:page :id :name :from :to])) (take 60)) rows)
     :resized-count (count (filter #(far? 2 3 %) rows))
     :only-moved (count (filter #(and (not (far? 2 3 %)) (far? 0 1 %)) rows))
     :moved (into [] (comp (filter #(and (not (far? 2 3 %)) (far? 0 1 %))) (map #(select-keys % [:page :id :name :from :to])) (take 60)) rows)
     :texts (into [] (comp (filter #(not= (text (:a %)) (text (:b %)))) (map #(hash-map :name (:name %) :from (text (:a %)) :to (text (:b %)))) (take 60)) rows)
     :hidden (into [] (comp (filter #(not= (boolean (:hidden (:a %))) (boolean (:hidden (:b %))))) (map #(hash-map :name (:name %) :hidden (boolean (:hidden (:b %))))) (take 60)) rows)
     :tokens (into [] (comp (filter #(not= (:applied-tokens (:a %)) (:applied-tokens (:b %))))
                            (map (fn [{:keys [name id a b]}]
                                   (let [x (:applied-tokens a) y (:applied-tokens b)]
                                     {:name name :id id :lost (into {} (remove #(contains? y (key %))) x) :new (into {} (remove #(= (val %) (get x (key %)))) y)})))
                            (take 60)) rows)}))

(def ^:private kinds-of-picture {"png" "image/png" "jpg" "image/jpeg" "jpeg" "image/jpeg" "webp" "image/webp" "gif" "image/gif"})

(defonce sent (atom {})) ;; [file, what the picture has inside] -> the picture on the server: a second try does not send it again

(defn- send-picture!
  "`dwm/process-blobs`, as `uploadMediaData` of the plugins. A picture that no layer uses is taken away by Penpot itself."
  [file-id where]
  (let [ext (str/lower (or (second (re-find #"\.([A-Za-z]+)$" where)) "")) mtype (or (get kinds-of-picture ext) (throw (ex-info (str "refused: a picture is png, jpg, webp or gif: " where) {})))
        bytes (try (fs/readFileSync where) (catch :default _ (throw (ex-info (str "refused: no picture " where) {}))))
        key [file-id (-> (crypto/createHash "sha256") (.update bytes) (.digest "hex"))]
        form (js/FormData.)]
    (if-let [done (get @sent key)] (p/resolved done)
      (do (.append form "file-id" (str file-id)) (.append form "is-local" "false")
          (.append form "name" (str/replace (last (str/split where #"[\\/]")) #"\.[^.]*$" ""))
          (.append form "content" (js/Blob. #js [bytes] #js {:type mtype}) (last (str/split where #"[\\/]")))
          (p/let [there (server/upload "upload-file-media-object" form (str "the picture " where))]
            (let [m (select-keys there [:id :name :width :height :mtype])] (swap! sent assoc key m) m))))))

(defn with-pictures
  "`{\"image\": \"C:/a picture.png\"}` in the fills of the operations is sent to the server and written as Penpot does. A dry run sends nothing."
  [file-id ops dry]
  (let [asked (into #{} (comp (filter map?) (keep :image) (filter string?)) (tree-seq coll? seq ops))]
    (if (empty? asked) (p/resolved ops)
      (p/let [there (p/all (mapv (fn [where] (p/let [m (if dry (do (when-not (fs/existsSync where) (throw (ex-info (str "refused: no picture " where) {}))) {:id (uuid/next) :name "picture" :width 1 :height 1 :mtype "image/png"})
                                                             (send-picture! file-id where))] [where m])) asked))
              there (into {} there)]
        (walk/postwalk (fn [v] (if (and (map? v) (string? (:image v)))
                                 (-> (dissoc v :image :keepAspectRatio) (assoc :fillImage (assoc (get there (:image v)) :id (str (:id (get there (:image v)))) :keepAspectRatio (not (false? (:keepAspectRatio v))))) (update :fillOpacity #(or % 1)))
                                 v)) ops)))))
