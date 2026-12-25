;; What a job can do in one file. Each is a function [job piece] -> [job what it did].
(ns penpot-cli.pieces
  (:require
   ["node:crypto" :as crypto]
   ["node:fs" :as fs]
   [app.common.files.changes :as ch]
   [app.common.files.helpers :as cfh]
   [app.common.files.tokens :as cfo]
   [app.common.types.tokens-lib :as ctob]
   [app.common.uuid :as uuid]
   [clojure.walk :as walk]
   [cuerdas.core :as str]
   [penpot-cli.copies :as copies]
   [penpot-cli.edit :as edit]
   [penpot-cli.engine :as engine]
   [penpot-cli.files :as files]
   [penpot-cli.guard :as guard]
   [penpot-cli.layers :as layers]
   [penpot-cli.log :as log]
   [penpot-cli.more :as more]
   [penpot-cli.server :as server]
   [penpot-cli.verify :as verify]
   [penpot-cli.work :as work]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

(defn work-accept
  "Takes the library into the file, like Update in the page: all of it, or only the components changed after `since`."
  [w {:keys [file library since]}]
  (p/let [t0 (log/now)
          file (work/look w (uuid/uuid file))
          libs (work/libs-of file w)
          lid (uuid/uuid library)
          library (or (get libs lid) (write/nothing! "\"" (:name file) "\" has no copies of that library"))
          t-read (log/secs t0)
          t1 (log/now)
          before (:data file)
          redo (work/sync-changes file libs library since)
          data (ch/process-changes before redo false)
          right (copies/put-right {:file (assoc file :data data) :libs libs} before data)
          redo (into redo (mapcat :redo) (vals right))
          data (ch/process-changes data (into [] (mapcat :redo) (vals right)) false)
          t-sync (log/secs t1)
          t2 (log/now)
          r (work/settle file before data redo :edits (update-vals right #(select-keys % [:frames :texts])) :boards true)
          ;; a component of the file that has pieces of the library inside changed too: its own copies follow it, as in the page
          [data' redo' _] (work/follow file before (:data r) (:redo r))
          [data' redo'] (if (= lid (cfo/get-effective-tokens-source before)) (work/with-values-of file w data' redo') [data' redo'])]
    [(-> (work/put-in w file data' redo' (into {} (map :asked) (vals right)))
         (update :fresh (fnil conj #{}) [(:id file) lid])
         (update :after (fnil conj []) #(server/rpc "update-file-library-sync-status" {:file-id (:id file) :library-id lid})))
     {:gaps-and-order (reduce + (map (comp count :redo) (vals right))) :read t-read :sync t-sync :layout (log/secs t2) :library (:name library)
      :changes {:sync (count redo) :all (count redo')} :pages (:pages r)}]))

(defn- odd-copies
  "The copies that have something of their own that nobody declared."
  [f libs tokens]
  (into [] (comp (filter #(= :own (:kind %))) (map :copy-id) (distinct)) (:faults (verify/faults f libs tokens {}))))

(defn work-copies
  "Reset of copies, with or without their content, swap and switch. `resets`: [copy id, or {:id :content [...]}], or `odd` for the ones
  where `check` finds something; `one`: {:id :component :values}, another component or variant in the place of a copy."
  [w {:keys [file resets keep one allow]}]
  (p/let [t0 (log/now)
          f (work/look w (uuid/uuid file))
          libs (work/libs-of f w)
          {:keys [tokens fonts]} (work/tokens-of f w)
          odd? (= resets "odd")
          resets (if odd? (odd-copies f libs tokens) resets)
          _ (when (and (not one) (not odd?) (empty? resets)) (write/nothing! "no copies were given"))
          t-read (log/secs t0)
          t1 (log/now)
          before (:data f)
          ctx {:file f :libs libs :tokens tokens :fonts fonts}
          asked (if one
                  {(work/locate f (uuid/uuid (:id one))) [one]}
                  (group-by #(work/locate f (:id %)) (mapv (fn [r] (if (map? r) {:id (uuid/uuid (:id r)) :content (:content r) :keep? keep} {:id (uuid/uuid r) :keep? keep})) resets)))
          states (into {} (map (fn [[p rows]]
                                 [p (reduce (fn [st row]
                                              (if one
                                                (let [id (uuid/uuid (:id one)) values (when (:values one) (into {} (map (fn [[k v]] [(name k) v])) (:values one)))]
                                                  (if (:component one) (copies/swap-named ctx st id (:component one) values) (copies/switch ctx st id values)))
                                                (copies/copy! ctx st row)))
                                            (copies/start p (get-in before [:pages-index p :objects])) rows)]))
                       asked)
          redo (into [] (mapcat :redo) (vals states))
          t-change (log/secs t1)
          t2 (log/now)
          r (work/settle f before (ch/process-changes before redo false) redo :edits states :boards true)
          [data redo comps] (work/follow f before (:data r) (:redo r))
          t-layout (log/secs t2)
          odd (into (into [] (mapcat :lost) (vals states)) (mapcat (fn [st] (mapcat (fn [{:keys [id name problems]}] (clojure.core/keep (fn [w] (when-not (and (map? w) (every? #(some #{(str "content:" %)} allow) (:gone w))) {:kind :content :id id :name name :what (if (map? w) (:what w) w) :file (:name f)})) problems)) (:copies st)))) (vals states))
          _ (when (and (seq odd) (not (some #{"content"} allow)))
              (throw (ex-info (str (count odd) " things of the content would not be as before") {:state "NOTHING WRITTEN" :problems odd})))]
    [(cond-> (work/put-in w f data redo (into {} (map :asked) (vals states)))
       true (update :declared #(merge-with into % (into {} (mapcat :declared) (vals states)))))
     {:read t-read :change t-change :layout t-layout :copies (reduce + (map (comp count :copies) (vals states))) :changes (count redo) :pages (:pages r) :components (count comps)}]))

;; Penpot's import loses which themes and token sets are on; without them a token cannot be applied (its value is unknown).
(defn work-themes [w {:keys [file themes sets]}]
  (p/let [f (work/look w (uuid/uuid file))
          sid (cfo/get-effective-tokens-source (:data f))
          source (if (= sid (:id f)) f (work/look w sid))]
    (let [lib (or (cfo/get-tokens-lib (:data source)) (throw (ex-info (str "refused: \"" (:name f) "\" has no tokens") {})))
          theme-ids (into #{} (map #(or (some-> (ctob/get-theme-by-path lib %) ctob/get-id) (throw (ex-info (str "refused: no theme " %) {})))) themes)
          by-name (into {} (map (juxt ctob/get-name ctob/get-id)) (ctob/get-sets lib))
          sets (or (seq sets) (into #{} (mapcat #(:sets (ctob/get-theme-by-path lib %))) themes))
          set-ids (into #{} (map #(or (by-name %) (throw (ex-info (str "no set " %) {})))) sets)
          change [{:type :set-tokens-status :theme-ids theme-ids :set-ids set-ids}]
          was (cfo/get-tokens-status (:data f))
          layers (count (mapcat #(keys (:objects %)) (vals (get-in f [:data :pages-index]))))]
      [(work/put-in w f (ch/process-changes (:data f) change false) change nil) {:before (pr-str was) :themes (count theme-ids) :sets (count set-ids) :layers layers}])))

(def ^:private edit-keys #{:id :text :hidden :width :height :layout :tokens :drop-tokens})

(defn- valid-edits!
  "Says no to what was not compared with the page, instead of guessing."
  [file edits]
  (let [no (fn [e why] (throw (ex-info (str "refused: " why " (layer " (:id e) "); nothing written") {})))]
    (when (empty? edits) (throw (ex-info "refused: no changes given" {})))
    (when-not (apply distinct? (map :id edits)) (throw (ex-info "refused: the same layer twice, put its changes together" {})))
    (doseq [{:keys [id text hidden width height] :as e} edits]
      (let [shape (get-in file [:data :pages-index (work/locate file id) :objects id])
            odd   (remove edit-keys (keys e))]
        (when (seq odd) (no e (str "not supported: " (apply str (interpose ", " (map name odd))))))
        (when (= 1 (count e)) (no e "no change given"))
        (when (and (some? text) (not (and (string? text) (seq text)))) (no e "the text must have letters"))
        (when (and (some? text) (not (cfh/text-shape? shape))) (no e (str "text on a layer that is not a text: " (:name shape))))
        (when (and (some? text) (< 1 (count (distinct (map #(dissoc % :text :children :key) (filter :text (tree-seq :children :children (:content shape))))))))
          (no e "a text with several styles: write it in the page"))
        (when-not (contains? #{nil true false} hidden) (no e "hidden is true or false"))
        (when (and (or width height (contains? (set (mapcat identity (vals (:tokens e)))) "width") (contains? (set (mapcat identity (vals (:tokens e)))) "height"))
                   (not (contains? #{:frame :rect} (:type shape))))
          (no e (str "size of a " (name (:type shape)) ": only boards and rectangles")))
        (when-not (and (or (nil? width) (and (number? width) (pos? width))) (or (nil? height) (and (number? height) (pos? height)))) (no e "sizes are numbers over 0"))
        (when (and (or width height) (not (zero? (or (:rotation shape) 0)))) (no e "size of a turned layer"))
        (when-let [bad (seq (remove edit/layout-keys (keys (:layout e))))] (no e (str "layout not supported: " (apply str (interpose ", " (map name bad))))))))))

(defn- asked-kinds
  "What each change asked by hand may do in its layer."
  [edits]
  (into {} (map (fn [{:keys [id text hidden width height layout tokens drop-tokens]}]
                  [id (cond-> #{} text (conj :texts) (some? hidden) (conj :hidden) (or width height layout tokens drop-tokens) (into [:tokens :sizes :outside]))]))
        edits))

(defn- to-libraries
  "What \"update main\" changes in another file, its library; `reach` takes it from there to every file that uses it."
  [w foreign]
  (p/loop [w w todo (seq foreign)]
    (if-let [[lid redo] (first todo)]
      (p/let [lib (work/look w lid) before (:data lib)
              r (work/settle lib before (ch/process-changes before redo false) redo)
              [data redo comps] (work/follow lib before (:data r) (:redo r))
              asked (into {} (map (fn [c] [(or (:id c) (:parent-id c)) (disj guard/kinds :outside :sizes)])) redo)
              ]
        (p/recur (work/put-in w lib data redo asked) (next todo)))
      w)))

(defn work-edit
  "Changes layers of one file; if they are in components, takes the change to their copies in it."
  [w {:keys [file edits]}]
  (p/let [t0 (log/now)
          f (work/look w (uuid/uuid file))
          t-read (log/secs t0)
          t1 (log/now)
          before (:data f)
          edits (mapv #(-> % (update :id uuid/uuid)) edits)
          _ (valid-edits! f edits)
          asked (work/edit-pages f edits w)
          redo (into [] (mapcat :redo) (vals asked))
          r (work/settle f before (ch/process-changes before redo false) redo :edits asked)
          [data redo comps] (work/follow f before (:data r) (:redo r))
          w (-> (work/put-in w f data redo (asked-kinds edits)) (update :declared #(merge-with into % (into {} (map (juxt :id layers/declared-by)) edits))))]
    [w {:read t-read :edit (log/secs t1) :components (count comps) :changes (count redo) :pages (:pages r) :edits edits}]))

(def ^:private kinds-of-picture {"png" "image/png" "jpg" "image/jpeg" "jpeg" "image/jpeg" "webp" "image/webp" "gif" "image/gif"})

(defonce ^:private sent (atom {}))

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
          (p/let [m (server/upload "upload-file-media-object" form (str "the picture " where)) m (select-keys m [:id :name :width :height :mtype])]
            (swap! sent assoc key m) m)))))

(defn- with-pictures
  "`{\"image\": \"C:/a picture.png\"}` in the fills of the operations is sent to the server and written as Penpot does. A dry run sends nothing."
  [file-id ops dry]
  (let [asked (into #{} (comp (filter map?) (keep :image) (filter string?)) (tree-seq coll? seq ops))]
    (if (empty? asked) (p/resolved ops)
      (p/let [there (p/all (mapv (fn [where] (p/let [m (if dry (do (when-not (fs/existsSync where) (throw (ex-info (str "refused: no picture " where) {}))) {:id (uuid/next) :name "picture" :width 1 :height 1 :mtype "image/png"})
                                                             (send-picture! file-id where))] [where m])) asked))
              there (into {} there)]
        (walk/postwalk (fn [v] (if (and (map? v) (string? (:image v)))
                                 (-> (dissoc v :image :keepAspectRatio) (assoc :fillImage (assoc (get there (:image v)) :keep-aspect-ratio (not (false? (:keepAspectRatio v))))) (update :fillOpacity #(or % 1)))
                                 v)) ops)))))

(defn work-ops
  "The operations of layers.cljs, one after the other. A change in a main goes to its copies in the file before the next operation."
  [w {:keys [file ops dry]}]
  (p/let [t0 (log/now)
          f (work/look w (uuid/uuid file))
          ops (with-pictures (:id f) ops dry)
          _ (when (empty? ops) (throw (ex-info "refused: no operations given" {})))
          libs (when (some #(or (layers/needs-libraries (:op %)) (some :libraryColor (filter map? (:fills %)))) ops)
                 (p/let [l (server/rpc "get-file-libraries" {:file-id (:id f)}) all (p/all (mapv #(work/look w (:id %)) l))] (into {} (map (juxt :id identity)) all)))
          ;; New copies take the values of the tokens of this file; without tokens on, only an operation that asks for one is refused, unless the list makes them itself.
          tokens' (when (some #(or (:tokens %) (= "copy" (:op %))) ops)
                    (if (and (some :tokens ops) (not-any? #(contains? #{"token" "token-set" "theme" "tokens-from"} (:op %)) ops)) (work/tokens-of f w) (work/values-or-none f w)))
          sid (cfo/get-effective-tokens-source (:data f))
          source (if (or (nil? sid) (= sid (:id f))) f (work/look w sid))
          t-read (log/secs t0)
          t1 (log/now)
          before (:data f)
          st (layers/run-ops {:file f :data before :redo [] :libs libs :names (or (:names w) {}) :tokens (:tokens tokens') :fonts (or (:fonts tokens') (edit/known-fonts (cons source (cons f (vals libs))) (get @files/font-variants (:id f)))) :more more/operations
                              :lay (fn [before data redo edits] (work/settle f before data redo :edits edits))
                              :follow (fn [before data redo] (work/follow f before data redo))} ops)
          {:keys [data redo components]} st
          w (-> (work/put-in w f data redo (:asked st)) (assoc :names (:names st)) (update :declared #(merge-with into % (:declared st))))
          w (to-libraries w (:foreign st))]
    [w {:names (update-vals (:names st) str) :operations (count ops) :components (count components) :changes (count redo) :read t-read :edit (log/secs t1) :edits ops}]))

(defn work-mend
  "Lays out again only what `check` finds wrong, page by page. Marks no layer as changed in a copy. Also takes it to the copies if a
  component of the file changed."
  [w {:keys [file pages]}]
  (p/let [f (work/look w (uuid/uuid file))
          before (:data f)
          chosen (into [] (filter #(or (empty? pages) (contains? (set pages) (:name %)))) (vals (:pages-index before)))
          _ (when (empty? chosen) (throw (ex-info "refused: no page with that name" {})))
          _ (engine/load-fonts! (get @files/font-variants (:id f)) (mapcat #(vals (:objects %)) chosen))]
    (let [results (mapv (fn [{:keys [id name objects]}]
                          (loop [objs objects redo [] n 0]
                            (let [c (engine/check-page id objs 0.5) frames (engine/wrong-boards objs c)
                                  texts (engine/stale-texts objs 1)]
                              (if (or (= n 4) (and (empty? frames) (empty? texts)))
                                {:id id :page name :redo redo :rounds n :left (count (filter #(> (:size %) 0.5) (:moved c))) :left-moved (count (:moved c))}
                                (let [[o r] (engine/settle-page id objs frames texts #{})] (recur o (into redo r) (inc n)))))))
                        chosen)
          redo (into [] (mapcat :redo) results)
          data (if (seq redo) (ch/process-changes before redo false) before)]
      (p/let [[data redo comps] (if (seq redo) (work/follow f before data redo) [data redo #{}])
              left (reduce + (map :left results))
              _ (when (pos? left) (write/nothing! left " layers would still be wrong afterwards"))]
        [(work/put-in w f data redo nil)
         {:pages (mapv #(-> % (dissoc :redo :id) (assoc :changes (count (:redo %)))) results) :components (count comps) :ids (into [] (comp (map :id) (distinct) (map str)) redo)}]))))
