;; What a copy says of itself, and the same layers of it when it has another variant or another component. Reads only.
(ns penpot-cli.related
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.logic.variants :as clv]
   [app.common.types.component :as ctk]
   [app.common.types.container :as ctn]
   [app.common.types.file :as ctf]
   [penpot-cli.page-ids :as page-ids]))

(defn- in-swapped? "Whether a layer is inside of a swapped piece of the copy `root-id`, or is one: Penpot takes it whole to the new copy, with its id." [objects root-id id]
  (some #(ctk/get-swap-slot (get objects %)) (take-while #(not= root-id %) (cons id (cfh/get-parent-ids objects id)))))

(defn layers
  "{place {:now a layer of the copy, :main the one that it follows}}. The place is the one that Penpot gives a layer when it changes the variant: the names and
  the kinds of what is around it, in the component and not in the copy."
  [libs page root-id]
  (let [objects (:objects page) box (ctn/make-container page :page) root (get objects root-id)
        base    (ctf/find-remote-shape box libs root {:with-context? true}) mains (:objects (:container (meta base)))
        places  (when base (into {} (map (juxt :id :shape-path)) (#'clv/add-unique-path (reverse (cfh/get-children-with-self mains (:id base))) mains (:id base))))]
    (into {} (keep (fn [s]
                     (when-not (in-swapped? objects root-id (:id s))
                       (when-let [main (#'clv/find-shape-ref-child-of box libs s (:id base))]
                         (when-let [place (get places (:id main))] [place {:now s :main main}])))))
          (when base (cfh/get-children-with-self objects root-id)))))

;; --- its tokens

(def ^:private letters
  {:font-family [:font-family] :font-size [:font-size] :font-weight [:font-weight :font-style] :letter-spacing [:letter-spacing] :line-height [:line-height] :text-case [:text-transform]
   :text-decoration [:text-decoration] :typography [:font-family :font-size :font-weight :font-style :letter-spacing :line-height :text-transform :text-decoration]})
(defn- in-the-words "The values of some attributes in the pieces of a text." [s attrs]
  (into #{} (comp (filter :text) (map #(select-keys % attrs))) (tree-seq :children :children (:content s))))

(defn- value-of "What a layer has where the token of `attr` puts its value." [s attr]
  (case attr
    (:width :height) (get-in s [:selrect attr])
    :fill (if (cfh/text-shape? s) (in-the-words s [:fills]) (:fills s))
    :stroke-color (mapv (juxt :stroke-color :stroke-opacity) (:strokes s))
    (:stroke-width :stroke-width-top :stroke-width-right :stroke-width-bottom :stroke-width-left) (mapv attr (:strokes s))
    (:p1 :p2 :p3 :p4) (get-in s [:layout-padding attr])
    (:m1 :m2 :m3 :m4) (get-in s [:layout-item-margin attr])
    (:row-gap :column-gap) (get-in s [:layout-gap attr])
    :shadow (mapv #(dissoc % :id) (:shadow s))
    (if-let [attrs (letters attr)] (in-the-words s attrs) (get s attr))))
(defn- same? [a b] (if (and (number? a) (number? b)) (< (abs (- a b)) 0.01) (= a b)))

(defn- tokens-lost
  "The tokens that the copy gave to a layer and that it does not have any more: {attribute {:token :put?}}. As with any other thing that a person writes in a copy,
  the new component wins where it is not as the one of before. `:put?`: its value went too."
  [{was :now was-main :main} {:keys [now main]}]
  (into {} (keep (fn [[attr token]]
                   (when (and (not= token (get-in was-main [:applied-tokens attr])) (not= token (get-in now [:applied-tokens attr]))
                              (= (get-in was-main [:applied-tokens attr]) (get-in main [:applied-tokens attr]))
                              (same? (value-of was-main attr) (value-of main attr)))
                     [attr {:token token :put? (not (same? (value-of was attr) (value-of now attr)))}])))
        (:applied-tokens was)))

;; --- the data of the plugins

(defn- data-lost "What the plugins kept in a layer of the copy, and not in its component: {space {key value}}." [ids {was :now was-main :main} {:keys [now]}]
  (reduce (fn [m [space key value]] (assoc-in m [space key] value)) {}
          (for [[space kept] (:plugin-data was) [key value] kept
                :let [value (page-ids/renamed ids value)]
                :when (and (not= (get kept key) (get-in was-main [:plugin-data space key])) (not= value (get-in now [:plugin-data space key])))]
            [space key value])))

(defn lost
  "What the layers of a copy lost with another variant or component, by the id of now: {id {:tokens :data}}. `was` and `now`: its `layers`."
  [was now]
  (let [both (for [[place a] was :let [b (get now place)] :when b] [a b])
        ids  (into {} (map (fn [[a b]] [(:id (:now a)) (:id (:now b))])) both)]
    (into {} (keep (fn [[a b]] (let [tokens (tokens-lost a b) data (data-lost ids a b)]
                                 (when (or (seq tokens) (seq data)) [(:id (:now b)) {:tokens tokens :data data}]))))
          both)))

;; --- its order

(defn out-of-order
  "{id [children]} of the layers of a copy whose pieces are not in the order of its component. `main-of`: a layer -> the one of the component in whose place it is."
  [layers objects main-of]
  (into {} (keep (fn [[_ {:keys [now main]}]]
                   (let [at (into {} (map-indexed (fn [i id] [id i])) (:shapes main)) kids (:shapes now)
                         place (into {} (map (fn [id] [id (at (:id (main-of (get objects id))))])) kids)
                         right (vec (sort-by place kids))]
                     (when (and (every? place kids) (apply distinct? nil (vals place)) (not= right (vec kids))) [(:id now) right]))))
        layers))

;; --- the name of its place

(defn given-name "The name of a copy when it is not the one of its component." [libs s]
  (let [data (get-in libs [(:component-file s) :data]) c (get-in data [:components (:component-id s)])]
    (when (not= (:name s) (:name (when c (ctf/get-component-root data c)))) (:name s))))
