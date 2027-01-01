;; What is asked of a copy or of a layer with the calls of the panels of the page: its layout, its tokens, its links, and to be again as its component.
(ns penpot-cli.copies
  (:require
   [app.common.files.changes-builder :as pcb]
   [app.common.files.helpers :as cfh]
   [app.common.files.tokens :as cfo]
   [app.common.types.component :as ctk]
   [app.common.types.shape.layout :as ctl]
   [app.main.data.changes :as dch]
   [app.main.data.helpers :as dsh]
   [app.main.data.workspace.libraries :as dwl]
   [app.main.data.workspace.shape-layout :as dwsl]
   [app.main.data.workspace.tokens.application :as dwta]
   [app.main.data.workspace.transforms :as dwt]
   [app.main.store :as st]
   [app.plugins.shape :as shape]
   [app.plugins.tokens :as tokens]
   [cuerdas.core :as str]
   [potok.v2.core :as ptk]
   [promesa.core :as p]
   [penpot-cli.asked :as asked]
   [penpot-cli.opened :refer [no data-now goto! file-id me id-of page-with layer]]
   [penpot-cli.page :as page]))

(defn keywords [m] (into {} (map (fn [[k v]] [k (cond (string? v) (keyword v) (map? v) (keywords v) :else v)])) m))

(defn layout! [id values]
  (let [id (id-of id) values (keywords (update-keys values asked/kebab)) item? #(str/starts-with? (name (key %)) "layout-item") item (into {} (filter item?) values) own (into {} (remove item?) values)]
    (when-let [odd (seq (remove #(str/starts-with? (name %) "layout") (keys values)))] (no "layout not supported: " (str/join ", " (map name odd))))
    (when (seq own) (st/emit! (dwsl/update-layout [id] own)))
    (when (seq item) (st/emit! (dwsl/update-layout-child [id] item)))))

;; `resize` of the plugins writes both sides, so a board whose height is the one of what it has inside had it fixed, and lost its token, when only its width
;; was asked: what grew later came out of it, and nothing said it.
(defn resize! "Only the sides of `size`, {:width :height}. A side that hugs what is inside, or fills its place, is fixed first, or the layout would put it back." [id size]
  (let [objects (:objects (get-in (data-now) [:pages-index (page-with id)])) s (get objects id)
        fixed   (when (or (ctl/any-layout? s) (ctl/any-layout-immediate-child? objects s))
                  (into {} (comp (map {:width :layout-item-h-sizing :height :layout-item-v-sizing}) (remove #(= :fix (get s %))) (map (fn [sizing] [sizing :fix]))) (keys size)))]
    (when (seq fixed) (st/emit! (dwsl/update-layout #{id} fixed)))
    (doseq [side [:width :height] :when (get size side)] (st/emit! (dwt/update-dimensions [id] side (get size side))))))

;; Penpot gives a cell to what comes into a grid only when somebody says which, and the rest wait without a place until something else changes there.
(defn assign-cells! "Every piece of the grid `id` has a cell, the new ones the first that are free; nothing if it is not a grid or they all have one." [id]
  (let [page-id (page-with id) {:keys [objects] :as page} (get-in (data-now) [:pages-index page-id]) grid (get objects id)]
    (when (and (ctl/grid-layout? grid) (not= grid (ctl/assign-cells grid objects)))
      (st/emit! (dch/commit-changes (-> (pcb/empty-changes nil page-id) (pcb/with-page page) (pcb/with-objects objects)
                                        (pcb/update-shapes [id] ctl/assign-cells {:with-objects? true}) (pcb/reorder-grid-children [id])))
                (ptk/data-event :layout/update {:ids [id]})))))

;; The page gives the size of a token to its layer with the old engine of the browser, that takes a margin of one side for one of two when its kind is not
;; said, and so moves its layer. What is around is laid out again with the renderer, as a person sees it.
(defn- lay-out-around! [id]
  (let [objects (:objects (get-in (data-now) [:pages-index (page-with id)]))]
    (when-let [ids (seq (filter #(:layout (get objects %)) (cons id (cfh/get-parent-ids objects id))))]
      (st/emit! (ptk/data-event :layout/update {:ids (vec ids)})))))

(defn token! [id n attrs]
  (let [id (id-of id) state @st/state lib (dsh/lookup-tokens-lib state) status (dsh/lookup-tokens-status state)
        active (when (and lib status) (cfo/get-tokens-in-active-sets status lib)) attrs (tokens/expand-token-attrs attrs)
        token (get active n) now (:applied-tokens (layer id))
        ;; the page takes one kind of value in each event; with several, it would only give the first
        kinds (vals (group-by #(cond (#{:r1 :r2 :r3 :r4} %) :radius (#{:p1 :p2 :p3 :p4} %) :padding (#{:m1 :m2 :m3 :m4} %) :margin (#{:row-gap :column-gap} %) :gap (#{:width :height} %) :size
                                     (str/starts-with? (name %) "stroke-width") :stroke (str/starts-with? (name %) "layout-item") :limits :else %) attrs))]
    (when (empty? active) (no "the file has no active theme, so its tokens have no value"))
    (when-not token (no "no token " n " in the active sets"))
    (when (empty? attrs) (no "the token " n " needs the values that it gives"))
    (when-let [odd (seq (remove tokens/token-attr? attrs))] (no "a token does not give " (str/join ", " (map name odd))))
    (when-let [new (seq (remove (fn [l] (every? #(= n (get now %)) l)) kinds))]
      (p/do (doseq [l new] (st/emit! (dwta/toggle-token {:token token :attrs (set l) :shape-ids [id] :expand-with-children false})))
            (when (some (some-fn #{:width :height :p1 :p2 :p3 :p4 :m1 :m2 :m3 :m4 :row-gap :column-gap} #(str/starts-with? (name %) "layout-item")) (mapcat identity new))
              (p/do (page/settle!) (lay-out-around! id)))))))

(defn linked? [id e]
  (let [a (get e "action") same (fn [i] (and (= (or (get e "event") "click") (name (:event-type i))) (= (get a "type") (case (:action-type i) :navigate "navigate-to" :prev-screen "previous-screen" (name (:action-type i))))
                                             (= (some-> (get a "destination") id-of) (:destination i)) (or (nil? (get a "url")) (= (get a "url") (:url i))) (or (nil? (get a "position")) (= (get a "position") (some-> (:overlay-pos-type i) name)))))]
    (boolean (some same (:interactions (layer (id-of id)))))))

(defn reset-copies!
  "\"Reset overrides\" of the page, one page after another. `keep` #{\"text\" \"hidden\" \"name\"}: put again after it, with the page's own calls."
  [ids keep]
  (let [keep (set keep) by-page (group-by page-with (map id-of ids))]
    (doseq [[_ l] by-page id l :let [s (layer id)]] (when-not (and (ctk/instance-head? s) (ctk/in-component-copy? s)) (no (:name s) " is not a copy of a component")))
    (p/loop [todo (seq by-page)]
      (when-let [[page-id l] (first todo)]
        (p/let [_    (goto! page-id)
                objs (get-in (data-now) [:pages-index page-id :objects])
                was  (for [id l i (cfh/get-children-ids-with-self objs id) :let [s (get objs i)] :when (seq (:touched s))] s)
                _    (st/emit! (dwl/reset-components l))
                _    (page/settle!)
                objs (get-in (data-now) [:pages-index page-id :objects])
                put  (fn [s] (when-let [now (get objs (:id s))]
                               (let [^js x (shape/shape-proxy me (file-id) page-id (:id s)) touched (:touched s)]
                                 (when (and (keep "text") (cfh/text-shape? s) (some touched [:text-content-text :text-content-structure]) (not= (:content s) (:content now)))
                                   (let [letters (fn [c] (str/join "\n" (map #(apply str (map :text (:children %))) (filter #(= "paragraph" (:type %)) (tree-seq :children :children c)))))]
                                     (when (not= (letters (:content s)) (letters (:content now))) (set! (.-characters x) (letters (:content s))))))
                                 (when (and (keep "hidden") (touched :visibility-group) (not= (boolean (:hidden s)) (boolean (:hidden now)))) (set! (.-hidden x) (boolean (:hidden s))))
                                 (when (and (keep "name") (touched :name-group) (not= (:name s) (:name now))) (set! (.-name x) (:name s))))))
                _    (run! put (doall was))
                _    (page/settle!)]
          (p/recur (next todo)))))))
