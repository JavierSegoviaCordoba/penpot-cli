;; The changes asked by hand, written as the page writes them (frontend/src/app/main/data/workspace: shapes, shape_layout,
;; transforms, tokens/application, colors). Every step is one `update-shapes` of the page: it decides which tokens are
;; dropped and what is marked as changed in a copy.
(ns penpot-cli.edit
  (:require
   [app.common.data :as d]
   [app.common.files.changes-builder :as pcb]
   [app.common.files.helpers :as cfh]
   [app.common.files.tokens :as cfo]
   [app.common.fonts :as cfnt]
   [app.common.geom.matrix :as gmt]
   [app.common.geom.point :as gpt]
   [app.common.logic.shapes :as cls]
   [app.common.types.fills :as types.fills]
   [app.common.types.modifiers :as ctm]
   [app.common.types.stroke :as stroke]
   [app.common.types.shape.layout :as ctl]
   [app.common.types.shape.radius :as ctsr]
   [app.common.types.shape.token :as ctst]
   [app.common.types.text :as txt]
   [app.common.types.token :as ctt]
   [app.common.types.typography :as cty]
   [app.main.data.style-dictionary :as sd]
   [app.main.data.tinycolor :as tinycolor]
   [clojure.set :as set]
   [cuerdas.core :as str]
   [penpot-page.attributes :as page]
   [promesa.core :as p]))

;; --- one step

;; st: {:objects :redo :frames :resize :touch-resize}
(defn step
  ([st ids f] (step st ids f nil))
  ([{:keys [objects page-id] :as st} ids f opts]
   (let [changes (cls/generate-update-shapes (pcb/empty-changes nil page-id) (vec ids) f objects (or opts {}))]
     (-> st (assoc :objects (pcb/lookup-objects changes)) (update :redo into (:redo-changes changes))))))

(defn frames [st ids] (update st :frames into (mapcat (fn [id] [id (get-in st [:objects id :parent-id])])) ids))

(defn set-text [st id text]
  (when-not (cfh/text-shape? (get-in st [:objects id])) (throw (ex-info (str "not a text: " id) {})))
  (step st [id] #(update % :content txt/change-text text)))

(defn set-hidden [st id hidden]
  (let [parent (get-in st [:objects id :parent-id])
        st     (step st [id] #(assoc % :hidden hidden) {:attrs #{:blocked :hidden}})
        objs   (:objects st)]
    ;; `fix-hug-parents-sizing`: a parent whose last seen child goes away keeps its size.
    (step st [parent]
          (fn [{:keys [id shapes] :as p}]
            (if (seq (remove (partial ctl/position-absolute? objs) shapes))
              (cond-> p
                (ctl/change-h-sizing? id objs shapes) (assoc :layout-item-h-sizing :fix)
                (ctl/change-v-sizing? id objs shapes) (assoc :layout-item-v-sizing :fix))
              p)))))

(defn set-layout [st id changes opts]
  (step st [id] #(page/update-shape-layout % changes)
        (cond-> opts (seq (:layout-padding changes)) (assoc :changed-sub-attr (set (keys (:layout-padding changes)))))))

(defn set-layout-child [{:keys [objects] :as st} id attrs opts]
  (let [st (step st [id] #(d/patch-object % attrs)
                 (cond-> opts (seq (:layout-item-margin attrs)) (assoc :changed-sub-attr (set (keys (:layout-item-margin attrs))))))
        st (step st (get-in objects [id :shapes]) (partial ctl/fix-child-sizing objects attrs) opts)]
    (step st [(get-in objects [id :parent-id])]
          (fn [parent objects] (cond-> (page/fix-parent-sizing parent objects #{id} attrs) (ctl/grid-layout? parent) (ctl/assign-cells objects)))
          (merge opts {:with-objects? true}))))

(defn set-size [st id {:keys [width height touch?]}]
  (let [shape (get-in st [:objects id]) {w :width h :height} (:selrect shape) kind (if touch? :resize :token-resize)
        ;; Width and height can be asked one after the other: they are one change of size.
        {:keys [width height]} (merge (get-in st [kind id :asked]) (d/without-nils {:width width :height height}))]
    (assoc-in st [kind id]
              {:asked {:width width :height height}
               :modifiers (ctm/resize-modifiers (gpt/point (/ (or width w) w) (/ (or height h) h)) (first (:points shape))
                                                (:transform shape (gmt/matrix)) (:transform-inverse shape (gmt/matrix)))})))

(defn resize-by-hand
  "`resize` of the plugins: a layer that fills or hugs becomes fixed first."
  [{:keys [objects] :as st} id size]
  (let [shape (get objects id)
        layout? (or (ctl/any-layout-immediate-child? objects shape) (ctl/any-layout? shape))
        sizing (cond-> {}
                 (and layout? (:width size) (not= (:layout-item-h-sizing shape) :fix)) (assoc :layout-item-h-sizing :fix)
                 (and layout? (:height size) (not= (:layout-item-v-sizing shape) :fix)) (assoc :layout-item-v-sizing :fix))]
    (-> (cond-> st (seq sizing) (set-layout id sizing nil))
        (set-size id (assoc size :touch? true)))))

;; --- tokens

(defn token-values
  "All the active tokens of `file` with their values, as the page resolves them (Style Dictionary)."
  [file source]
  (let [data   (:data file)
        lib    (cfo/get-tokens-lib (:data source))
        status (cfo/get-tokens-status data)]
    (when-not (and lib status) (throw (ex-info "the file has no tokens" {})))
    (sd/resolve-tokens (cfo/get-tokens-in-active-sets status lib))))

(defn- installed-fonts
  "Family -> font, of all the fonts that the page offers: its own one, the ones of Google and the ones of the team (`fonts-fetched` of the page)."
  [team]
  (let [custom (for [[id vs] (group-by :font-id team)]
                 {:id (str "custom-" id) :family (:font-family (first vs))
                  :variants (->> vs (sort-by (fn [v] [(:font-weight v) (if (= "normal" (:font-style v)) 1 2)]))
                                 (mapv (fn [v] {:id (str (:font-style v) "-" (:font-weight v)) :weight (str (:font-weight v)) :style (:font-style v)})))})]
    (into {} (map (fn [f] [(str/lower (:family f)) (select-keys f [:id :family :variants])])) (concat cfnt/catalog cfnt/local-fonts custom))))

(defn known-fonts
  "Family -> font id and variants: the ones the texts of the files use, then the ones the page offers."
  ([files team]
   (reduce-kv (fn [m k font] (cond-> m (or (nil? (get m k)) (= (:id font) (:id (get m k)))) (assoc k font))) (known-fonts files) (installed-fonts team)))
  ([files]
  (reduce (fn [m n] (cond-> m
                      (and (:font-id n) (:font-family n))
                      (-> (assoc-in [(str/lower (:font-family n)) :id] (:font-id n))
                          (update-in [(str/lower (:font-family n)) :variants] (fnil conj #{}) {:id (:font-variant-id n) :weight (:font-weight n) :style (:font-style n)}))))
          {}
          (for [f files page (vals (get-in f [:data :pages-index])) s (vals (:objects page)) :when (cfh/text-shape? s)
                n (tree-seq :children :children (:content s))] n))))

(defn- merge-text [shape attrs-fn]
  (txt/update-text-content shape #(or (txt/is-text-node? %) (txt/is-paragraph-node? %))
                           (fn [node _] (-> node (d/txt-merge (attrs-fn node)) (cty/remove-typography-from-node))) nil))

(defn- font-attrs [fonts family]
  (let [name (str/trim (first family) #"[\"']")]
    (or (get fonts (str/lower name)) (throw (ex-info (str "refused: no font \"" name "\" in this Penpot") {})))))

(defn- closest [fonts node weight style]
  (let [font (some #(when (= (:id %) (:font-id node)) %) (vals fonts))
        v    (cfnt/closest-variant (vec (:variants font)) weight style)]
    (when-not v (throw (ex-info (str "refused: weight without a variant: " (:font-family node) " " weight) {}))) v))

(defn- typography [shape fonts {:keys [font-size font-family font-weight letter-spacing text-case text-decoration line-height]}]
  (let [family (when font-family (let [n (str/trim (first font-family) #"[\"']")] {:font-id (:id (font-attrs fonts font-family)) :font-family n}))
        weight (when font-weight (ctt/valid-font-weight-variant font-weight))]
    (cond-> shape
      (number? font-size)      (merge-text (constantly {:font-size (str font-size)}))
      family                   (merge-text (constantly family))
      weight                   (merge-text (fn [node] (let [v (closest fonts node (:weight weight) (:style weight))]
                                                        (merge weight {:font-weight (:weight weight) :font-style (:style weight) :font-variant-id (:id v)}))))
      (number? letter-spacing) (merge-text (constantly {:letter-spacing (str letter-spacing)}))
      (string? text-case)      (merge-text (constantly {:text-transform text-case}))
      (string? text-decoration) (merge-text (constantly {:text-decoration (if (= text-decoration "strike-through") "line-through" text-decoration)}))
      (number? line-height)    (merge-text (constantly {:line-height line-height})))))

(defn put-value
  "The value of a token in the attributes `attrs` of a layer, without marking the layer as changed (the token already does)."
  [st id type value attrs fonts]
  (let [opts  {:ignore-touched true}
        has?  (fn [ks] (seq (set/intersection attrs ks)))
        pos   (when (number? value) (max 0 value))
        shape (get-in st [:objects id])]
    (cond-> st
      (has? #{:fill})
      (step [id] (let [c (or (page/value->color value) (throw (ex-info (str "not a colour: " value) {})))
                       fill {:fill-color (:color c) :fill-opacity (:opacity c)}
                       put  (fn [x] (update x :fills types.fills/assoc 0 fill))]
                   (if (cfh/text-shape? shape)
                     (fn [s] (-> s (dissoc :fills) (d/update-when :content #(txt/transform-nodes (some-fn txt/is-text-node? txt/is-paragraph-node?) put %))))
                     put)) opts)
      (has? #{:stroke-color}) (step [id] #(page/update-shape-stroke-color % 0 (page/value->color value)) (assoc opts :changed-sub-attr [:stroke-color]))
      (has? ctt/border-radius-keys) (step [id] #(ctsr/set-radius-for-corners % (set/intersection attrs ctt/border-radius-keys) pos) (assoc opts :attrs ctt/border-radius-keys))
      (has? ctt/stroke-width-keys)
      (step [id] (fn [s] (let [side (stroke/materialize-stroke-side-widths (first (:strokes s)) (set/intersection attrs ctt/stroke-width-keys) pos)]
                           (if (seq (:strokes s)) (update s :strokes #(into [side] (rest %))) (assoc s :strokes [side])))) (assoc opts :attrs [:strokes]))
      (has? ctt/opacity-keys) (step [id] #(assoc % :opacity value) opts)
      (has? ctt/shadow-keys) (step [id] #(assoc % :shadow (page/value->shadow value)) (assoc opts :attrs [:shadow]))
      (has? #{:p1 :p2 :p3 :p4}) (set-layout id {:layout-padding (zipmap (set/intersection attrs #{:p1 :p2 :p3 :p4}) (repeat pos))} opts)
      (has? #{:m1 :m2 :m3 :m4}) (set-layout id {:layout-item-margin (zipmap (set/intersection attrs #{:m1 :m2 :m3 :m4}) (repeat value))} opts)
      (has? #{:row-gap :column-gap}) (set-layout id {:layout-gap (zipmap (set/intersection attrs #{:row-gap :column-gap}) (repeat pos))} opts)
      (has? #{:layout-item-min-w :layout-item-max-w :layout-item-min-h :layout-item-max-h})
      (set-layout-child id (zipmap (set/intersection attrs #{:layout-item-min-w :layout-item-max-w :layout-item-min-h :layout-item-max-h}) (repeat pos)) opts)
      (has? #{:width :height}) (set-size id (zipmap (set/intersection attrs #{:width :height}) (repeat value)))
      (has? #{:typography}) (step [id] #(typography % fonts value) opts)
      (has? #{:font-size :font-family :font-weight :letter-spacing :line-height :text-case :text-decoration})
      (step [id] #(typography % fonts {(first attrs) value}) opts))))

;; --- a value that is not the one of its token any more

(defn- close? [a b] (let [n #(cond (number? %) % (and (string? %) (re-matches #"-?[0-9.]+(px)?" %)) (js/parseFloat %) :else nil) x (n a) y (n b)]
                      (if (and x y) (< (abs (- x y)) 0.051) (= (some-> a clj->js str str/lower) (some-> b clj->js str str/lower)))))
(defn- painted? [value fill] (let [c (page/value->color value)] (or (nil? c) (and (close? (:color c) (:fill-color fill)) (close? (or (:opacity c) 1) (or (:fill-opacity fill) 1))))))
(def ^:private font-attrs-of [:font-size :font-family :font-weight :font-style :letter-spacing :line-height :text-transform :text-decoration])

(defn stale
  "The attributes of a layer whose value is not the one that their token has now."
  [shape tokens fonts]
  (let [words (filter #(string? (:text %)) (tree-seq :children :children (:content shape))) fixed? #(#{nil :fix} (get shape %))
        looks (fn [value] (let [w (filter :text (tree-seq :children :children (:content (typography shape fonts value))))] (every? true? (map (fn [a b] (every? #(or (nil? (get b %)) (close? (get a %) (get b %))) font-attrs-of)) words w))))]
    (into []
          (keep (fn [[attr name]]
                  (let [v (:resolved-value (get tokens name))
                        ok (if (nil? v) true
                             (case attr
                               :fill (if (cfh/text-shape? shape) (every? #(painted? v (first (:fills %))) words) (painted? v (first (:fills shape))))
                               :stroke-color (let [s (first (:strokes shape))] (painted? v {:fill-color (:stroke-color s) :fill-opacity (:stroke-opacity s)}))
                               (:r1 :r2 :r3 :r4 :opacity :layout-item-min-w :layout-item-max-w :layout-item-min-h :layout-item-max-h) (or (nil? (get shape attr)) (close? v (get shape attr)))
                               (:p1 :p2 :p3 :p4) (close? v (get-in shape [:layout-padding attr] 0)) (:m1 :m2 :m3 :m4) (close? v (get-in shape [:layout-item-margin attr] 0))
                               (:row-gap :column-gap) (close? v (get-in shape [:layout-gap attr] 0))
                               :width (or (not (fixed? :layout-item-h-sizing)) (< (abs (- v (:width shape))) 0.5)) :height (or (not (fixed? :layout-item-v-sizing)) (< (abs (- v (:height shape))) 0.5))
                               :stroke-width (close? v (:stroke-width (first (:strokes shape))))
                               :shadow (let [part (fn [l] (mapv (fn [x] (update (select-keys x [:style :offset-x :offset-y :blur :spread]) :color (juxt :color :opacity)) ) l)) a (map part [(page/value->shadow v)]) b (map part [(:shadow shape)])]
                                         (and (= (count (first a)) (count (first b))) (every? true? (map (fn [x y] (and (every? #(close? (get x %) (get y %)) [:style :offset-x :offset-y :blur :spread]) (every? true? (map close? (:color x) (:color y))))) (first a) (first b)))))
                               :typography (looks v)
                               (:font-size :font-family :font-weight :letter-spacing :line-height :text-case :text-decoration) (looks {attr v})
                               true))]
                    (when-not ok attr))))
          (:applied-tokens shape))))

(defn set-token [st id name attrs tokens fonts]
  (let [token (or (get tokens name) (throw (ex-info (str "refused: no active token " name) {})))
        value (:resolved-value token)
        attrs (set (map keyword attrs))
        gone  (cond (ctt/typography-token-keys (:type token)) ctt/typography-keys (ctt/typography-keys (:type token)) ctt/typography-token-keys)]
    (when (or (nil? value) (seq (:errors token))) (throw (ex-info (str "refused: token without a value: " name) {})))
    (when-not (ctt/any-appliable-attr-for-shape? attrs (get-in st [:objects id :type]) (get-in st [:objects id :layout]))
      (throw (ex-info (str name " cannot be used there: " attrs) {})))
    (-> st
        (step [id] (fn [s] (cond-> s
                             gone (update :applied-tokens #(apply dissoc % gone))
                             :always (update :applied-tokens merge (cfo/attributes-map attrs token)))))
        (put-value id (:type token) value attrs fonts))))

(defn with-values
  "The layers `ids` with the value that each of their tokens has in `tokens`, only where it is not the one of `was`:
  what a change of theme does in the page. The names of the tokens stay."
  [page-id objects ids tokens was fonts]
  (reduce (fn [st id]
            (reduce (fn [st [name attrs]]
                      (let [{v :resolved-value type :type} (get tokens name)]
                        (cond-> st (and (some? v) (not= v (:resolved-value (get was name)))) (put-value id type v (into #{} (map key) attrs) fonts))))
                    st (group-by val (get-in objects [id :applied-tokens]))))
          {:page-id page-id :objects objects :redo [] :frames #{} :resize nil :token-resize nil}
          ids))

(defn drop-tokens [st id attrs]
  (step st [id] (fn [s] (update s :applied-tokens #(when % (apply dissoc % (map keyword attrs)))))))

(defn- keywords [m] (into {} (map (fn [[k v]] [k (cond (string? v) (keyword v) (map? v) (keywords v) :else v)])) m))
(def ^:private child-keys #{:layout-item-h-sizing :layout-item-v-sizing :layout-item-margin :layout-item-margin-type :layout-item-absolute :layout-item-z-index
                            :layout-item-align-self :layout-item-min-w :layout-item-max-w :layout-item-min-h :layout-item-max-h})

(def layout-keys
  "What `layout` may have: the ones compared with the page."
  #{:layout-padding :layout-gap :layout-item-h-sizing :layout-item-v-sizing :layout-item-margin})

(defn apply-edits
  "`edits` of one page: {:id :text :hidden :width :height :layout {…} :tokens {name [attributes]} :drop-tokens [attributes]}"
  [page-id objects edits tokens fonts]
  (reduce (fn [st {:keys [id text hidden width height layout] :as e}]
            (when-not (get objects id) (throw (ex-info (str "refused: no layer " id) {})))
            (let [layout (keywords layout)
                  ;; As the plugins do: the kind of padding or margin (all sides or in pairs) comes from its values.
                  shape  (get objects id)
                  layout (cond-> layout
                           (:layout-padding layout) (assoc :layout-padding-type (ctl/padding-type-for (merge (:layout-padding shape) (:layout-padding layout))))
                           (:layout-item-margin layout) (assoc :layout-item-margin-type (ctl/margin-type-for (merge (:layout-item-margin shape) (:layout-item-margin layout)))))
                  child (select-keys layout child-keys) own (apply dissoc layout child-keys)]
              (as-> st st
                (cond-> st
                  (some? text)     (set-text id text)
                  (some? hidden)   (set-hidden id hidden)
                  (seq own)        (set-layout id own nil)
                  (seq child)      (set-layout-child id child nil)
                  (seq (:drop-tokens e)) (drop-tokens id (:drop-tokens e)))
                (reduce (fn [st [name attrs]] (set-token st id (if (keyword? name) (subs (str name) 1) name) attrs tokens fonts)) st (:tokens e))
                (cond-> st (or width height) (resize-by-hand id (d/without-nils {:width width :height height})))
                (frames st [id]))))
          {:page-id page-id :objects objects :redo [] :frames #{} :resize nil :token-resize nil}
          edits))
