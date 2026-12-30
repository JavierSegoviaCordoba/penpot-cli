;; What each operation changes on purpose, for the guard (guard.cljs) and for `verify`: read from the changes that the page made.
(ns penpot-cli.asked
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.uuid :as uuid]
   [cuerdas.core :as str]))

(def ^:private all #{:layers :links :order :texts :names :hidden :components :tokens :sizes :outside})
(defn kebab [k] (keyword (str/kebab (name k))))
(defn- the-id [st v] (cond (uuid? v) v (get-in st [:names v]) (uuid/uuid (str (get-in st [:names v]))) (and (string? v) (re-matches uuid/regex v)) (uuid/uuid v)))

(def ^:private new-kinds #{:layers :order :texts :tokens :names})
(def ^:private allows
  "What each operation changes on purpose (kinds of guard.cljs). `asked-of` gives it only to the layers where the operation really wrote it."
  {"move" #{:layers :order :names} "order" #{:order} "remove" #{:layers :order} "duplicate" new-kinds "style" #{:texts :tokens} "layout" #{:order :tokens}
   "board" new-kinds "rectangle" new-kinds "ellipse" new-kinds "text" new-kinds "group" new-kinds "copy" (conj new-kinds :hidden :components) "detach" #{:components}
   "component" (conj new-kinds :components) "to-variants" (conj new-kinds :components) "combine" (conj new-kinds :components) "add-variant" (conj new-kinds :components) "property" #{:names :order}
   "track" #{:order :layers} "cell" #{:order} "mask" new-kinds "boolean" new-kinds "path" new-kinds "svg" new-kinds "color" #{:tokens} "typography" #{:tokens} "apply-typography" #{:tokens}
   "edit-component" #{:names :components} "update-main" (conj new-kinds :hidden :components) "swap" all "replace" all "follow-again" #{} "switch" all "reset" all 
   ;; nobody says what a script does: what it can lose (words, tokens, links, what is seen, components) needs `--allow`
   "script" #{:layers :order :names}})

(defn- allowed-kinds [st {:keys [op] :as e}]
  (if (not= op "set")
    (get allows op #{})
    (let [k (set (map kebab (keys e))) any? (fn [& ks] (some k ks))]
      (cond-> #{}
        (any? :text :runs) (into #{:texts :names :tokens})
        (any? :name) (conj :names)
        (any? :hidden) (conj :hidden)
        ;; a value written by hand takes its token off, as in the page
        (seq (apply disj k [:op :id :as :name :text :hidden :x :y :parent-x :parent-y])) (conj :tokens)))))

(def ^:private attr-kinds {:name :names :content :texts :hidden :hidden :applied-tokens :tokens :component-id :components})

(defn asked-of
  "id -> kinds that the operation `e` changed on purpose, from the changes it made itself."
  [before after e redo st]
  (let [ok   (allowed-kinds st e)
        objs (fn [data c] (get-in data [:pages-index (:page-id c) :objects]))
        put  (fn [m ids kinds] (let [ks (into #{} (filter ok) kinds)] (if (empty? ks) m (reduce #(update %1 %2 (fnil into #{}) ks) m ids))))
        m    (reduce (fn [m c]
                       (case (:type c)
                         :add-obj (put m [(:id c)] ok)
                         :del-obj (-> m (put (cfh/get-children-ids-with-self (objs before c) (:id c)) [:layers :components]) (put [(get-in (objs before c) [(:id c) :parent-id])] [:order]))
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
(defn declared-of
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

