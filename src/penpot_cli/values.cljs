;; The values of the tokens and the fonts, which layers have an old one, and a page in memory with the values of another theme (for the pictures).
(ns penpot-cli.values
  (:require
   [beicon.v2.core :as rx]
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
   [promesa.core :as p]))

;; --- copied from the page

(defn fix-parent-sizing
  [parent objects ids-set changes]

  (let [auto-width? (ctl/auto-width? parent)
        auto-height? (ctl/auto-height? parent)
        grid? (ctl/grid-layout? parent)
        col? (and (not grid?) (ctl/col? parent))
        row? (and (not grid?) (ctl/row? parent))

        all-children
        (->> parent :shapes
             (map (d/getf objects))
             (map (fn [shape]
                    (if (contains? ids-set (:id shape))
                      (d/deep-merge shape changes)
                      shape)))
             (remove ctl/position-absolute?))]

    (cond-> parent
      ;; Grid layout and parent is hug if any children is fill on that axis
      ;; change parent to fixed
      (and grid? auto-width? (some ctl/fill-width? all-children))
      (assoc :layout-item-h-sizing :fix)

      (and grid? auto-height? (some ctl/fill-height? all-children))
      (assoc :layout-item-v-sizing :fix)

      ;; Col layout and parent is hug-width if all children are fill-width
      ;; change parent to fixed
      (and col? auto-width? (every? ctl/fill-width? all-children))
      (assoc :layout-item-h-sizing :fix)

      ;; Col layout and parent is hug-height if any children is fill-height
      ;; change parent to fixed
      (and col? auto-height? (some ctl/fill-height? all-children))
      (assoc :layout-item-v-sizing :fix)

      ;; Row layout and parent is hug-width if any children is fill-width
      ;; change parent to fixed
      (and row? auto-width? (some ctl/fill-width? all-children))
      (assoc :layout-item-h-sizing :fix)

      ;; Row layout and parent is hug-height if all children are fill-height
      ;; change parent to fixed
      (and row? auto-height? (every? ctl/fill-height? all-children))
      (assoc :layout-item-v-sizing :fix))))

(defn update-shape-layout
  "Patch the layout attributes of `shape` with `changes`. A padding always
  keeps its four sides: after patching, a missing or nil side becomes 0."
  [shape changes]
  (let [shape (d/patch-object shape changes)]
    (cond-> shape
      (map? (:layout-padding shape))
      (update :layout-padding #(merge {:p1 0 :p2 0 :p3 0 :p4 0}
                                      (d/without-nils %))))))

(def ^:private stroke-style-attrs
  [:stroke-style
   :stroke-alignment
   :stroke-width
   :stroke-dash
   :stroke-gap
   :stroke-width-top
   :stroke-width-right
   :stroke-width-bottom
   :stroke-width-left
   :stroke-cap-start
   :stroke-cap-end
   :hidden])

(defn- build-stroke-style-attrs
  [stroke]
  (let [attrs (select-keys stroke stroke-style-attrs)]
    (cond-> attrs
      (not (contains? attrs :stroke-width))
      (assoc :stroke-width 1)

      (not (contains? attrs :stroke-style))
      (assoc :stroke-style :solid)

      (not (contains? attrs :stroke-alignment))
      (assoc :stroke-alignment :inner)

      :always
      (d/without-nils))))

(defn update-shape-stroke-color
  "Given a shape, update color attributes on the stroke on the specified
  `position`; if no stroke is found a new empty stroke is created."
  [shape position color]
  (update shape :strokes
          (fn [strokes]
            (let [stroke (if (nil? strokes)
                           (build-stroke-style-attrs nil)
                           (build-stroke-style-attrs (get strokes position)))
                  stroke (cond-> (build-stroke-style-attrs stroke)
                           (contains? color :color)
                           (assoc :stroke-color (:color color))

                           (contains? color :ref-id)
                           (assoc :stroke-color-ref-id (:ref-id color))

                           (contains? color :ref-file)
                           (assoc :stroke-color-ref-file (:ref-file color))

                           (contains? color :gradient)
                           (assoc :stroke-color-gradient (:gradient color))

                           (contains? color :opacity)
                           (assoc :stroke-opacity (:opacity color))

                           (contains? color :image)
                           (assoc :stroke-image (:image color))

                           :always
                           (d/without-nils))]
              (if (nil? strokes)
                [stroke]
                (assoc strokes position stroke))))))

(defn value->color
  "Transform a token color value into penpot color data structure"
  [color]
  (when-let [tc (tinycolor/valid-color color)]
    (let [hex (tinycolor/->hex-string tc)
          opacity (tinycolor/alpha tc)]
      {:color hex :opacity opacity})))

(defn value->shadow
  "Transform a token shadow value into penpot shadow data structure"
  [value]
  (mapv (fn [{:keys [offset-x offset-y blur spread color inset]}]
          {:id (random-uuid)
           :hidden false
           :offset-x offset-x
           :offset-y offset-y
           :blur (cond-> blur (number? blur) (max 0))
           :color (value->color color)
           :spread spread
           :style
           (case inset
             true :inner-shadow
             :drop-shadow)})
        value))

;; --- one step

;; st: {:objects :redo :frames :resize :touch-resize}
(defn step
  ([st ids f] (step st ids f nil))
  ([{:keys [objects page-id] :as st} ids f opts]
   (let [changes (cls/generate-update-shapes (pcb/empty-changes nil page-id) (vec ids) f objects (or opts {}))]
     (-> st (assoc :objects (pcb/lookup-objects changes)) (update :redo into (:redo-changes changes))))))

(defn set-layout [st id changes opts]
  (step st [id] #(update-shape-layout % changes)
        (cond-> opts (seq (:layout-padding changes)) (assoc :changed-sub-attr (set (keys (:layout-padding changes)))))))

(defn set-layout-child [{:keys [objects] :as st} id attrs opts]
  (let [st (step st [id] #(d/patch-object % attrs)
                 (cond-> opts (seq (:layout-item-margin attrs)) (assoc :changed-sub-attr (set (keys (:layout-item-margin attrs))))))
        st (step st (get-in objects [id :shapes]) (partial ctl/fix-child-sizing objects attrs) opts)]
    (step st [(get-in objects [id :parent-id])]
          (fn [parent objects] (cond-> (fix-parent-sizing parent objects #{id} attrs) (ctl/grid-layout? parent) (ctl/assign-cells objects)))
          (merge opts {:with-objects? true}))))

(defn set-size [st id {:keys [width height touch?]}]
  (let [shape (get-in st [:objects id]) {w :width h :height} (:selrect shape) kind (if touch? :resize :token-resize)
        ;; Width and height can be asked one after the other: they are one change of size.
        {:keys [width height]} (merge (get-in st [kind id :asked]) (d/without-nils {:width width :height height}))]
    (assoc-in st [kind id]
              {:asked {:width width :height height}
               :modifiers (ctm/resize-modifiers (gpt/point (/ (or width w) w) (/ (or height h) h)) (first (:points shape))
                                                (:transform shape (gmt/matrix)) (:transform-inverse shape (gmt/matrix)))})))

;; --- tokens

(defn token-values
  "All the active tokens of `file` with their values, as the page resolves them (Style Dictionary). A promise."
  [file source]
  (let [data   (:data file)
        lib    (cfo/get-tokens-lib (:data source))
        status (cfo/get-tokens-status data)]
    (when-not (and lib status) (throw (ex-info "the file has no tokens" {})))
    (p/create (fn [ok no] (->> (sd/resolve-tokens (cfo/get-tokens-in-active-sets status lib)) (rx/take 1) (rx/subs! ok no))))))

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
      (step [id] (let [c (or (value->color value) (throw (ex-info (str "not a colour: " value) {})))
                       fill {:fill-color (:color c) :fill-opacity (:opacity c)}
                       put  (fn [x] (update x :fills types.fills/assoc 0 fill))]
                   (if (cfh/text-shape? shape)
                     (fn [s] (-> s (dissoc :fills) (d/update-when :content #(txt/transform-nodes (some-fn txt/is-text-node? txt/is-paragraph-node?) put %))))
                     put)) opts)
      (has? #{:stroke-color}) (step [id] #(update-shape-stroke-color % 0 (value->color value)) (assoc opts :changed-sub-attr [:stroke-color]))
      (has? ctt/border-radius-keys) (step [id] #(ctsr/set-radius-for-corners % (set/intersection attrs ctt/border-radius-keys) pos) (assoc opts :attrs ctt/border-radius-keys))
      (has? ctt/stroke-width-keys)
      (step [id] (fn [s] (let [side (stroke/materialize-stroke-side-widths (first (:strokes s)) (set/intersection attrs ctt/stroke-width-keys) pos)]
                           (if (seq (:strokes s)) (update s :strokes #(into [side] (rest %))) (assoc s :strokes [side])))) (assoc opts :attrs [:strokes]))
      (has? ctt/opacity-keys) (step [id] #(assoc % :opacity value) opts)
      (has? ctt/shadow-keys) (step [id] #(assoc % :shadow (value->shadow value)) (assoc opts :attrs [:shadow]))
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

(defn- painted? [value fill] (let [c (value->color value)] (or (nil? c) (and (close? (:color c) (:fill-color fill)) (close? (or (:opacity c) 1) (or (:fill-opacity fill) 1))))))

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
                               :shadow (let [part (fn [l] (mapv (fn [x] (update (select-keys x [:style :offset-x :offset-y :blur :spread]) :color (juxt :color :opacity)) ) l)) a (map part [(value->shadow v)]) b (map part [(:shadow shape)])]
                                         (and (= (count (first a)) (count (first b))) (every? true? (map (fn [x y] (and (every? #(close? (get x %) (get y %)) [:style :offset-x :offset-y :blur :spread]) (every? true? (map close? (:color x) (:color y))))) (first a) (first b)))))
                               :typography (looks v)
                               (:font-size :font-family :font-weight :letter-spacing :line-height :text-case :text-decoration) (looks {attr v})
                               true))]
                    (when-not ok attr))))
          (:applied-tokens shape))))

(defn- in-order "The tokens of a layer, always in the same order: a typography first, as a token of only its size goes over it." [applied]
  (sort-by (fn [[_ attrs]] (let [l (sort (map (comp name key) attrs))] [(if (some #{"typography"} l) 0 1) (first l)])) (group-by val applied)))

(defn with-values
  "The layers `ids` with the value that each of their tokens has in `tokens`, only where it is not the one of `was`:
  what a change of theme does in the page. The names of the tokens stay."
  [page-id objects ids tokens was fonts]
  (reduce (fn [st id]
            (reduce (fn [st [name attrs]]
                      (let [{v :resolved-value type :type} (get tokens name)]
                        (cond-> st (and (some? v) (not= v (:resolved-value (get was name)))) (put-value id type v (into #{} (map key) attrs) fonts))))
                    st (in-order (get-in objects [id :applied-tokens]))))
          {:page-id page-id :objects objects :redo [] :frames #{} :resize nil :token-resize nil}
          ids))

(defn backgrounds "update-canvas-background: the pages whose colour is not the one of its token." [data now]
  (into [] (keep (fn [[id p]] (let [c (some-> (get-in now [(:background-token p) :resolved-value]) value->color :color)]
                                (when (and c (not= c (:background p))) {:type :mod-page :id id :background c :background-token (:background-token p)})))) (:pages-index data)))

(defn stale-layers "page-id -> ids of the layers with a value that is not the one of their token any more." [data now fonts]
  (into {} (keep (fn [[page-id {:keys [objects]}]] (let [l (into [] (comp (filter #(seq (:applied-tokens %))) (filter #(seq (stale % now fonts))) (map :id)) (vals objects))] (when (seq l) [page-id l]))))
        (:pages-index data)))
