;; Is every copy equal to its component? What it has of its own is listed layer by layer: declared content (texts, chosen pieces and variants,
;; seen or hidden, width or fill of the copy, links, names) is only counted; anything else is a fault of the file. Reads only.
(ns penpot-cli.verify
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.types.component :as ctk]
   [app.common.types.container :as ctn]
   [app.common.types.file :as ctf]
   [app.common.types.shape.layout :as ctl]
   [app.common.types.text :as txt]
   [app.common.uuid :as uuid]
   [clojure.string :as str]
   [penpot-cli.seen :as seen]
   [penpot-cli.values :as values]))

(def ^:private margins #{:m1 :m2 :m3 :m4 :layout-item-min-w :layout-item-max-w :layout-item-min-h :layout-item-max-h})
(def ^:private corners #{:r1 :r2 :r3 :r4})
(def ^:private place-attrs [:layout-item-margin :layout-item-align-self :layout-item-absolute :layout-item-min-w :layout-item-max-w :layout-item-min-h :layout-item-max-h])
(def ^:private box-attrs [:layout :layout-flex-dir :layout-align-items :layout-justify-content :layout-align-content :layout-wrap-type :layout-gap :layout-padding
                          :layout-grid-dir :layout-grid-rows :layout-grid-columns])
(def ^:private token-of {:layout-item-margin #{:m1 :m2 :m3 :m4} :layout-gap #{:row-gap :column-gap} :layout-padding #{:p1 :p2 :p3 :p4}
                         :layout-item-min-w #{:layout-item-min-w} :layout-item-max-w #{:layout-item-max-w} :layout-item-min-h #{:layout-item-min-h} :layout-item-max-h #{:layout-item-max-h}})

(defn- tidy [v]
  (cond (number? v) (/ (js/Math.round (* 100 v)) 100)
        (map? v) (into {} (keep (fn [[k x]] (let [x (tidy x)] (when-not (or (nil? x) (= x 0) (false? x)) [k x])))) v)
        (sequential? v) (mapv tidy v)
        (false? v) nil
        :else v))
(defn- blank [v] (let [v (tidy v)] (when-not (or (= v {}) (= v []) (= v 0)) v)))
(defn- sizing [s k] (or (get s k) :fix))
(defn- paints [s] (mapv #(select-keys % [:fill-color :fill-opacity :fill-image :fill-color-gradient]) (:fills s)))
(defn- lines [s] (mapv #(select-keys % [:stroke-color :stroke-opacity :stroke-width :stroke-style :stroke-alignment]) (:strokes s)))

(defn- shades [s] (mapv #(select-keys % [:style :offset-x :offset-y :blur :spread :color :hidden]) (:shadow s)))

(def ^:private of-colour #{:fills :fill-color :fill-opacity :fill-color-gradient :fill-image :fill-color-ref-id :fill-color-ref-file})
(def ^:private token-of-style {:font-id :font-family :font-variant-id :font-weight :font-style :font-weight :text-transform :text-case})
(defn- style-apart
  "The attributes of a text that are not the ones of its component. The ones that a token gives are looked at as a token: the colour with `fill`, all the
  others with `typography`, or each one with its own."
  [s m same?]
  (let [odd (disj (txt/get-diff-attrs (:content s) (:content m)) :text-content-text :text-content-structure)]
    (into [] (remove (fn [k] (if (of-colour k) (same? :fill) (or (same? :typography) (same? (get token-of-style k k)))))) (sort odd))))

(defn- looks-of-tokens
  "The colours, the lines, the shadows and the letters that are not the ones of their tokens. The letters need the fonts that are known."
  [s tokens fonts]
  (for [attr (values/stale s tokens fonts) :let [words? (contains? #{:typography :font-size :font-family :font-weight :letter-spacing :line-height :text-case :text-decoration} attr)]
        :when (or (contains? #{:fill :stroke-color :stroke-width :shadow} attr) (and words? fonts))]
    [attr (str "not the one of its token " (get-in s [:applied-tokens attr]))]))

(defn no-theme "A fault of the whole file, that nobody could look at whole." [file]
  {:kind :value :attr :theme :id (str (:id file)) :page "" :name (:name file) :what "no theme is on, so the values of its tokens were not looked at"})

(defn- values-of-tokens
  "Numbers that are not the ones of their tokens."
  [s tokens]
  (keep (fn [[attr name]]
          (let [v (:resolved-value (get tokens name))
                has (case attr (:width :height) (when (= :fix (sizing s (if (= attr :width) :layout-item-h-sizing :layout-item-v-sizing))) (get-in s [:selrect attr]))
                      (:p1 :p2 :p3 :p4) (get-in s [:layout-padding attr]) (:m1 :m2 :m3 :m4) (get-in s [:layout-item-margin attr])
                      (:row-gap :column-gap) (get-in s [:layout-gap attr]) (:r1 :r2 :r3 :r4) (get s attr) nil)]
            (when (and (number? v) (number? has) (> (abs (- v has)) 0.5) (not (and (= v 0) (nil? has))))
              [attr (str (tidy has) ", its token " name " is " (tidy v))])))
        (:applied-tokens s)))

(defn- against
  "What `s` has different from `m`, the layer of its component; `place`: the layer whose place it has (another one when it was swapped)."
  [{:keys [s m place given root? swapped? parent mparent]}]
  (let [ts (:applied-tokens s) tm (:applied-tokens m) tp (:applied-tokens place)
        own-size (set given)
        ;; a piece that was put there and has the size of the place is right, also when on its own it has another one: a link as tall as the button it replaces
        as-place? (fn [k] (and swapped? place (= (get ts k) (get tp k)) (or (get ts k) (< (abs (- (get-in s [:selrect k]) (get-in place [:selrect k]))) 0.6))))
        ;; the corners of a picture are of the frame where it is: right as its component has them, and as its place says
        as-its-place? (fn [k] (and swapped? place (= (get ts k) (get tp k)) (or (get ts k) (= (blank (get s k)) (blank (get place k))))))
        want (fn [k] (cond (and (#{:width :height} k) (as-place? k)) ::own
                           (and root? (or (margins k) (= k :width) (and (= k :height) (= :fill (:layout-item-v-sizing s))))) ::own
                           (and swapped? (margins k)) (get tp k)
                           (and swapped? (corners k) (as-its-place? k)) (get tp k)
                           (and swapped? (contains? own-size k) (not= :fix (sizing s (if (= k :width) :layout-item-h-sizing :layout-item-v-sizing)))) ::own
                           (and swapped? (contains? own-size k)) (get tp k)
                           :else (get tm k)))
        odd-tokens (into {} (keep (fn [k] (let [w (want k)] (when (and (not= w ::own) (not= w (get ts k))) [k [(get ts k) w]]))))
                         (into (set (keys ts)) (concat (keys tm) (when swapped? (keys tp)))))
        same? (fn [k] (and (get ts k) (= (get ts k) (want k))))     ; same token: its value is looked at apart (another theme, another value)
        cmp (fn [k a b] (when (not= (blank a) (blank b)) [k [(blank a) (blank b)]]))
        attr (fn [k from] (let [ks (token-of k) a (get s k) b (get from k) drop #(if (map? %) (apply dissoc % (filter (fn [q] (or (same? q) (contains? odd-tokens q))) ks)) (when-not (some same? ks) %))]
                            (cmp k (drop a) (drop b))))
        p   (if swapped? place m)]
    (concat
     (map (fn [[k [a b]]] [(keyword (str "token-" (name k))) [a b]]) odd-tokens)
     (keep identity
           (concat
            (map #(attr % m) box-attrs)
            (when-not root? (map #(attr % p) place-attrs))
            [(when-not root? (cmp :width-mode (sizing s :layout-item-h-sizing) (sizing p :layout-item-h-sizing)))
             (when-not (or (and root? (= :fill (sizing s :layout-item-v-sizing))) (= :fill (sizing s :layout-item-v-sizing) (sizing p :layout-item-v-sizing))) (cmp :height-mode (sizing s :layout-item-v-sizing) (sizing p :layout-item-v-sizing)))
             (when-not (or (same? :fill) (contains? odd-tokens :fill) (cfh/text-shape? s)) (cmp :fill (paints s) (paints m)))
             (when-not (or (same? :stroke-color) (contains? odd-tokens :stroke-color)) (cmp :stroke (lines s) (lines m)))
             (cmp :opacity (if (nil? (:opacity s)) 1 (:opacity s)) (if (nil? (:opacity m)) 1 (:opacity m)))
             (cmp :rotation (if root? 0 (:rotation s)) (if root? 0 (:rotation m)))
             (when-not (or (same? :shadow) (contains? odd-tokens :shadow)) (cmp :shadow (shades s) (shades m)))
             (cmp :blur (dissoc (:blur s) :id) (dissoc (:blur m) :id))
             (when (cfh/text-shape? s) (cmp :grow (:grow-type s) (:grow-type m)))
             (when (and (cfh/text-shape? s) (cfh/text-shape? m) (contains? (txt/get-diff-type (:content s) (:content m)) :text-content-attribute))
               (when-let [odd (seq (style-apart s m same?))] [:text-style [(str "another (" (str/join ", " (map name odd)) ")") "the one of its component"]]))
             (when (not= (:type s) (:type m)) [:type [(:type s) (:type m)]])]
           (for [k [:r1 :r2 :r3 :r4] :when (not (or (same? k) (as-its-place? k) (contains? odd-tokens k)))] (cmp k (get s k) (get m k)))
           (for [axis [:width :height]
                 :let [mode (sizing s (if (= axis :width) :layout-item-h-sizing :layout-item-v-sizing))
                       from (if (and swapped? (contains? own-size axis)) place m)
                       w (get-in s [:selrect axis]) mw (get-in from [:selrect axis])]
                 :when (and (= mode :fix) (not (cfh/text-shape? s)) (not (and root? (= axis :width))) (not (as-place? axis)) (not (same? axis)) (not (contains? odd-tokens axis))
                            (or root? swapped? (and (:layout parent) (not (:layout-item-absolute s)))
                                (and mparent (< (abs (- (get-in parent [:selrect axis]) (get-in mparent [:selrect axis]))) 0.6))))
                 :when (> (abs (- w mw)) 0.6)]
             [axis [(tidy w) (tidy mw)]]))))))

(defn- as-component
  "What a layer has to take to be as its component says, {attribute of the layer: value, nil when it goes away}; nil when that is not one plain value.
  A size only when nothing else can have given it: not to a whole copy, a swapped piece or a piece of a row, that a person has to look at."
  [k b m place swapped? sized?]
  (let [p (if swapped? place m) n (name k)]
    (cond ;; with the token goes the number, so that it is right also where the page does not work it out again
          (str/starts-with? n "token-") (let [t (keyword (subs n 6))]
                                          (cond (#{:m1 :m2 :m3 :m4} t) {:layout-item-margin (get p :layout-item-margin)} (#{:p1 :p2 :p3 :p4} t) {:layout-padding (:layout-padding m)}
                                                (#{:row-gap :column-gap} t) {:layout-gap (:layout-gap m)} (#{:r1 :r2 :r3 :r4 :opacity} t) {t (get m t)}
                                                (cfh/text-shape? m) nil
                                                (= :fill t) {:fills (:fills m)} (= :shadow t) {:shadow (:shadow m)} (str/starts-with? (name t) "stroke") {:strokes (:strokes m)}))
          (#{:width :height} k) (when sized? {k b})
          (some #{k} box-attrs) {k (get m k)}
          (some #{k} place-attrs) {k (get p k)}
          (#{:r1 :r2 :r3 :r4 :opacity} k) {k (get m k)}
          :else (case k :width-mode {:layout-item-h-sizing (get p :layout-item-h-sizing)} :height-mode {:layout-item-v-sizing (get p :layout-item-v-sizing)}
                      :grow {:grow-type (:grow-type m)} :fill {:fills (:fills m)} :stroke {:strokes (:strokes m)} nil))))

(defn- own-content [s m]
  (cond-> []
    (ctk/get-swap-slot s) (conj :pieces)
    (and m (not= (seen/letters s) (seen/letters m))) (conj :texts)
    (and m (not= (boolean (:hidden s)) (boolean (:hidden m)))) (conj :hidden)
    (and m (not= (:name s) (:name m))) (conj :names)
    (seq (:interactions s)) (conj :links)))

(defn- with-gap
  "The gap comes from the first component up that has its own: the copies in between can have an old one (a fault of Penpot)."
  [file c libs s m]
  (if (or (not (:layout s)) (ctk/get-swap-slot s)) m
      (let [g (seen/gap-source file c libs s)]
        (if (or (nil? g) (identical? g s)) m
            (with-meta (-> m (assoc :layout-gap (:layout-gap g))
                           (update :applied-tokens #(merge (dissoc % :row-gap :column-gap) (select-keys (:applied-tokens g) [:row-gap :column-gap]))))
              (meta m))))))

(defn faults
  "`declared`: id -> attributes that the job gave to that layer. Differences that are content in this design are marked in it with `@own` (seen.cljs) or, without
  touching it, in `rules`: {:drawn [component] :families [regex] :own [{:component name :path regex :attrs [names]}]}, tokens of one family, sizes that each screen gives. Returns {:copies n :layers n :content {kind n} :faults [{:kind :id :page :name :what :copy}]}."
  [file libs tokens declared rules & [fonts]]
  (let [libs (assoc libs (:id file) file)
        rule? (fn [comp path k has want] (or (contains? (seen/ruled rules comp path) k) (and (string? has) (string? want) (seen/same-family? rules has want))))]
    (reduce
     (fn [total {:keys [name objects] :as page}]
       (let [c    (ctn/make-container page :page)
             ref  (memoize (fn [id] (try (ctf/find-ref-shape file c libs (get objects id) :include-deleted? true :with-context? true) (catch :default _ nil))))
             room (fn [s] (when-let [r (ref (:parent-id s))] (seen/room file c libs s r)))
             path (fn [s copy] (loop [p s out ()] (if (or (nil? p) (= (:id p) copy)) (str/join " > " out) (recur (get objects (:parent-id p)) (cons (:name p) out)))))
             board (fn [s] (loop [p s] (if (or (nil? p) (= (:parent-id p) uuid/zero)) (:name p) (recur (get objects (:parent-id p))))))
             walk (fn walk [total id copy]
                    (let [s (get objects id)
                          value-faults (map (fn [[k w]] {:kind :value :attr k :id (str id) :page name :board (board s) :name (:name s) :what (str (clojure.core/name k) " is " w)}) (concat (values-of-tokens s tokens) (looks-of-tokens s tokens fonts)))
                          total (update total :faults into value-faults)]
                      (if-not (:shape-ref s)
                        (reduce #(walk %1 %2 nil) (update total :layers inc) (:shapes s))
                        (let [swapped? (some? (ctk/get-swap-slot s)) root? (nil? copy) copy (or copy id)
                              place (when swapped? (room s))
                              comp  (when swapped? (seen/component-of libs s))
                              m     (if-not swapped? (when-let [m (ref id)] (with-gap file c libs s m)) (when comp (ctf/get-component-root (get-in libs [(:component-file s) :data]) comp)))
                              total (-> total (update :layers inc) (cond-> root? (update :copies inc)))
                              total (reduce #(update-in %1 [:content %2] (fnil inc 0)) total (own-content s (if swapped? place m)))
                              up    (get objects (:parent-id s))
                              hug?  (fn [k] (when-let [q (get {:width-mode :layout-item-h-sizing :height-mode :layout-item-v-sizing} k)]
                                              (and (= copy (:id up)) (= :auto (q up)) (= :fill (q m)) (not= :auto (q (ref copy))))))
                              say   (fn [t k what & [want own has]] (if (or (hug? k) (contains? (get declared (str id)) k) (contains? (seen/free-attributes (seen/chosen libs s m)) k) (rule? (:name (seen/component-of libs s)) (path s copy) k has want)) (update-in t [:content :declared] (fnil inc 0))
                                                       (update t :faults conj {:kind :own :attr k :id (str id) :page name :board (board s) :copy (:name (get objects copy)) :copy-id (str copy) :name (path s copy) :what what :want want :take own})))]
                          (cond
                            (nil? m) (say total :lost "its component has no such layer")
                            (and swapped? (nil? place)) (reduce #(walk %1 %2 copy) total (:shapes s))
                            :else
                            (let [mbox (if swapped? (:objects (ctf/get-component-page (get-in libs [(:component-file s) :data]) comp)) (get-in (meta m) [:container :objects]))
                                  drawn? (and swapped? (seen/as-it-is? libs s rules))
                                  total (if drawn? total
                                            (reduce (fn [t [k [a b]]] (say t k (str (clojure.core/name k) " is " (pr-str a) ", its component says " (pr-str b)) b (as-component k b m (or place m) swapped? (not (or root? swapped? (:layout (get objects (:parent-id s)))))) a)) total
                                                    (against {:s s :m m :place (or place m) :given (when swapped? (seen/given-axes libs place)) :root? root? :swapped? swapped? :parent (get objects (:parent-id s)) :mparent (get mbox (:parent-id m))})))
                                  kids  (:shapes s)
                                  total (cond drawn? total
                                              (not= (count kids) (count (:shapes m))) (say total :layers (str (count kids) " layers, its component has " (count (:shapes m))))
                                              :else (let [at (mapv (fn [k] (let [x (get objects k)] (:id (if (ctk/get-swap-slot x) (room x) (ref k))))) kids)]
                                                      (if (or (= at (vec (:shapes m))) (some nil? at)) total (say total :order "its pieces are in another order"))))]
                              (if drawn? total (reduce #(walk %1 %2 copy) total kids))))))))
             ;; every drawing, also inside the icons that wear what their place gives them: is it painted where its box is?
             drawings (fn [total] (reduce (fn [t s] (if-let [[x y] (when (and (= :path (:type s)) (:shape-ref s)) (seen/drawing-off s (ref (:id s))))]
                                                      (if (or (> (abs x) 0.5) (> (abs y) 0.5))
                                                        (let [top (loop [p s h s] (if (or (nil? p) (= (:id p) uuid/zero)) h (recur (get objects (:parent-id p)) (if (:shape-ref p) p h))))]
                                                          (update t :faults conj {:kind :own :attr :drawing :id (str (:id s)) :page name :board (board s) :copy (:name top) :copy-id (str (:id top)) :name (path s (:id top)) :take {:drawing [x y]}
                                                                                  :what (str "its drawing is painted " (tidy x) ", " (tidy y) " away from its box")}))
                                                        t) t))
                                          total (vals objects)))
             ;; what goes with the size of its frame, also inside the drawings: a photo of 20 with a drawing of 600 is not right
             scales (fn [total] (reduce (fn [t s] (if-let [to (seen/out-of-scale objects s (fn [s] (if (ctk/get-swap-slot s) (room s) (ref (:id s)))))]
                                                    (let [top (loop [p s h s] (if (or (nil? p) (= (:id p) uuid/zero)) h (recur (get objects (:parent-id p)) (if (:shape-ref p) p h)))) is (:selrect s)
                                                          box (fn [b] (str (tidy (:width b)) "x" (tidy (:height b)) " at " (tidy (- (:x b) (:x (:selrect (get objects (:parent-id s)))))) ", " (tidy (- (:y b) (:y (:selrect (get objects (:parent-id s))))))))]
                                                      (update t :faults conj {:kind :own :attr :scale :id (str (:id s)) :page name :board (board s) :copy (:name top) :copy-id (str (:id top)) :name (path s (:id top))
                                                                              :what (str "it is " (box is) " in its frame; with the size of the frame it goes " (box to))}))
                                                    t))
                                        total (vals objects)))]
         (scales (drawings (reduce #(walk %1 %2 nil) total (:shapes (get objects uuid/zero)))))))
     {:copies 0 :layers 0 :content {} :faults []}
     (vals (get-in file [:data :pages-index])))))
