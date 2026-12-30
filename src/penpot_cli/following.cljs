;; What the components say of the layers of the file that is open, and the layers that do not follow them put right again.
(ns penpot-cli.following
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.files.tokens :as cfo]
   [app.common.uuid :as uuid]
   [app.common.types.path :as path]
   [app.main.data.workspace.transforms :as dwt]
   [app.common.geom.point :as gpt]
   [app.main.data.workspace.shapes :as dwsh]
   [app.main.store :as st]
   [cuerdas.core :as str]
   [promesa.core :as p]
   [penpot-cli.fixes :as fixes]
   [penpot-cli.opened :refer [say data-now goto! file-id page-with all-files the-task]]
   [penpot-cli.page :as page]
   [penpot-cli.seen :as seen]
   [penpot-cli.values :as values]
   [penpot-cli.verify :as verify]))

(defn faults
  "The state of the file against its components, for `verify`."
  [f data declared rules]
  (p/let [libs (assoc (all-files) (:id f) (assoc f :data data)) sid (cfo/get-effective-tokens-source data) source (get libs sid)
          on? (and source (cfo/get-tokens-lib (:data source)) (cfo/get-tokens-status data)) tokens (when on? (values/token-values (assoc f :data data) source))]
    (assoc (verify/faults (assoc f :data data) libs tokens declared rules) :no-theme (nil? tokens))))

(defn- as-asked "A layer with the styles and tokens of `wants`; the size is for the page." [s {:keys [own tokens]}]
  (cond-> (reduce-kv (fn [s k v] (if (nil? v) (dissoc s k) (assoc s k v))) s (dissoc own :width :height :drawing))
    (:drawing own) (update :content path/move-content (let [[x y] (:drawing own)] (gpt/point (- x) (- y)))) ; its drawing goes back into its box
    (seq tokens) (update :applied-tokens (fn [now] (reduce-kv (fn [m k v] (if v (assoc m k v) (dissoc m k))) (or now {}) tokens)))))

(defn follow! []
  (p/let [found (faults (:file @the-task) (data-now) {} (:rules @the-task))
          token? (fn [attr] (str/starts-with? (name attr) "token-"))
          odd   (filter #(and (= :own (:kind %)) (or (:take %) (token? (:attr %)))) (:faults found))
          wants (reduce (fn [m {:keys [id attr want] own :take}]
                          (cond-> m own (update-in [(uuid/uuid id) :own] merge own) (token? attr) (assoc-in [(uuid/uuid id) :tokens (keyword (subs (name attr) 6))] want))) {} odd)]
    (doseq [{:keys [page name attr what] own :take} odd :when (or (:width own) (:height own))] (say "follow size:" page ">" name (clojure.core/name attr) what))
    (p/loop [l (seq (group-by page-with (keys wants)))]
      (when-let [[page-id ids] (first l)]
        (p/do (goto! page-id)
              (st/emit! (dwsh/update-shapes ids (fn [s] (as-asked s (get wants (:id s)))) {:ignore-touched true}))
              (page/settle!)
              (doseq [id ids k [:width :height] :let [v (get-in wants [id :own k])] :when v] (st/emit! (dwt/update-dimensions [id] k v {:ignore-touched true})))
              (page/settle!)
              (p/recur (next l)))))
    (update-vals wants (fn [_] #{:tokens}))))

(defn redraw!
  "The drawings of copies that are painted away from their box go back into it: the ones inside of `ids`, or all of the file."
  [ids]
  (p/let [found (faults (:file @the-task) (data-now) {} (:rules @the-task))
          inside? (fn [id page-id] (or (empty? ids) (some (set ids) (cons id (cfh/get-parent-ids (get-in (data-now) [:pages-index page-id :objects]) id)))))
          off (into {} (keep (fn [{:keys [attr id take]}] (let [id (uuid/uuid id)] (when (and (= :drawing attr) (inside? id (page-with id))) [id {:own take}])))) (:faults found))]
    (say "redraw" (count off))
    (p/loop [l (seq (group-by page-with (keys off)))]
      (when-let [[page-id ids] (first l)]
        (p/do (goto! page-id)
              (st/emit! (dwsh/update-shapes ids (fn [s] (as-asked s (get off (:id s)))) {:ignore-touched true}))
              (page/settle!)
              (p/recur (next l)))))))

;; A swap and an update make a drawing again and give it the size of its place, but its lines keep the thickness that they have in the component of the drawing.
(defn- thin [w s] (assoc-in s [:strokes 0 :stroke-width] w))
(defn- thin-lines! [ids]
  (p/loop [l (seq (group-by page-with ids))]
    (when-let [[page-id ids] (first l)]
      (let [libs (all-files) page (get-in (data-now) [:pages-index page-id])
            off  (into {} (map (juxt (comp :id :shape) :to)) (fixes/lines (get libs (file-id)) libs page (map (:objects page) ids)))]
        (p/do (when (seq off)
                (p/do (say "lines" (count off)) (goto! page-id)
                      (st/emit! (dwsh/update-shapes (vec (keys off)) (fn [s] (thin (get off (:id s)) s))))
                      (page/settle!)))
              (p/recur (next l)))))))

(defn thin-inside! "The lines of the drawings inside of a layer." [id]
  (thin-lines! (cfh/get-children-ids (:objects (get-in (data-now) [:pages-index (page-with id)])) id)))

(defn thin-new! "The lines of the drawings that were not in `before`." [before]
  (thin-lines! (for [[page-id page] (:pages-index (data-now)) :let [old (get-in before [:pages-index page-id :objects])] id (keys (:objects page)) :when (not (contains? old id))] id)))

;; The update takes a piece that was swapped as a copy on its own: what the copy never said about its place (that it is hidden, that it fills it, its
;; size, its name) comes from the component of the piece, and not from the layer whose place it has. So an icon that nobody sees is seen again.
(defn in-their-place!
  "The swapped pieces that the update took out of their place have again what the layer of that place says."
  [before]
  (let [wants (seen/out-of-place before (get (all-files) (file-id)) (all-files))]
    (say "in their place" (count wants))
    (p/loop [l (seq (group-by #(:page (get wants %)) (keys wants)))]
      (when-let [[page-id ids] (first l)]
        (p/do (goto! page-id)
              (st/emit! (dwsh/update-shapes ids (fn [s] (let [{:keys [own tokens]} (get wants (:id s))] (seen/with-place-tokens (reduce-kv (fn [s k v] (if (nil? v) (dissoc s k) (assoc s k v))) s own) tokens))) {:ignore-touched true}))
              (page/settle!)
              (doseq [id ids [k v] (:size (get wants id))] (st/emit! (dwt/update-dimensions [id] k v {:ignore-touched true})))
              (page/settle!)
              (p/recur (next l)))))))
