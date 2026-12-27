;; Reads what a copy has and what its component says: for the guard, for `verify` and for what a swap must not lose. Changes nothing.
(ns penpot-cli.seen
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.types.component :as ctk]
   [app.common.types.components-list :as ctkl]
   [app.common.types.container :as ctn]
   [app.common.types.file :as ctf]
   [app.common.types.path :as path]
   [clojure.string :as str]))

(defn- page-of [{:keys [file]} {:keys [page-id objects]}] (assoc (get-in file [:data :pages-index page-id]) :objects objects))

(defn- container-of [ctx st] (ctn/make-container (page-of ctx st) :page))

(defn- libs-of [{:keys [file libs]} {:keys [page-id objects]}] (assoc libs (:id file) (assoc-in file [:data :pages-index page-id :objects] objects)))

(defn- own [ctx st] (get (libs-of ctx st) (:id (:file ctx))))

(defn letters [shape] (when (cfh/text-shape? shape) (str/join "\n" (map (fn [p] (apply str (keep :text (:children p)))) (filter #(= "paragraph" (:type %)) (tree-seq :children :children (:content shape)))))))

(defn component-of [libs shape] (when (:component-id shape) (ctkl/get-component (get-in libs [(:component-file shape) :data]) (:component-id shape) true)))

(defn room
  "The layer of the main in whose place a swapped piece is. `ref`: the main of its parent, with :container in its meta."
  [f c libs shape ref]
  (let [box  (:container (meta ref)) slot (ctk/get-swap-slot shape)
        id   (delay (try (ctf/find-ref-id-for-swapped shape c libs) (catch :default _ nil)))
        kids (map #(get-in box [:objects %]) (:shapes ref))]
    (when-let [m (or (some #(when (or (= slot (:id %)) (= slot (ctk/get-swap-slot %))) %) kids)
                     (some #(when (= slot (:shape-ref %)) %) kids)
                     (some #(when (= @id (:id %)) %) kids)
                     (get-in box [:objects @id]) (get-in box [:objects slot]))]
      (with-meta m {:container box}))))

(defn near-main
  "The layer of the main that this one follows; for a swapped piece, the one that had its place. With :container in its meta."
  [ctx st shape]
  (let [c (container-of ctx st) libs (libs-of ctx st) f (own ctx st)]
    (if (ctk/get-swap-slot shape)
      (let [parent (get (:objects st) (:parent-id shape))
            ref    (ctf/find-ref-shape f c libs parent :include-deleted? true :with-context? true)]
        (when ref (room f c libs shape ref)))
      (ctf/find-ref-shape f c libs shape :include-deleted? true :with-context? true))))

(def place-tokens "The tokens that a layer has for the place where it is, and not for what it is." [:m1 :m2 :m3 :m4 :layout-item-min-w :layout-item-max-w :layout-item-min-h :layout-item-max-h])
(defn with-place-tokens "The layer `s` with the ones of `tokens` for its place that it does not have." [s tokens]
  (let [lost (into {} (remove (fn [[k v]] (or (nil? v) (get-in s [:applied-tokens k])))) (select-keys tokens place-tokens))]
    (cond-> s (seq lost) (update :applied-tokens merge lost))))

;; The corners of a picture are of the frame where it is, and not of the picture: another one in its place has them too.
(def ^:private corners [:r1 :r2 :r3 :r4])
(defn- corners-of [s] (mapv (fn [k] [(or (get s k) 0) (get-in s [:applied-tokens k])]) corners))
(defn place-corners
  "The corners of a copy when they are not the ones of its component, as [value token] of each one."
  [libs s]
  (when-let [c (component-of libs s)]
    (let [root (ctf/get-component-root (get-in libs [(:component-file s) :data]) c)]
      (when (and root (not= (corners-of s) (corners-of root))) (corners-of s)))))
(defn with-corners [s given]
  (reduce (fn [s [k [value token]]] (if token (-> s (assoc k value) (assoc-in [:applied-tokens k] token)) (-> s (assoc k value) (update :applied-tokens dissoc k)))) s (map vector corners given)))

(defn out-of-place
  "The swapped pieces that an update left without what the layer of their place says, when nothing marks it as theirs: id -> {:page :own :size :tokens}, with what
  each of them has to have. `before`: the data of the file before the update."
  [before file libs]
  (into {} (for [[page-id page] (get-in file [:data :pages-index]) :let [objects (:objects page)]
                 [id s] objects :when (ctk/get-swap-slot s)
                 :let [b (get-in before [:pages-index page-id :objects id])] :when (and b (= (:component-id b) (:component-id s)))
                 :let [differs (into [] (remove #(= (get b %) (get s %))) [:name :hidden :layout-item-h-sizing :layout-item-v-sizing])
                       resized (into [] (filter #(> (abs (- (get-in b [:selrect %]) (get-in s [:selrect %]))) 0.01)) [:width :height])
                       lost    (into [] (filter #(and (get-in b [:applied-tokens %]) (not (get-in s [:applied-tokens %])))) place-tokens)]
                 :when (or (seq differs) (seq resized) (seq lost))
                 :let [to (try (near-main {:file file :libs libs} {:page-id page-id :objects objects} s) (catch :default _ nil))]]
             [id {:page page-id
                  :tokens (into {} (map (fn [k] [k (or (get-in to [:applied-tokens k]) (get-in b [:applied-tokens k]))])) lost)
                  :own  (into {} (map (fn [k] [k (get (if (and to (not= k :name)) to b) k)])) differs)
                  :size (into {} (keep (fn [k] (when (contains? #{nil :fix} (get (or to b) (if (= k :width) :layout-item-h-sizing :layout-item-v-sizing))) [k (get-in (or to b) [:selrect k])]))) resized)}])))

(defn content
  "What a copy says: layer by layer from the bottom, its name, text, whether it is seen, its component and its links."
  [libs objects id]
  (let [{:keys [shapes] :as s} (get objects id)]
    {:id id :name (:name s) :type (:type s) :text (letters s) :hidden (boolean (:hidden s))
     :component (:component-id s) :links (mapv #(dissoc % :id) (:interactions s))
     :children (mapv #(content libs objects %) shapes)}))

(defn differences
  "What `b` does not say as `a`. `asked`: id -> kinds that may change."
  [a b asked]
  (let [ok?  (fn [k] (contains? (get asked (:id b)) k))
        show (fn [v] (let [t (pr-str v)] (if (> (count t) 60) (str (subs t 0 60) "...") t)))
        own  (keep (fn [[k kind]] (when (and (not= (k a) (k b)) (not (ok? kind))) (str (:name a) ": " (name kind) " " (show (k a)) " -> " (show (k b)))))
                   [[:type :type] [:name :names] [:text :texts] [:hidden :hidden] [:component :components] [:links :links]])]
    (into (vec own)
          (cond
            (and (= (count (:children a)) (count (:children b))) (= (:component a) (:component b)))
            (mapcat #(differences %1 %2 asked) (:children a) (:children b))
            (ok? :components) ; another component was asked: the same words must still be seen
            (let [seen (fn seen [n] (when-not (:hidden n) (concat (when (seq (:text n)) [(:text n)]) (mapcat seen (:children n)))))
                  gone (remove (set (seen b)) (seen a))]
              (when (seq gone) [{:what (str (:name a) ": texts gone with the new component: " (show (vec gone))) :gone (vec gone)}]))
            :else (when (not= (count (:children a)) (count (:children b))) [(str (:name a) ": layers " (count (:children a)) " -> " (count (:children b)))])))))

;; What the place chooses and not the component: `@own: width, height, color` in the name of a layer of the main component or, for the whole
;; component, in its annotation. `@own: all`: the piece wears what its place gives it (an icon) and nothing of it is looked at.
(defn own-marks [text]
  (into #{} (mapcat (fn [[_ l]] (map (comp keyword str/trim) (str/split l #",")))) (re-seq #"@own:\s*([a-z]+(?:\s*,\s*[a-z]+)*)" (or text ""))))

(defn chosen
  "The marks of a layer: the ones of the layer of the main that it follows and, when it is a copy, the ones of its component."
  [libs shape main]
  (let [c (component-of libs shape)] (into (own-marks (:name main)) (own-marks (str (:name c) " " (:annotation c))))))

(def ^:private own-attributes
  "What each mark leaves free, with the names that `check` uses."
  {:width #{:width :token-width :width-mode} :height #{:height :token-height :height-mode}
   :color #{:fill :token-fill :stroke :token-stroke-color}})
(defn free-attributes [marks] (into #{} (mapcat own-attributes) marks))

(defn as-it-is? "A swapped piece that is left as it is." [libs shape rules]
  (or (contains? (chosen libs shape nil) :all) (contains? (set (:drawn rules)) (:name (component-of libs shape)))))

(defn gap-source
  "The layer that gives its gap to a copy: up the mains until one that has its own."
  [f c libs shape]
  (loop [f f c c shape shape n 0]
    (if (or (nil? (:shape-ref shape)) (contains? (:touched shape) :layout-gap) (> n 12))
      shape
      (if-let [m (ctf/find-ref-shape f c libs shape :include-deleted? true :with-context? true)]
        (recur (:file (meta m)) (:container (meta m)) m (inc n))
        shape))))

(defn given-axes
  "The sides of a copy whose size is not the one of its component: the place gave them."
  [libs shape]
  (let [root (when-let [c (component-of libs shape)] (ctf/get-component-root (get-in libs [(:component-file shape) :data]) c))]
    (when root
      (filterv (fn [axis] (or (> (abs (- (get-in shape [:selrect axis]) (get-in root [:selrect axis]))) 0.4)
                              (not= (get-in shape [:applied-tokens axis]) (get-in root [:applied-tokens axis]))))
               [:width :height]))))

(defn drawing-off
  "How far the drawing of `s` is from its place in its own box: [dx dy], or nil when it is right. The box and the path are kept apart, and Penpot paints
  the path. `m`: the same layer in the main; its drawing says where it goes."
  [s m]
  (when (and m (= :path (:type s) (:type m)) (seq (:content s)) (seq (:content m)) (seq (:points s)) (seq (:points m)))
    (let [corner (fn [x] (let [r (path/calc-selrect (:content x)) ps (:points x)] [(- (:x r) (apply min (map :x ps))) (- (:y r) (apply min (map :y ps))) (:width r) (:height r)]))
          [ax ay aw ah] (corner s) [bx by bw bh] (corner m)
          same? (and (< (abs (- aw bw)) 0.6) (< (abs (- ah bh)) 0.6))
          ;; a drawing of another size than in the main: it begins where its box does, as the one of the main
          d [(- ax (if same? bx 0)) (- ay (if same? by 0))]]
      (when (and (or same? (and (< (abs bx) 0.6) (< (abs by) 0.6))) (some #(> (abs %) 0.02) d)) d))))

(defn- along
  "[start length] of a layer in its frame, along one side, by its constraint: what Penpot does when the frame gets another size. Nil when the length does not
  depend on the frame. Each one is a [start length] too: the frame, and the layer of the component `b` in the frame of that one `c`."
  [how [a al] [b bl] [c cl]]
  (case how
    :scale (let [k (/ al cl)] [(+ a (* k (- b c))) (* k bl)])
    (:leftright :topbottom) [(+ a (- b c)) (- (+ bl al) cl)]
    nil))

(defn- free-child? "Whether nothing but its frame gives the layer its place: no layout, no letters, nothing turned." [s p]
  (and (:shape-ref s) p (cfh/frame-shape? p) (not= :text (:type s)) (or (not (:layout p)) (:layout-item-absolute s))
       (zero? (or (:rotation s) 0)) (zero? (or (:rotation p) 0)) (:selrect s) (:selrect p)))

(def ^:private stretch #{:scale :leftright :topbottom})

(defn- tied? "Whether the size of the layer goes with the one of its frame." [s p]
  (and (or (stretch (:constraints-h s)) (stretch (:constraints-v s))) (free-child? s p)))

(defn- in-scale
  "Where a layer `s` of the frame `p` goes, from its layer `m` in the component and the frame of that one `mp`: {:x :y :width :height}, and :scaled? when the
  frame has another size than there. Nil if it does not depend on the frame. `how`: other constraints than the ones it has."
  [s p m mp & [how]]
  (let [[now a b c] (map :selrect [s p m mp])]
    (when (and a b c (every? #(> % 0.01) [(:width b) (:height b) (:width c) (:height c)]))
      (let [side (fn [at size constraint sizing]
                   (when (and (or how (= (constraint s) (constraint m))) (not (and (:layout s) (= :auto (sizing s)))))
                     (along (or how (constraint s)) [(at a) (size a)] [(at b) (size b)] [(at c) (size c)])))
            h (side :x :width :constraints-h :layout-item-h-sizing) v (side :y :height :constraints-v :layout-item-v-sizing)]
        (when (and (or h v) (every? #(> (second %) 0.01) (remove nil? [h v])))
          {:x (if h (first h) (:x now)) :width (if h (second h) (:width now)) :y (if v (first v) (:y now)) :height (if v (second v) (:height now))
           :scaled? (boolean (or (and h (> (abs (- (:width a) (:width c))) 0.4)) (and v (> (abs (- (:height a) (:height c))) 0.4))))})))))

(defn- frame-of "The frame around a layer of a component." [m] (get-in (meta m) [:container :objects (:parent-id m)]))

(defn- off? "Whether a layer is not where it goes." [s to]
  (let [is (:selrect s) far? (fn [k side] (> (abs (- (k is) (k to))) (max 0.6 (* 0.01 (side to)))))]
    (or (far? :width :width) (far? :height :height) (far? :x :width) (far? :y :height))))

(defn out-of-scale
  "The place and size that a tied layer should have, or nil when it is right. `main-of`: a layer -> the one it follows, with its :container in the meta."
  [objects s main-of]
  (let [p (get objects (:parent-id s))]
    (when (tied? s p)
      (when-let [m (main-of s)]
        (when-let [to (in-scale s p m (frame-of m))] (when (off? s to) to))))))

(defn ruled
  "The attributes that this design chooses screen by screen in that layer (the file of PENPOT_CLI_RULES): not a fault, and a reset leaves them. An empty path is the copy itself, on a screen."
  [rules component path]
  (into #{} (mapcat (fn [r] (when (and (or (nil? (:component r)) (and component (re-find (js/RegExp. (str "^(" (:component r) ")$")) component))) (or (nil? (:path r)) (re-find (js/RegExp. (str "(^| > )(" (:path r) ")$")) path)))
                              (map keyword (:attrs r)))))
        (:own rules)))

(defn same-family?
  "Two tokens that only differ in what the design chooses (the colour of a month)."
  [rules a b]
  (and a b (not= a b) (some (fn [f] (let [r (js/RegExp. f) x (.replace a r "") y (.replace b r "")] (and (not= x a) (= x y)))) (:families rules))))
