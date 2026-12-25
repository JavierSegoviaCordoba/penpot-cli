;; A list of operations on layers and components, one after the other, saved together. Each one is the event that the page
;; (its plugin API) sends, with the same shared functions of Penpot; the source of each is named beside it.
;; Command: {"cmd":"do","file":id,"ops":[{"op":"move",...},...],"dry":false}. See `operations` at the end.
(ns penpot-cli.layers
  (:require
   [app.common.data :as d]
   [app.common.files.changes :as ch]
   [app.common.files.changes-builder :as pcb]
   [app.common.files.helpers :as cfh]
   [app.common.files.shapes-helpers :as cfsh]
   [app.common.geom.point :as gpt]
   [app.common.geom.rect :as grc]
   [app.common.geom.shapes :as gsh]
   [app.common.geom.shapes.flex-layout :as flex]
   [app.common.geom.shapes.grid-layout :as grid]
   [app.common.logic.libraries :as cll]
   [app.common.logic.shapes :as cls]
   [app.common.logic.variant-properties :as clvp]
   [app.common.logic.variants :as clv]
   [app.common.math :as mth]
   [app.common.path-names :as cpn]
   [app.common.schema :as sm]
   [app.common.types.component :as ctk]
   [app.common.types.components-list :as ctkl]
   [app.common.types.container :as ctn]
   [app.common.types.fills :as types.fills]
   [app.common.types.modifiers :as ctm]
   [app.common.types.shape :as cts]
   [app.common.types.shape.blur :as ctsb]
   [app.common.types.page :as ctp]
   [app.common.types.shape.background-blur :as ctsbb]
   [app.common.types.shape.interactions :as ctsi]
   [app.common.types.shape.layout :as ctl]
   [app.common.types.shape.radius :as ctsr]
   [app.common.types.shape.shadow :as ctss]
   [app.common.types.stroke :as types.stroke]
   [app.common.types.text :as txt]
   [app.common.types.token :as cto]
   [app.common.types.variant :as ctv]
   [app.common.uuid :as uuid]
   [cuerdas.core :as str]
   [penpot-cli.edit :as edit]
   [penpot-page.attributes :as page]
   [penpot-page.groups :as groups]
   [promesa.core :as p]))

(defn no [& why] (throw (ex-info (str "refused: " (apply str why) "; nothing written") {})))

;; --- the state that goes through the operations
;; {:file :data :redo :libs {id file} :names {"$x" uuid} :tokens :fonts :lay (fn [before data redo edits])
;;  :follow (fn [before data redo]) -> [data redo components] :ids #{layers named} :asked {id #{kinds}} :components #{ids}}

(defn objects-of [st page-id] (get-in st [:data :pages-index page-id :objects]))
(defn page-of [st id]
  (or (some (fn [[p {:keys [objects]}]] (when (contains? objects id) p)) (get-in st [:data :pages-index])) (no "no layer " id)))
(defn the-id [st v]
  (cond (uuid? v) v
        (nil? v) (no "an id is missing")
        (= "$" (first v)) (or (get-in st [:names v]) (no "nothing is called " v " yet"))
        (re-matches uuid/regex v) (uuid/uuid v)
        :else (no "not an id: " v)))
(defn named [st e id] (cond-> (update st :ids conj id) (:as e) (assoc-in [:names (:as e)] id)))
(defn asked [st & ids] (update st :ids into ids))
(defn libraries [st] (assoc (:libs st) (:id (:file st)) (assoc (:file st) :data (:data st))))

(defn start [st page-id]
  (let [page (get-in st [:data :pages-index page-id])]
    (-> (pcb/empty-changes nil page-id) (pcb/with-page page) (pcb/with-objects (:objects page)) (pcb/with-library-data (:data st)))))

(defn commit
  "Applies `changes` and lays out again: `frames` as the event :layout/update, `texts` measured again, `resize` sizes and places given by hand."
  [st page-id changes & {:keys [frames texts resize token-resize]}]
  (let [redo (vec (:redo-changes changes)) before (:data st)
        data (if (seq redo) (ch/process-changes before redo false) before)]
    (if (and (empty? redo) (empty? frames) (empty? texts) (empty? resize) (empty? token-resize))
      (p/resolved st)
      (p/let [r ((:lay st) before data redo {page-id {:frames (set frames) :texts (set texts) :resize resize :token-resize token-resize}})]
        (-> st (assoc :data (:data r)) (update :redo into (:redo r)))))))

(defn update-shapes [st page-id ids f & [opts more]]
  (commit st page-id (cls/generate-update-shapes (start st page-id) (vec ids) f (objects-of st page-id) (or opts {})) (or more {})))

(defn steps "Runs `fs`, each (fn [st]) -> promise of st." [st fs]
  (p/loop [st st fs (seq (remove nil? fs))] (if fs (p/let [st ((first fs) st)] (p/recur st (next fs))) st)))

;; `propagate-workspace-tokens` for some layers and what is inside: new copies take the values of the tokens of this file.
(defn propagate-tokens [st page-id root-id]
  (if-not (:tokens st)
    (p/resolved st)
    (let [objects (objects-of st page-id) ids (cfh/get-children-ids-with-self objects root-id)
          r (edit/with-values page-id objects ids (:tokens st) {} (:fonts st))]
      (commit st page-id {:redo-changes (:redo r)} :token-resize (:token-resize r)
              :texts (filter #(cfh/text-shape? (get objects %)) ids)))))

;; --- order, move, remove, duplicate

(defn in-copy? [objects id] (ctn/has-any-copy-parent? objects (get objects id)))
(defn- has-children? [s] (or (cfh/frame-shape? s) (cfh/group-shape? s) (cfh/svg-raw-shape? s) (cfh/bool-shape? s)))

(defn- raw-index
  "`insertChild` and `appendChild` of the plugins, with the order that `children` shows (a flex keeps its children backwards)."
  [parent index]
  (let [n (count (:shapes parent)) flex? (ctl/flex-layout? parent)]
    (cond (nil? index) (if flex? 0 n) flex? (- n index) :else index)))

(defn- relocate ;; dwsh/relocate-shapes
  [st page-id ids parent-id to-index & [cell]]
  (let [objects (objects-of st page-id)
        ids     (remove #(cfh/is-parent? objects parent-id %) (cfh/clean-loops objects (set ids)))
        parents (into #{parent-id} (map #(cfh/get-parent-id objects %)) ids)]
    (commit st page-id (cls/generate-relocate (start st page-id) parent-id to-index ids :cell cell) :frames (concat parents ids))))

(defn- move [st {:keys [id to index row column]}]
  (let [id (the-id st id) page-id (page-of st id) objects (objects-of st page-id) shape (get objects id)
        to (cond (= to "page") uuid/zero to (the-id st to) :else (:parent-id shape)) parent (get objects to)]
    (when-not parent (no "the place to move to is on another page"))
    (when-not (has-children? parent) (no (:name parent) " cannot have layers inside"))
    (when (and index (or (not (int? index)) (neg? index) (> index (count (:shapes parent))))) (no "index " index " is outside of " (:name parent)))
    (when (or (= id to) (cfh/is-parent? objects to id)) (no "a layer cannot go inside itself"))
    (when (or (ctk/in-component-copy? parent) (in-copy? objects id)) (no "the layers of a copy cannot be moved: change its component"))
    (when (and (ctk/is-variant-container? parent) (not (ctk/main-instance? shape))) (no "only main components can go in a group of variants"))
    ;; The canvas of the page puts it somewhere else when it does not fit; here it is refused.
    (when-not (= to (first (ctn/find-valid-parent-and-frame-ids to objects (cfh/get-children-with-self objects id) false (libraries st))))
      (no (:name shape) " cannot go in " (:name parent) ": a component would be inside itself, or a main component inside another"))
    (when (and (or row column) (not (and (ctl/grid-layout? parent) (int? row) (int? column) (nil? index)))) (no "row and column are the place in a grid, both and without index"))
    (relocate (asked st id) page-id [id] to (when-not row (raw-index parent index)) (when row [row column]))))

(defn- order [st {:keys [id at index children]}]
  (let [id (the-id st id) page-id (page-of st id) objects (objects-of st page-id) shape (get objects id) parent (get objects (:parent-id shape)) st (asked st id)]
    (cond
      children ;; dw/reorder-children
      (let [ids (map #(the-id st %) children) ids (if (ctl/flex-layout? shape) (reverse ids) ids)]
        (when (ctk/in-component-copy? shape) (no "the layers of a copy cannot be ordered: change its component"))
        (when-not (and (= (set ids) (set (:shapes shape))) (= (count ids) (count (:shapes shape)))) (no "children must be all the layers of " (:name shape) ", once each"))
        (commit st page-id (pcb/reorder-children (start st page-id) id ids) :frames [id]))

      (in-copy? objects id) (no "the layers of a copy cannot be ordered: change its component")

      index (move st {:id id :index index})

      :else ;; dw/vertical-order-selected with the turn of the plugins for a flex
      (let [ids (:shapes parent) now (d/index-of ids id)
            loc (or ({"front" :top "back" :bottom "forward" :up "backward" :down} at) (no "at is front, back, forward or backward"))
            loc (if (ctl/flex-layout? parent) ({:top :bottom :bottom :top :up :down :down :up} loc) loc)
            to  (case loc :top (count ids) :down (max 0 (dec now)) :up (min (count ids) (+ now 2)) :bottom 0)]
        (commit st page-id (pcb/change-parent (start st page-id) (:id parent) [shape] to) :frames [id])))))

(defn- fix-hug [objs] ;; dwsh/fix-hug-parents-sizing
  (fn [{:keys [id shapes] :as p}]
    (if (seq (remove (partial ctl/position-absolute? objs) shapes))
      (cond-> p
        (ctl/change-h-sizing? id objs shapes) (assoc :layout-item-h-sizing :fix)
        (ctl/change-v-sizing? id objs shapes) (assoc :layout-item-v-sizing :fix))
      p)))

(defn- delete [st page-id ids] ;; dwsh/delete-shapes
  (let [page (get-in st [:data :pages-index page-id])
        [parents changes] (cls/generate-delete-shapes (pcb/empty-changes nil page-id) (:data st) page (:objects page) ids {})
        ;; The boards lose their hug before anything is laid out: both changes go together, as in the page.
        st'  (update st :data ch/process-changes (vec (:redo-changes changes)) false)
        objs (objects-of st' page-id)
        fix  (cls/generate-update-shapes (start st' page-id) (vec (filter objs parents)) (fix-hug objs) objs {})]
    (commit st page-id {:redo-changes (into (vec (:redo-changes changes)) (:redo-changes fix))} :frames parents)))

(defn- remove-layers [st {:keys [id ids]}]
  (let [ids (into #{} (map #(the-id st %)) (or ids [id])) page-id (page-of st (first ids)) objects (objects-of st page-id)]
    (when (contains? ids uuid/zero) (no "the page itself cannot be removed"))
    (doseq [i ids]
      (when-not (contains? objects i) (no "one operation removes layers of one page only"))
      (when (in-copy? objects i) (no (:name (get objects i)) " is inside a copy: it can only be hidden")))
    (delete (apply asked st ids) page-id ids)))

(defn- duplicate [st {:keys [id] :as e}] ;; dws/duplicate-shapes
  (let [id (the-id st id) page-id (page-of st id) page (get-in st [:data :pages-index page-id]) objects (:objects page) ids #{id}]
    (when-not (ctk/allow-duplicate? objects (get objects id)) (no "a layer inside a copy cannot be duplicated"))
    (when (ctk/is-variant-main? (get objects id)) (no "to duplicate a variant use add-variant"))
    (let [changes (-> (pcb/empty-changes nil)
                      (cll/generate-duplicate-changes objects page ids (gpt/point 0 0) (libraries st) (:data st) (:id (:file st)) {:alt-duplication? false})
                      (cll/generate-duplicate-changes-update-indices objects ids))
          new-id  (some #(when (and (= :add-obj (:type %)) (ids (:old-id %))) (get-in % [:obj :id])) (:redo-changes changes))]
      (p/let [st (commit st page-id changes :frames [(get-in objects [id :frame-id])])]
        (named st e new-id)))))

;; --- values

(defn- kebab [k] (keyword (str/kebab (name k))))
(def ^:private word-keys #{:type :stroke-style :stroke-alignment :stroke-cap-start :stroke-cap-end :style})
(def ^:private id-keys #{:id :fill-color-ref-file :fill-color-ref-id :stroke-color-ref-file :stroke-color-ref-id})
(defn plain
  "A value as the plugins write it (fillColor, strokeWidth...) in the names of the file."
  [v]
  (cond (map? v) (into {} (keep (fn [[k x]] (when (some? x) (let [k (kebab k)] [k (cond (word-keys k) (keyword x) (id-keys k) (if (uuid? x) x (uuid/uuid x)) :else (plain x))])))) v)
        (sequential? v) (mapv plain v)
        :else v))
(defn- hex [m k] (cond-> m (string? (get m k)) (update k str/lower)))
(defn fill [v] (hex (plain (if (string? v) {:fillColor v :fillOpacity 1} v)) :fill-color))
(defn- stroke [v]
  (let [v (hex (plain v) :stroke-color)
        sides [:stroke-width-top :stroke-width-right :stroke-width-bottom :stroke-width-left]]
    (reduce (fn [s k] (cond-> s (some? (get v k)) (types.stroke/set-width-to-single-side k (get v k))))
            (cond-> (apply dissoc v :stroke-width sides) (some? (:stroke-width v)) (types.stroke/set-width-to-all-sides (:stroke-width v)))
            sides)))
(defn- shadow [v] (d/patch-object {:id (uuid/next) :style :drop-shadow :color {:color "#000000" :opacity 0.2} :offset-x 4 :offset-y 4 :blur 4 :spread 0 :hidden false} (plain v)))
(defn- blur [v] (assoc (d/patch-object {:id (uuid/next) :type :layer-blur :value 4 :hidden false} (plain (if (number? v) {:value v} v))) :type :layer-blur))
(defn valid! [schema v what] (if (sm/validate schema v) v (no "not a valid value for " what ": " (pr-str v))))

(defn- text-node [shape] (first (filter :text (tree-seq :children :children (:content shape)))))
(defn font-values [st family weight style shape]
  (let [node  (text-node shape)
        label (or family (:font-family node))
        font  (or (get (:fonts st) (str/lower label)) (no "no font \"" label "\" in this Penpot"))
        usual (when (and family (nil? weight) (nil? style)) (or (first (filter #(= "regular" (:id %)) (:variants font))) (first (:variants font)))) ;; get-default-variant
        w     (str (or weight (:weight usual) (if family "400" (:font-weight node)))) s (or style (:style usual) (if family "normal" (:font-style node)) "normal")
        v     (or (first (filter #(and (= w (str (:weight %))) (= s (or (:style %) "normal"))) (:variants font)))
                  (no label " has no " w " " s ", only " (str/join ", " (map #(str (:weight %) " " (or (:style %) "normal")) (:variants font)))))]
    (merge (when family {:font-id (:id font) :font-family (or (:family font) family)})
           {:font-variant-id (:id v) :font-weight (str (:weight v)) :font-style (or (:style v) "normal")})))

(def ^:private text-keys {:font-size [:font-size txt/valid-font-size?] :line-height [:line-height txt/valid-line-height?] :letter-spacing [:letter-spacing txt/valid-letter-spacing?]
                          :text-transform [:text-transform txt/valid-text-transform?] :text-decoration [:text-decoration #{"none" "underline" "line-through"}]
                          :align [:text-align #{"left" "center" "right" "justify"}] :direction [:text-direction #{"ltr" "rtl"}] :vertical-align [:vertical-align #{"top" "center" "bottom"}]})
(def ^:private font-keys #{:font-family :font-weight :font-style})

(defn kebab-map [e] (into {} (map (fn [[k v]] [(kebab k) v])) e))
(defn text-values [st shape e]
  (let [e (kebab-map e)]
    (cond-> (into {} (keep (fn [[k [attr ok?]]] (when (contains? e k) (let [v (str/trim (str (get e k)))] (when-not (ok? v) (no "not a valid value for " (name k) ": " v)) [attr v]))))
                  text-keys)
      (some e font-keys) (merge (font-values st (:font-family e) (:font-weight e) (:font-style e) shape))
      (:fills e) (assoc :fills (valid! [:vector types.fills/schema:fill] (mapv fill (:fills e)) "fills")))))

(defn- set-text-values [st page-id id attrs] ;; dwt/update-attrs
  (let [run (fn [ks pred f] (let [a (select-keys attrs ks)]
                              (fn [st] (if (empty? a) (p/resolved st) (update-shapes st page-id [id] #(txt/update-text-content % pred f a) nil {:texts [id]})))))]
    (steps st [(run txt/root-attrs txt/is-root-node? d/txt-merge)
               (run txt/paragraph-attrs txt/is-paragraph-node? (fn [n a] (reduce-kv assoc n a)))
               (run txt/text-node-attrs (some-fn txt/is-text-node? txt/is-paragraph-node?) d/txt-merge)])))

(defn- place [st page-id id pos] ;; dw/update-position
  (let [objects (objects-of st page-id) shape (get objects id) box (grc/points->rect (:points shape))
        delta (gpt/point (- (or (:x pos) (:x box)) (:x box)) (- (or (:y pos) (:y box)) (:y box)))]
    (if (gpt/almost-zero? delta) (p/resolved st)
        (commit st page-id nil :resize {id {:modifiers (ctm/move-modifiers delta)}}))))

(defn- next-grow-type [now sx sy] ;; dwm/next-grow-type
  (cond (= now :fixed) :fixed
        (and (not (mth/close? sy 1.0)) (#{:auto-width :auto-height} now)) :fixed
        (and (not (mth/close? sx 1.0)) (= now :auto-width)) :auto-height
        :else now))

(defn- dimension [st page-id id attr value] ;; dw/update-dimensions
  (let [shape (get (objects-of st page-id) id) {w :width h :height} (:selrect shape)
        grow  (when (cfh/text-shape? shape) (next-grow-type (:grow-type shape) (if (= attr :width) (/ value w) 1) (if (= attr :height) (/ value h) 1)))]
    (p/let [st (if (and grow (not= grow (:grow-type shape))) (update-shapes st page-id [id] #(assoc % :grow-type grow)) st)]
      (commit st page-id nil :resize {id {:modifiers (ctm/change-dimensions-modifiers shape attr value)}}))))

(defn- resize [st page-id id {:keys [width height]}] ;; `resize` of the plugins; an axis that is not given is left alone
  (let [objects (objects-of st page-id) shape (get objects id)
        layout? (or (ctl/any-layout-immediate-child? objects shape) (ctl/any-layout? shape))
        sizing  (cond-> {}
                  (and layout? width (not= (:layout-item-h-sizing shape) :fix)) (assoc :layout-item-h-sizing :fix)
                  (and layout? height (not= (:layout-item-v-sizing shape) :fix)) (assoc :layout-item-v-sizing :fix))]
    (steps st [(when (seq sizing) #(update-shapes % page-id [id] (fn [s] (page/update-shape-layout s sizing)) nil {:frames [id]}))
               (when width #(dimension % page-id id :width width))
               (when height #(dimension % page-id id :height height))])))

(defn- rename [st page-id id value] ;; dw/rename-shape-or-variant
  (let [shape (get (objects-of st page-id) id) clean (cpn/normalize-path-name (str/trim value))]
    (cond
      (nil? clean) (no "a name needs letters")
      (ctk/is-variant-main? shape) (no "the name of a variant comes from its properties: use property")
      (ctk/is-variant-container? shape) (commit st page-id (clv/generate-rename-variant (start st page-id) id clean))
      :else
      (p/let [st (update-shapes st page-id [id] #(assoc % :name clean))]
        (if (and (:component-id shape) (ctk/main-instance? shape))
          (let [[path n] (cpn/split-group-name clean)]
            (commit st page-id (pcb/update-component (start st page-id) (:component-id shape) #(assoc % :path path :name n))))
          st)))))

(def ^:private edit-keys #{:hidden :tokens :drop-tokens :layout})
(def ^:private own-keys #{:name :text :runs :fills :strokes :shadows :blur :opacity :corners :clip :blocked :proportion-lock :constraints :blend-mode :grow-type
                          :background-blur :fixed-when-scrolling :flip-x :flip-y :x :y :parent-x :parent-y :width :height :rotation})
(def ^:private layout-values #{:layout-flex-dir :layout-wrap-type :layout-align-items :layout-align-content :layout-justify-items :layout-justify-content
                               :layout-padding :layout-gap :layout-item-h-sizing :layout-item-v-sizing :layout-item-margin :layout-item-absolute :layout-item-z-index
                               :layout-item-align-self :layout-item-min-w :layout-item-max-w :layout-item-min-h :layout-item-max-h})

(defn- flip [st page-id id by]
  (commit st page-id nil :resize {id {:modifiers (ctm/resize-modifiers by (grc/rect->center (gsh/shapes->rect [(get (objects-of st page-id) id)])))}}))

(defn- with-colors "A fill {\"libraryColor\": \"Group / Name\" or \"$name\"} is a colour of the library: its value and the link to it." [st e]
  (let [value (fn [v] (if-not (and (map? v) (:libraryColor v)) v
                          (let [n (:libraryColor v) n (if (= "$" (first n)) (str (the-id st n)) n)
                                l (for [f (vals (libraries st)) c (vals (get-in f [:data :colors])) :when (or (= n (str (:id c))) (= n (cpn/merge-path-item (:path c) (:name c))))] [f c])]
                            (when-not (= 1 (count l)) (no (if (seq l) "several colours are" "no colour is") " called " n))
                            (let [[f c] (first l)] (d/without-nils {:fill-color (:color c) :fill-opacity (:opacity c) :fill-color-gradient (:gradient c) :fill-color-ref-id (:id c) :fill-color-ref-file (:id f)})))))]
    (cond-> e (:fills e) (update :fills (partial mapv value)))))

(declare set-runs)
(defn set-values [st e]
  (let [e (with-colors st e) id (the-id st (:id e)) page-id (page-of st id) shape (get (objects-of st page-id) id) text? (cfh/text-shape? shape) st (asked st id)
        e   (kebab-map (dissoc e :op :id :as))
        odd (remove #(or (edit-keys %) (own-keys %) (text-keys %) (font-keys %)) (keys e))
        s   (fn [f & [opts]] (fn [st] (update-shapes st page-id [id] f opts)))
        now (fn [st] (get (objects-of st page-id) id))
        texts? (or (some #(contains? e %) (keys text-keys)) (some #(contains? e %) font-keys))
        copy? (in-copy? (objects-of st page-id) id)]
    (when (empty? e) (no "no change given"))
    (when (and (some #(cfh/bool-shape? (get (objects-of st page-id) %)) (cfh/get-parent-ids (objects-of st page-id) id)) (seq (dissoc e :name)))
      (no (:name shape) " is inside a boolean: its drawing would not follow"))
    (when (seq odd) (no "not supported in set: " (str/join ", " (map name odd))))
    (doseq [k [:x :y :parent-x :parent-y :width :height :rotation :opacity]] (when (and (contains? e k) (not (number? (k e)))) (no (name k) " is a number")))
    (doseq [k [:width :height]] (when (and (contains? e k) (not (pos? (k e)))) (no (name k) " is a number over 0")))
    (when-let [bad (seq (remove layout-values (keys (:layout e))))] (no "layout not supported: " (str/join ", " (map name bad))))
    (when (and (or (contains? e :text) (contains? e :runs) texts?) (not text?)) (no (:name shape) " is not a text"))
    (when (and (contains? e :text) (or (not (string? (:text e))) (empty? (:text e)))) (no "the text must have letters"))
    (when (and (some #(contains? e %) [:x :y :parent-x :parent-y]) (ctl/any-layout-immediate-child? (objects-of st page-id) shape) (not (ctl/position-absolute? shape))
               (not (get-in e [:layout :layout-item-absolute])))
      (no "the place of " (:name shape) " is given by the layout of its parent"))
    (when (and (contains? e :clip) (not (cfh/frame-shape? shape))) (no "clip is only for boards"))
    (when (and (contains? e :rotation) copy?) (no "turning a layer inside a copy was not compared with the page"))
    (steps
     st
     [(when (contains? e :name) #(rename % page-id id (:name e)))
      (when (:text e) (s #(update % :content txt/change-text (:text e))))
      (when (:grow-type e) (let [g (or (#{:auto-width :auto-height :fixed} (keyword (:grow-type e))) (no "growType is auto-width, auto-height or fixed"))]
                             #(update-shapes % page-id [id] (fn [s] (assoc s :grow-type g)) nil {:texts [id]})))
      (when (or texts? (and text? (:fills e))) #(set-text-values % page-id id (text-values % (now %) e)))
      (when (:runs e) #(set-runs % page-id id (:runs e)))
      (when (and (:fills e) (not text?)) (let [v (valid! [:vector types.fills/schema:fill] (mapv fill (:fills e)) "fills")] (s #(assoc % :fills v))))
      (when (:strokes e) (let [v (valid! [:vector cts/schema:stroke] (mapv stroke (:strokes e)) "strokes")]
                           (when (and (not (cto/per-side-stroke-shape? (:type shape))) (some #(= :multiple (types.stroke/width-type %)) v)) (no "a border with a width on each side is only for boards and rectangles"))
                           (s #(assoc % :strokes v))))
      (when (:shadows e) (let [v (valid! [:vector ctss/schema:shadow] (mapv shadow (:shadows e)) "shadows")] (s #(assoc % :shadow v))))
      (when (contains? e :blur) (if (:blur e) (let [v (valid! ctsb/schema:blur (blur (:blur e)) "blur")] (s #(assoc % :blur v))) (s #(dissoc % :blur))))
      (when (contains? e :background-blur)
        (if (:background-blur e) (let [v (valid! ctsbb/schema:background-blur (assoc (blur (:background-blur e)) :type :background-blur) "backgroundBlur")] (s #(assoc % :background-blur v))) (s #(dissoc % :background-blur))))
      (when (:opacity e) (when-not (<= 0 (:opacity e) 1) (no "opacity goes from 0 to 1")) (s #(assoc % :opacity (:opacity e))))
      (when (:corners e) (if (number? (:corners e)) (s #(ctsr/set-radius-to-all-corners % (:corners e)))
                             (do (when-not (and (sequential? (:corners e)) (= 4 (count (:corners e))) (every? number? (:corners e))) (no "corners is a number or four numbers"))
                                 (fn [st] (steps st (map (fn [k v] (s #(ctsr/set-radius-to-single-corner % k v))) [:r1 :r2 :r3 :r4] (:corners e)))))))
      (when (contains? e :clip) (s #(assoc % :show-content (not (:clip e)))))
      (when (contains? e :blocked) (s #(assoc % :blocked (boolean (:blocked e)))))
      (when (contains? e :fixed-when-scrolling) (s #(assoc % :fixed-scroll (boolean (:fixed-when-scrolling e)))))
      (when (contains? e :proportion-lock) (s #(assoc % :proportion-lock (boolean (:proportion-lock e)))))
      (when (:blend-mode e) (s #(assoc % :blend-mode (keyword (:blend-mode e)))))
      (when-let [c (get-in e [:constraints :h])] (s #(assoc % :constraints-h (keyword c))))
      (when-let [c (get-in e [:constraints :v])] (s #(assoc % :constraints-v (keyword c))))
      (when (some #(contains? e %) edit-keys)
        (fn [st]
          (let [r (edit/apply-edits page-id (objects-of st page-id) [(assoc (select-keys e edit-keys) :id id)] (:tokens st) (:fonts st))]
            (commit st page-id {:redo-changes (:redo r)} :frames (:frames r) :resize (:resize r) :token-resize (:token-resize r) :texts (when text? [id])))))
      (when (or (:width e) (:height e)) #(resize % page-id id e))
      (when (:rotation e) (fn [st] (let [sh (now st)] ;; dw/increase-rotation
                                     (commit st page-id nil :resize {id {:modifiers (ctm/rotation-modifiers sh (gsh/shape->center sh) (- (:rotation e) (or (:rotation sh) 0)))}}))))
      ;; dw/flip-horizontal-selected, dw/flip-vertical-selected
      (when (and (contains? e :flip-x) (not= (boolean (:flip-x e)) (boolean (:flip-x shape)))) #(flip % page-id id (gpt/point -1.0 1.0)))
      (when (and (contains? e :flip-y) (not= (boolean (:flip-y e)) (boolean (:flip-y shape)))) #(flip % page-id id (gpt/point 1.0 -1.0)))
      (when (or (:x e) (:y e)) #(place % page-id id e))
      (when (or (:parent-x e) (:parent-y e))
        (fn [st] (let [parent (get (objects-of st page-id) (:parent-id (now st)))]
                   (place st page-id id {:x (some-> (:parent-x e) (+ (:x parent))) :y (some-> (:parent-y e) (+ (:y parent)))}))))])))

;; --- one text with several styles (dwt/update-text-range, the `getRange` of the plugins)

(defn- count-chars
  ([node] (count-chars node false))
  ([node last?]
   (case (:type node)
     ("root" "paragraph-set") (apply + (concat (map count-chars (drop-last (:children node))) (map #(count-chars % true) (take-last 1 (:children node)))))
     "paragraph" (+ (apply + (map count-chars (:children node))) (if last? 0 1))
     (count (:text node)))))

(defn- with-ranges [content]
  (->> (with-meta content {:start 0 :end (count-chars content)})
       (txt/transform-nodes
        (fn [node] (d/update-when node :children
                                  (fn [children] (first (reduce (fn [[r a] n] (let [b (+ a (count-chars n))] [(conj r (with-meta n {:start a :end b})) b])) [[] (-> node meta (:start 0))] children))))))))

(defn- split-at-char [content position]
  (txt/transform-nodes
   (fn [node] (and (txt/is-paragraph-node? node) (< (-> node meta :start) position (-> node meta :end))))
   (fn [node]
     (d/update-when node :children
                    #(into [] (mapcat (fn [child] (let [{:keys [start end]} (meta child)]
                                                    (if (< start position end)
                                                      [(-> child (vary-meta assoc :end position) (update :text subs 0 (- position start)))
                                                       (-> child (vary-meta assoc :start position) (update :text subs (- position start)))]
                                                      [child])))) %)))
   content))

(defn- style-range [st page-id id from to attrs]
  (update-shapes st page-id [id]
                 (fn [s] (update s :content #(->> (-> (with-ranges %) (split-at-char from) (split-at-char to))
                                                  (txt/transform-nodes (fn [n] (and (txt/is-text-node? n) (>= (-> n meta :start) from) (<= (-> n meta :end) to)))
                                                                       (fn [n] (d/patch-object n attrs))))))
                 nil {:texts [id]}))

(defn- letters [content] (str/join "\n" (map #(apply str (map :text (:children %))) (filter txt/is-paragraph-node? (tree-seq :children :children content)))))

(defn- style-text [st e]
  (let [id (the-id st (:id e)) page-id (page-of st id) shape (get (objects-of st page-id) id)
        _  (when-not (cfh/text-shape? shape) (no (:name shape) " is not a text"))
        all (letters (:content shape))
        from (if (:of e) (let [i (.indexOf all (:of e))] (when (neg? i) (no "the text does not have \"" (:of e) "\"")) i) (:from e))
        to   (if (:of e) (+ from (count (:of e))) (:to e))]
    (when (and (:of e) (not= from (.lastIndexOf all (:of e)))) (no "\"" (:of e) "\" is more than once in the text: use from and to"))
    (when-not (and (int? from) (int? to) (<= 0 from) (< from to) (<= to (count all))) (no "from and to are places in the text (0 to " (count all) ")"))
    (let [attrs (text-values st shape (dissoc e :op :id :of :from :to))]
      (when (empty? attrs) (no "no style given"))
      (style-range (asked st id) page-id id from to attrs))))

(defn- set-runs [st page-id id runs]
  (when-not (and (seq runs) (every? #(and (string? (:text %)) (seq (:text %))) runs)) (no "each run needs its text"))
  (p/let [st (update-shapes st page-id [id] (fn [s] (update s :content txt/change-text (apply str (map :text runs)))) nil {:texts [id]})]
    (steps st (map (fn [[from r]] (fn [st] (let [attrs (text-values st (get (objects-of st page-id) id) (dissoc r :text))]
                                             (if (empty? attrs) (p/resolved st) (style-range st page-id id from (+ from (count (:text r))) attrs)))))
                   (map vector (reductions + 0 (map (comp count :text) runs)) runs)))))

;; --- new layers

(defn the-page [st e]
  (cond (:page e) (or (some (fn [[id p]] (when (or (= (:page e) (:name p)) (= (:page e) (str id))) id)) (get-in st [:data :pages-index])) (no "no page " (:page e)))
        (and (:to e) (not= "page" (:to e))) (page-of st (the-id st (:to e)))
        :else (no "say where: \"to\" (a layer) or \"page\"")))

(defn into-place
  "Moves a new layer to its parent and gives it the other values of the operation, one event after the other, as a script does."
  [st e id]
  (let [more (dissoc e :op :as :to :index :row :column :page :component :library :props :type :ids)]
    (steps st [(when (and (:to e) (not= "page" (:to e))) #(move % (assoc (select-keys e [:to :index :row :column]) :id id)))
               (when (seq more) #(set-values % (assoc more :id id)))])))

(defn- add [st e shape texts]
  (let [page-id (the-page st e) id (:id shape)]
    (p/let [st (commit st page-id (pcb/add-object (start st page-id) shape) :texts texts)]
      (into-place (named st e id) e id))))

(defn- new-shape [type] (fn [st e] (add st e (cts/setup-shape {:type type :x 0 :y 0 :width 100 :height 100}) nil))) ;; create-shape of the plugins

(defn- new-text [st e] ;; createText of the plugins
  (let [words (if (:runs e) (apply str (map :text (:runs e))) (:text e))]
    (when-not (and (string? words) (seq words)) (no "a new text needs its words"))
    (let [shape (-> (cts/setup-shape {:type :text :x 0 :y 0 :width 1 :height 1 :grow-type :auto-width})
                    (update :content txt/change-text words {:fills [{:fill-color "#000000" :fill-opacity 1}]})
                    (dissoc :position-data))]
      (add st (dissoc e :text) shape [(:id shape)]))))

(def ^:private flex-start
  {:layout :flex :layout-flex-dir :row :layout-gap-type :multiple :layout-gap {:row-gap 0 :column-gap 0} :layout-align-items :start :layout-justify-content :start
   :layout-align-content :stretch :layout-wrap-type :nowrap :layout-padding-type :simple :layout-padding {:p1 0 :p2 0 :p3 0 :p4 0}})
(def ^:private grid-start
  {:layout :grid :layout-grid-dir :row :layout-gap-type :multiple :layout-gap {:row-gap 0 :column-gap 0} :layout-align-items :start :layout-justify-items :start
   :layout-align-content :stretch :layout-justify-content :stretch :layout-padding-type :simple :layout-padding {:p1 0 :p2 0 :p3 0 :p4 0}
   :layout-grid-cells {} :layout-grid-rows [] :layout-grid-columns []})

(defn- create-layout [st page-id id type from-frame? params?] ;; dwsl/create-layout-from-id
  (let [children (get-in (objects-of st page-id) [id :shapes])]
    (p/let [st (update-shapes st page-id [id]
                              (fn [shape objects]
                                (let [shape  (-> (merge shape (if (= type :flex) flex-start grid-start)) (cond-> (not from-frame?) (assoc :show-content true :hide-in-viewer true)))
                                      params (when params? ((if (= type :flex) flex/calculate-params grid/calculate-params) objects (cfh/get-immediate-children objects id) shape))]
                                  (cond-> (merge shape params) (= type :grid) (-> (ctl/assign-cells objects) ctl/reorder-grid-children))))
                              {:with-objects? true})]
      (update-shapes st page-id children #(dissoc % :constraints-h :constraints-v) nil {:frames [id]}))))

(defn- layout [st e]
  (let [id (the-id st (:id e)) page-id (page-of st id) shape (get (objects-of st page-id) id) type (or (#{:flex :grid} (keyword (:type e))) (no "type is flex or grid"))]
    (when-not (cfh/frame-shape? shape) (no "only a board can have a layout"))
    (when (ctk/in-component-copy? shape) (no "the layout of a copy comes from its component"))
    (when (:layout shape) (no (:name shape) " has a layout already"))
    (p/let [st (create-layout (asked st id) page-id id type true false)]
      (if (:layout e) (set-values st {:id id :layout (:layout e)}) st))))

(defn layers-to-join "The layers for a group, a mask or a boolean: of one page, out of copies." [st ids]
  (let [ids (into #{} (map #(the-id st %)) ids) _ (when (empty? ids) (no "ids are missing")) page-id (page-of st (first ids)) objects (objects-of st page-id)]
    (doseq [i ids] (when-not (contains? objects i) (no "all the layers must be of one page")) (when (in-copy? objects i) (no "the layers of a copy cannot be put together")))
    (let [shapes (->> (ctn/ids-for-structure-op objects ids) (cfh/order-by-indexed-shapes objects) reverse (map #(get objects %)))]
      (when (empty? shapes) (no "nothing to put together"))
      [page-id shapes])))

(defn new-group "dwg/prepare-create-group: [group changes]." [st page-id shapes name]
  (let [objects (objects-of st page-id) id (uuid/next)
        parent-id (:parent-id (first shapes)) selrect (gsh/shapes->rect shapes)
        index (inc (cfh/get-position-on-parent objects (:id (last shapes))))
        shape (cts/setup-shape {:id id :type :group :name name :shapes (mapv :id shapes) :selrect selrect :x (:x selrect) :y (:y selrect) :width (:width selrect) :height (:height selrect)
                                :parent-id parent-id :frame-id (:frame-id (first shapes)) :index index})
        cell (when (ctl/grid-layout? objects parent-id) (ctl/get-cell-by-shape-id (get objects parent-id) (:id (last shapes))))
        grids (into [] (comp (map :parent-id) (filter (partial ctl/grid-layout? objects))) shapes) sids (map :id shapes)
        changes (-> (start st page-id)
                    (pcb/add-object shape {:index index})
                    (pcb/update-shapes sids #(-> % (d/assoc-when :constraints-h :scale) (d/assoc-when :constraints-v :scale)))
                    (pcb/update-shapes sids ctl/remove-layout-item-data)
                    (pcb/change-parent id (reverse shapes))
                    (cond-> cell (pcb/update-shapes [parent-id] (fn [p] (assoc-in p [:layout-grid-cells (:id cell) :shapes] [id]))))
                    (pcb/update-shapes grids ctl/assign-cells {:with-objects? true})
                    (pcb/remove-objects (groups/get-empty-groups-after-group-creation objects parent-id shapes)))]
    [shape changes]))

(defn- group [st e] ;; dwg/group-shapes
  (let [[page-id shapes] (layers-to-join st (:ids e)) [{:keys [id]} changes] (new-group st page-id shapes "Group")]
    (p/let [st (commit st page-id changes :frames (set (map :parent-id shapes)))]
      (into-place (named st e id) (select-keys e [:name]) id))))

;; --- copies

(defn find-component
  "The component by id, or by its whole name; `props` chooses the variant."
  [st {:keys [component library props]}]
  (let [libs (cond->> (vals (libraries st)) library (filter #(or (= library (:name %)) (= library (str (:id %))))))
        full #(cpn/merge-path-item (:path %) (:name %)) props (into {} (map (fn [[k v]] [(str/lower (name k)) (str v)])) props)
        all  (for [l libs c (vals (get-in l [:data :components])) :when (and (not (:deleted c)) (or (= component (str (:id c))) (= component (full c))))] [l c])
        all  (cond->> all (seq props) (filter (fn [[_ c]] (let [m (into {} (map (juxt (comp str/lower :name) :value)) (:variant-properties c))] (every? (fn [[k v]] (= v (get m k))) props)))))]
    (cond (empty? all) (no "no component " component (when (seq props) (str " with " (pr-str props))))
          (= 1 (count all)) (first all)
          :else (no (count all) " components are called " component ": add props, library or use its id. "
                    (str/join "; " (map (fn [[l c]] (str (:name l) " " (str/join ", " (map #(str (:name %) "=" (:value %)) (:variant-properties c))))) (take 12 all)))))))

(defn- new-copy [st e] ;; dwl/instantiate-component as `instance()` of the plugins calls it
  (let [page-id (the-page st e) page (get-in st [:data :pages-index page-id]) objects (:objects page) [lib comp] (find-component st (update e :component #(if (= "$" (first %)) (str (the-id st %)) %)))
        [shape changes] (cll/generate-instantiate-component (-> (pcb/empty-changes nil page-id) (pcb/with-objects objects)) objects (:id lib) (:id comp) (gpt/point 0 0) page (libraries st)
                                                            nil uuid/zero uuid/zero {:force-frame? true})
        id (:id shape)]
    (steps st [#(commit % page-id changes)
               #(propagate-tokens % page-id id)
               #(commit % page-id nil :frames [id])
               #(into-place (named % e id) e id)])))

(defn- detach [st {:keys [id]}] ;; dwl/detach-component
  (let [id (the-id st id) page-id (page-of st id) shape (get (objects-of st page-id) id)]
    (when-not (and (ctk/instance-head? shape) (ctk/in-component-copy? shape)) (no (:name shape) " is not a copy"))
    (when (in-copy? (objects-of st page-id) id) (no "a copy inside another copy cannot be detached: detach the outer one first"))
    (commit (asked st id) page-id (cll/generate-detach-component (pcb/empty-changes nil) id (:data st) page-id (libraries st)))))

;; --- components and variants of this file

(defn component-by-id [st v]
  (let [own (:id (:file st)) id (if (= "$" (first v)) (str (the-id st v)) v)] (second (find-component st {:component id :library (str own)}))))

(defn- new-component [st e] ;; dwl/add-component
  (let [ids (into #{} (map #(the-id st %)) (or (:ids e) [(:id e)])) page-id (page-of st (first ids)) objects (objects-of st page-id)
        sel (cfh/clean-loops objects ids) shapes (->> sel (cfh/order-by-indexed-shapes objects) reverse (map #(get objects %)))]
    (when-not (every? #(and (get objects %) (ctn/valid-shape-for-component? objects (get objects %))) sel) (no "a component cannot be made of layers that have a main component or are inside a copy"))
    (let [[root component-id changes] (cll/generate-add-component (pcb/empty-changes nil) shapes objects page-id (:id (:file st)) cfsh/prepare-create-artboard-from-selection)]
      (p/let [st (commit st page-id changes :frames (map :parent-id shapes))]
        (cond-> (named st e component-id) true (asked (:id root)) (:as e) (assoc-in [:names (str (:as e) ".main")] (:id root)))))))

(defn- add-variant* [st page-id shape-id new-shape-id new-component-id] ;; dwv/add-new-variant
  (let [objects (objects-of st page-id) shape (get objects shape-id) shape (if (ctk/is-variant-container? shape) (get objects (last (:shapes shape))) shape)
        comp (ctkl/get-component (:data st) (:component-id shape)) container (get objects (:parent-id shape))]
    (p/let [st (commit st page-id (clv/generate-add-new-variant (start st page-id) shape (:variant-id comp) new-component-id new-shape-id (dec (count (:variant-properties comp)))))
            st (if (ctl/any-layout? container) st
                   (let [objects (objects-of st page-id) shape (get objects new-shape-id) container (get objects (:parent-id shape)) width (+ (:width container) (:width shape) 20)]
                     (p/let [st (dimension st page-id (:id container) :width width)]
                       (place st page-id new-shape-id {:x (+ (:x container) (- width (+ (:width shape) 30)))}))))]
      (commit st page-id nil :frames [(:id container)]))))

(defn- set-props [st page-id component-id props]
  (steps st (map (fn [[k v]]
                   (fn [st]
                     (let [now (:variant-properties (ctkl/get-component (:data st) component-id)) pos (d/index-of-pred now #(= (str/lower (:name %)) (str/lower (name k))))]
                       (when-not pos (no "no property " (name k)))
                       (commit st page-id (clvp/generate-update-property-value (start st page-id) component-id pos (or (ctv/prepare-property-value v) (no "not a value: " v)))))))
                 props)))

(defn- add-variant [st e]
  (let [c  (when (:component e) (component-by-id st (:component e))) id (if c (:main-instance-id c) (the-id st (:id e))) page-id (page-of st id) shape (get (objects-of st page-id) id)
        new-id (uuid/next) comp-id (uuid/next)]
    (when-not (or (ctk/is-variant-container? shape) (ctk/is-variant-main? shape)) (no (:name shape) " is not a variant: use to-variants first"))
    (p/let [st (add-variant* st page-id id new-id comp-id)
            st (cond-> (asked (named st e comp-id) new-id) (:as e) (assoc-in [:names (str (:as e) ".main")] new-id))]
      (if (:props e) (set-props st page-id comp-id (:props e)) st))))

(def ^:private container-stroke {:stroke-alignment :inner :stroke-style :solid :stroke-color "#bb97d8" :stroke-opacity 1 :stroke-width 2})

(defn- to-variants* [st page-id main-id variant-id delta prefix wrapper? duplicate? flex?] ;; dwv/transform-in-variant-stream
  (let [objects (objects-of st page-id) main (get objects main-id) parent (get objects (:parent-id main)) component-id (:component-id main)
        cpath (cond->> (cpn/split-path (if wrapper? (str "Component/" (:name main)) (:name main)))
                (seq prefix) (drop (count prefix)) (seq prefix) (cons (cpn/join-path prefix)) :always vec)
        nam   (first cpath) num-props (max 1 (dec (count cpath)))
        style (cond-> {:r1 20 :r2 20 :r3 20 :r4 20 :layout-item-absolute true}
                flex? (into {:layout-item-h-sizing :auto :layout-item-v-sizing :auto :layout-padding {:p1 30 :p2 30 :p3 30 :p4 30} :layout-gap {:row-gap 0 :column-gap 20}}))
        delta (or delta (if (ctl/any-layout? parent) (gpt/point 0 0) (gpt/point -30 -30)))
        [_ changes] (cfsh/prepare-create-artboard-from-selection (-> (pcb/empty-changes nil page-id) (pcb/with-objects objects)) variant-id nil objects [main-id] nil nil false nil delta)
        up (fn [ids f & [opts]] (fn [st] (update-shapes st page-id ids f opts)))]
    (steps st (concat [(fn [st] (commit st page-id changes))
                       (up [variant-id] #(assoc % :fills (types.fills/create)))
                       (when flex? (fn [st] (create-layout st page-id variant-id :flex false true)))
                       (up [variant-id] #(merge % style))
                       (when flex? (up [main-id] ctl/toggle-fix-if-auto))
                       (up [variant-id] (fn [s] (update s :strokes #(into [container-stroke] %))) {:attrs [:strokes]})
                       (fn [st] (commit st page-id (clv/generate-define-variant-container (start st page-id) variant-id main-id component-id nam)))]
                      (repeat (dec num-props) (fn [st] (commit st page-id (clvp/generate-add-new-property (start st page-id) variant-id {:fill-values? true}))))
                      (when (> (count cpath) 1) (map (fn [i] (fn [st] (commit st page-id (clvp/generate-update-property-value (start st page-id) component-id i (nth cpath (inc i)))))) (range num-props)))
                      [(when duplicate? (fn [st] (add-variant* st page-id main-id (first duplicate?) (second duplicate?))))
                       (up [variant-id] #(dissoc % :layout-item-absolute))
                       (when flex? (fn [st] (commit st page-id nil :frames [variant-id])))]))))

(defn- to-variants [st e] ;; transformInVariant of the plugins: it also adds a second variant
  (let [c (component-by-id st (or (:component e) (no "component is missing"))) id (uuid/next)]
    (when (ctk/is-variant? c) (no (:name c) " is a variant already"))
    (let [other [(uuid/next) (uuid/next)] as (:as e)]
      (p/let [st (to-variants* st (:main-instance-page c) (:main-instance-id c) id nil [] false other true)]
        ;; "$set" is the group, "$set.second" the component that is added and "$set.second.main" its layer.
        (cond-> (named st e id) as (update :names assoc (str as ".second") (second other) (str as ".second.main") (first other)))))))

(defn- combine [st e] ;; dwv/combine-as-variants, `combineAsVariants` of the plugins
  (let [cs (map #(component-by-id st %) (:components e)) page-id (:main-instance-page (first cs)) ids (vec (distinct (map :main-instance-id cs))) objects (objects-of st page-id) id (uuid/next)]
    (when (or (< (count ids) 2) (some #(not= page-id (:main-instance-page %)) cs) (some ctk/is-variant? cs)) (no "it takes two or more components of the same page that are not variants"))
    (let [shapes (mapv #(get objects %) ids)
          x (apply min (map :x shapes)) y (apply min (map :y shapes)) w (- (apply max (map #(+ (:x %) (:width %)) shapes)) x) h (- (apply max (map #(+ (:y %) (:height %)) shapes)) y)
          common (fn [paths] (->> (apply map vector paths) (take-while #(apply = %)) (map first) vec))
          prefix (common (mapv #(cpn/split-path (:name %)) shapes)) one (first shapes)
          top (last (common (mapv #(reverse (cfh/get-parent-ids objects %)) ids))) index (inc (count (:shapes (get objects top))))]
      (p/let [st (steps st (concat
                            [(fn [st] (to-variants* st page-id (first ids) id (gpt/point (- x (:x one) 30) (- y (:y one) 30)) prefix (empty? prefix) false false))]
                            (map (fn [i] (fn [st] (relocate st page-id [i] id 0))) (rest ids))
                            [(fn [st] (commit st page-id (pcb/change-parent (start st page-id) id (mapv (objects-of st page-id) ids) 0) :frames [id]))
                             (fn [st] (update-shapes st page-id ids #(-> % (assoc :constraints-h :left) (assoc :constraints-v :top) (assoc :fixed-scroll false))))
                             (fn [st] (relocate st page-id [id] top index))
                             (fn [st] (dimension st page-id id :width (+ w 60)))
                             (fn [st] (dimension st page-id id :height (+ h 60)))]))]
        (named st e id)))))

(defn- property [st {:keys [id component add remove rename value]}] ;; the component and variants of the plugins
  (let [c   (when component (component-by-id st component))
        vid (if c (:variant-id c) (the-id st id))
        one (or c (first (filter #(and vid (= vid (:variant-id %))) (vals (get-in st [:data :components])))) (no "no variants there"))
        _   (when-not vid (no (:name c) " is not a variant"))
        page-id (:main-instance-page one) props (:variant-properties one)
        pos (fn [n] (or (if (int? n) (when (< -1 n (count props)) n) (d/index-of-pred props #(= (str/lower (:name %)) (str/lower n)))) (no "no property " n)))
        word (fn [n] (or (ctv/prepare-property-name n) (no "not a name: " n)))]
    (cond
      add (p/let [st (commit st page-id (clvp/generate-add-new-property (start st page-id) vid {:property-value "Value 1"}))]
            (if (string? add) (commit st page-id (clvp/generate-update-property-name (start st page-id) vid (count props) (word add))) st))
      remove (do (when-not (ctv/can-remove-property? props) (no "a variant keeps at least one property")) (commit st page-id (clvp/generate-remove-property (start st page-id) vid (pos remove))))
      rename (commit st page-id (clvp/generate-update-property-name (start st page-id) vid (pos (first rename)) (word (second rename))))
      value (do (when-not c (no "say the component that changes its value")) (set-props st page-id (:id c) value))
      :else (no "property: add, remove, rename or value"))))

;; --- links between boards

(defn- animation [a] ;; parse-animation of the plugins
  (when a
    (let [type (keyword (:type a)) base {:animation-type type :duration (:duration a) :easing (keyword (:easing a))}]
      (d/without-nils (case type :dissolve base
                             :slide (assoc base :way (keyword (:way a)) :direction (keyword (:direction a)) :offset-effect (boolean (:offsetEffect a)))
                             :push  (assoc base :direction (keyword (:direction a)))
                             (no "the animation is dissolve, slide or push"))))))

(defn- action [st a] ;; parse-action of the plugins
  (let [type (keyword (:type a)) to (when (:destination a) (the-id st (:destination a))) an (animation (:animation a))]
    (d/without-nils
     (case type
       :navigate-to {:action-type :navigate :destination to :preserve-scroll (:preserveScrollPosition a) :animation an}
       (:open-overlay :toggle-overlay)
       {:action-type type :destination to :relative-to (when (:relativeTo a) (the-id st (:relativeTo a))) :overlay-pos-type (or (keyword (:position a)) :center)
        :overlay-position (when-let [p (:manualPositionLocation a)] (gpt/point (:x p) (:y p))) :close-click-outside (:closeWhenClickOutside a) :background-overlay (:addBackgroundOverlay a) :animation an}
       :close-overlay {:action-type type :destination to :animation an}
       :previous-screen {:action-type :prev-screen}
       :open-url {:action-type type :url (ctsi/normalize-url (:url a))}
       (no "the action is navigate-to, open-overlay, toggle-overlay, close-overlay, previous-screen or open-url")))))

(defn- link [st {:keys [id event delay] :as e}] ;; addInteraction of the plugins, dwi/add-interaction
  (let [id (the-id st id) page-id (page-of st id) objects (objects-of st page-id) shape (get objects id) event (keyword (or event "click"))
        _  (when-not (ctsi/valid-event-type-for-shape? shape event) (no "not an event for " (:name shape) ": " (name event)))
        i  (-> ctsi/default-interaction (ctsi/set-event-type event shape) (d/patch-object (action st (:action e))) (cond-> (some? delay) (assoc :delay delay)))]
    (when-not (and (sm/validate ctsi/schema:interaction i) (ctsi/valid-delay? i) (ctsi/allowed-animation? (:action-type i) (get-in i [:animation :animation-type]))
                   (or (not (ctsi/has-destination i)) (ctsi/valid-destination? objects shape (:destination i))))
      (no "not a valid link: " (pr-str i)))
    (if (some #(= (d/without-nils %) (d/without-nils i)) (:interactions shape)) st ;; it is there: the same job twice changes nothing
    (let [frame (cfh/get-root-frame objects id) flows (get-in st [:data :pages-index page-id :flows])
          alone? (and (ctsi/flow-origin? [i]) (not (ctsi/flow-origin? (mapcat #(:interactions (get objects %)) (cfh/get-children-ids-with-self objects (:id frame)))))
                      (not (some #(ctsi/flow-to? (:interactions %) (:id frame)) (vals objects))) (nil? (ctp/get-frame-flow flows (:id frame))))]
      (steps (asked st id)
             [#(update-shapes % page-id [id] (fn [s] (cls/add-new-interaction s i)))
              (when (:destination i) #(update-shapes % page-id [(:destination i)] cls/show-in-viewer))
              (when alone?
                (fn [st]
                  (let [page (get-in st [:data :pages-index page-id]) flow-id (uuid/next)]
                    (commit st page-id (-> (pcb/empty-changes nil page-id) (pcb/with-page page)
                                           (pcb/set-flow flow-id {:id flow-id :name (cfh/generate-unique-name "Flow" (cfh/get-used-names (vals (:flows page))) :immediate-suffix? true) :starting-frame (:id frame)}))))))])))))

(defn- unlink [st {:keys [id index]}] ;; dwi/remove-interaction
  (let [id (the-id st id) page-id (page-of st id) now (:interactions (get (objects-of st page-id) id))]
    (when-not (and (int? index) (< -1 index (count now))) (no "index is the place of the link, from 0 to " (dec (count now))))
    (update-shapes (asked st id) page-id [id] #(update % :interactions ctsi/remove-interaction index))))

;; --- the command

(def operations
  "op -> function. Every id may be \"$name\", the `as` of an operation before."
  {"move" move "order" order "remove" remove-layers "duplicate" duplicate "set" set-values "style" style-text
   "board" (new-shape :frame) "rectangle" (new-shape :rect) "ellipse" (new-shape :circle) "text" new-text "layout" layout "group" group
   "copy" new-copy "detach" detach "component" new-component "to-variants" to-variants "combine" combine "add-variant" add-variant "property" property "link" link "unlink" unlink})

(def ^:private new-kinds #{:layers :order :texts :tokens :names})
(def ^:private allows
  "What each operation changes on purpose (kinds of guard.cljs). `asked-of` gives it only to the layers where the operation really wrote it."
  {"move" #{:layers :order :names} "order" #{:order} "remove" #{:layers :order} "duplicate" new-kinds "style" #{:texts :tokens} "layout" #{:order :tokens}
   "board" new-kinds "rectangle" new-kinds "ellipse" new-kinds "text" new-kinds "group" new-kinds "copy" (conj new-kinds :hidden :components) "detach" #{:components}
   "component" (conj new-kinds :components) "to-variants" (conj new-kinds :components) "combine" (conj new-kinds :components) "add-variant" (conj new-kinds :components) "property" #{:names :order}})

(defn- allowed-kinds [st {:keys [op] :as e}]
  (if (not= op "set")
    (or (get allows op) (get-in st [:more op :allows]))
    (let [k (set (map kebab (keys e))) any? (fn [& ks] (some k ks))]
      (cond-> #{}
        (any? :text :runs) (into #{:texts :names :tokens})
        (any? :name) (conj :names)
        (any? :hidden) (conj :hidden)
        ;; a value written by hand takes its token off, as in the page
        (seq (apply disj k [:op :id :as :name :text :hidden :x :y :parent-x :parent-y])) (conj :tokens)))))

(def ^:private attr-kinds {:name :names :content :texts :hidden :hidden :applied-tokens :tokens :component-id :components})

(defn- asked-of
  "id -> kinds that the operation `e` changed on purpose, from the changes it made itself."
  [before after e redo st]
  (let [ok   (allowed-kinds st e)
        objs (fn [data c] (get-in data [:pages-index (:page-id c) :objects]))
        put  (fn [m ids kinds] (let [ks (into #{} (filter ok) kinds)] (if (empty? ks) m (reduce #(update %1 %2 (fnil into #{}) ks) m ids))))
        m    (reduce (fn [m c]
                       (case (:type c)
                         :add-obj (put m [(:id c)] ok)
                         :del-obj (-> m (put (cfh/get-children-ids-with-self (objs before c) (:id c)) [:layers]) (put [(get-in (objs before c) [(:id c) :parent-id])] [:order]))
                         :mov-objects (-> (put m (:shapes c) [:layers :order]) (put (cons (:parent-id c) (keep #(get-in (objs before c) [% :parent-id]) (:shapes c))) [:order])
                                          (as-> m (reduce #(update %1 %2 (fnil conj #{}) :outside) m (:shapes c))))
                         :reorder-children (put m [(:parent-id c)] [:order])
                         :mod-obj (put m [(:id c)] (keep (comp attr-kinds :attr) (:operations c)))
                         m))
                     {} redo)
        id   (when (and (= "set" (:op e)) (:id e)) (the-id st (:id e)))
        k    (set (map kebab (keys e)))]
    (cond-> m
      (and id (some k [:x :y :parent-x :parent-y :rotation])) (update id (fnil conj #{}) :outside)
      (and id (some k [:width :height])) (update id (fnil into #{}) [:sizes :outside]))))

(def ^:private seen-as "Attributes of a layer -> how verify.cljs calls their differences."
  {:fills [:fill] :strokes [:stroke] :selrect [:width :height] :width [:width] :height [:height] :layout-item-h-sizing [:width-mode] :layout-item-v-sizing [:height-mode]
   :content [:text-style] :grow-type [:grow] :shapes [:layers :order] :points [] :position-data [] :touched []})
(defn- declared-of
  "id -> attributes that the operation gave on purpose; the place and size only of the layers that it named."
  [st before redo]
  (reduce (fn [m {:keys [type id page-id operations parent-id]}]
            (case type
              :mod-obj (let [was (get-in before [:pages-index page-id :objects id :applied-tokens])]
                         (update m id (fnil into #{}) (mapcat (fn [{:keys [attr val]}]
                                                                (cond (= attr :applied-tokens) (into [] (comp (filter #(not= (get was %) (get val %))) (map #(keyword (str "token-" (name %))))) (into (set (keys was)) (keys val)))
                                                                      (and (contains? #{:selrect :width :height} attr) (not (contains? (:ids st) id))) nil
                                                                      :else (get seen-as attr [attr])))) operations))
              (:mov-objects :reorder-children) (update m parent-id (fnil into #{}) [:layers :order])
              m))
          {} redo))
(defn declared-by "The same for a change of the command `edit`."
  [{:keys [width height layout tokens drop-tokens]}]
  (into #{} (mapcat identity) [(when width [:width :width-mode :token-width]) (when height [:height :height-mode :token-height])
                               (mapcat (fn [k] (let [k (keyword k)] (into [k (keyword (str "token-" (name k)))] (get seen-as k)))) (concat (keys layout) (mapcat val tokens) drop-tokens))
                               (when (or (seq tokens) (seq drop-tokens)) (let [ks (into #{} (map keyword) (concat (mapcat val tokens) drop-tokens))]
                                                                          (concat (when (some ks [:p1 :p2 :p3 :p4]) [:layout-padding]) (when (some ks [:row-gap :column-gap]) [:layout-gap]) (when (some ks [:m1 :m2 :m3 :m4]) [:layout-item-margin]) (when (ks :stroke-color) [:stroke]))))]))

(def needs-libraries #{"copy" "duplicate" "detach" "update-main" "color" "typography" "apply-typography" "tokens-from"})

(defn- followed
  "The change of a main goes to its copies before the next operation, as in the page: `:follow` of the state, (fn [before data redo]) -> [data redo components]."
  [st before n]
  (if-let [follow (:follow st)]
    (p/let [redo (vec (:redo st)) [data redo' comps] (follow before (:data st) (subvec redo n))]
      (-> st (assoc :data data :redo (into (subvec redo 0 n) redo')) (update :components (fnil into #{}) comps)))
    (p/resolved st)))

(defn run-ops
  "Runs the operations over a state (`:more` of it: the ones of more.cljs); a refusal says which one. The answer has `:asked` id -> kinds for the guard, and `:components` that changed."
  [st ops]
  (p/loop [st (assoc st :ids #{} :asked {} :components #{} :redo (vec (:redo st))) i 0 ops (seq ops)]
    (if-not ops
      st
      (let [e (first ops) before (:data st) n (count (:redo st))]
        (p/let [st (->> (p/do (let [f (or (get operations (:op e)) (get-in st [:more (:op e) :run]) (no "unknown operation " (pr-str (:op e))))]
                                (p/let [st (f st e)]
                                  (let [own (subvec (vec (:redo st)) n)]
                                    (followed (-> st (update :asked #(merge-with into % (asked-of before (:data st) e own st))) (update :declared #(merge-with into % (declared-of st before own)))) before n)))))
                        (p/merr (fn [x] (p/rejected (ex-info (str "refused: operation " (inc i) " (" (:op e) "): " (str/replace (or (ex-message x) (str x)) #"^refused: " "")) (if (ex-data x) {} {:stack (.-stack x)}) x)))))]
          (p/recur st (inc i) (next ops)))))))
