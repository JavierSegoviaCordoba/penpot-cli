;; Reading a file in words: its layers as a tree, one layer whole, its components, its tokens. Nothing here writes.
(ns penpot-cli.read
  (:require
   [app.common.data :as d]
   [app.common.files.helpers :as cfh]
   [app.common.path-names :as cpn]
   [app.common.types.component :as ctk]
   [app.common.types.tokens-lib :as ctob]
   [app.common.uuid :as uuid]
   [clojure.walk :as walk]
   [cuerdas.core :as str]))

(defn- no [& xs] (throw (ex-info (str "refused: " (apply str xs)) {})))
(defn- n [x] (when (number? x) (/ (js/Math.round (* 100 x)) 100)))
(defn way "The names down to a layer." [objects id]
  (apply str (interpose " > " (map #(:name (get objects %)) (concat (reverse (butlast (cfh/get-parent-ids objects id))) [id])))))

(defn- words [shape] (when (cfh/text-shape? shape) (str/join "\n" (map (fn [p] (apply str (map :text (:children p)))) (mapcat :children (:children (:content shape)))))))
(defn- owners "component id -> its library and itself" [file libs]
  (into {} (for [l (cons file libs) c (vals (get-in l [:data :components]))] [(:id c) [l c]])))
(defn- full [c] (cpn/merge-path-item (:path c) (:name c)))
(defn- variant [c] (when-let [ps (seq (:variant-properties c))] (into {} (map (juxt :name :value)) ps)))

(defn- brief [file owner shape]
  (let [[l c] (when (ctk/instance-head? shape) (get owner (:component-id shape)))]
    (d/without-nils {:id (str (:id shape)) :type (name (:type shape)) :name (:name shape) :x (n (get-in shape [:selrect :x])) :y (n (get-in shape [:selrect :y])) :width (n (get-in shape [:selrect :width])) :height (n (get-in shape [:selrect :height]))
                     :hidden (when (:hidden shape) true) :text (words shape) :layout (some-> (:layout shape) name)
                     :main (when (:main-instance shape) (some-> c full)) :copy-of (when (and c (not (:main-instance shape))) (full c)) :variant (when c (variant c))
                     :library (when (and l (not= (:id l) (:id file))) (:name l))
                     :tokens (when-let [t (seq (:applied-tokens shape))] (into {} t))})))

(defn- in-pages [file what]
  (let [w (some-> what str/lower)]
    (for [pid (get-in file [:data :pages]) :let [{:keys [objects name]} (get-in file [:data :pages-index pid])]
          s (if (or (nil? w) (= w (str/lower name))) (map #(get objects %) (:shapes (get objects uuid/zero)))
                (filter #(and (not= uuid/zero (:id %)) (or (= w (str (:id %))) (= w (str/lower (:name %))))) (vals objects)))]
      [name objects s])))

(defn tree "The layers inside a page, or inside the layers with that name or id, to `depth` levels." [file libs {:keys [what depth]}]
  (let [owner (owners file libs) found (in-pages file what)
        go    (fn go [objects id left] (let [s (get objects id)] (cond-> (brief file owner s) (seq (:shapes s)) (assoc :inside (if (pos? left) (mapv #(go objects % (dec left)) (:shapes s)) (count (:shapes s)))))))]
    (when (empty? found) (no "nothing is called " what))
    {:layers (mapv (fn [[page objects s]] (assoc (go objects (:id s) (or depth 3)) :page page)) found)}))

(defn layer "Everything that Penpot keeps of a layer." [file _ {:keys [what]}]
  (let [found (in-pages file what)]
    (when (or (nil? what) (empty? found)) (no "nothing is called " what))
    {:layers (mapv (fn [[page _ s]] (assoc (walk/postwalk #(if (uuid? %) (str %) %) (into {} (dissoc s :selrect :points :position-data :transform :transform-inverse))) :page page)) found)}))

(defn components [file libs {:keys [what]}]
  (let [used (frequencies (for [p (vals (get-in file [:data :pages-index])) s (vals (:objects p)) :when (and (ctk/instance-head? s) (not (:main-instance s)))] (:component-id s)))]
    {:components (vec (for [l (cons file libs) c (sort-by full (vals (get-in l [:data :components]))) :when (and (not (:deleted c)) (or (nil? what) (str/includes? (str/lower (full c)) (str/lower what))))]
                        (d/without-nils {:id (str (:id c)) :name (full c) :variant (variant c) :library (when (not= (:id l) (:id file)) (:name l)) :main (str (:main-instance-id c)) :copies (get used (:id c) 0) :annotation (:annotation c)})))}))

(defn- in-order "The same value is always written the same way." [v] (cond (map? v) (into (sorted-map) (map (fn [[k x]] [(name k) (in-order x)])) v) (sequential? v) (mapv in-order v) :else v))

(defn no-value "Why a token has no value now, or nothing if it has." [values token]
  (let [t (get values token)] (when (nil? (:resolved-value t)) (pr-str (or (:errors t) "not in the active sets")))))

(defn tokens [lib values {:keys [what]}]
  {:tokens (vec (for [set' (when lib (ctob/get-sets lib)) [_ t] (ctob/get-tokens lib (ctob/get-id set')) :when (or (nil? what) (str/includes? (str/lower (:name t)) (str/lower what)))]
                  (d/without-nils {:set (ctob/get-name set') :name (:name t) :type (name (:type t)) :value (in-order (:value t)) :now (let [v (:resolved-value (get values (:name t)))] (if (or (number? v) (string? v)) v (some-> v in-order clj->js js/JSON.stringify)))
                                   :why (no-value values (:name t))})))
   :themes (vec (for [t (when lib (ctob/get-themes lib)) :when (not (str/starts-with? (:name t) "__PENPOT__"))] {:group (or (:group t) "") :name (:name t) :sets (vec (sort (:sets t)))}))})
