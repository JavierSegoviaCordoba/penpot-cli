;; Copies of components: reset, swap of a component, switch of a variant and their content (texts, seen and hidden layers, names).
;; The changes come from Penpot's own code (app.common.logic); here only its order, as the page does it
;; (frontend/src/app/main/data/workspace: libraries/reset-component, libraries/component-swap, variants/variant-switch).
(ns penpot-cli.copies
  (:require
   [app.common.data :as d]
   [app.common.files.changes :as ch]
   [app.common.files.changes-builder :as pcb]
   [app.common.files.helpers :as cfh]
   [app.common.files.variant :as cfv]
   [app.common.geom.point :as gpt]
   [app.common.geom.shapes :as gsh]
   [app.common.logic.libraries :as cll]
   [app.common.logic.variants :as clv]
   [app.common.types.component :as ctk]
   [app.common.types.components-list :as ctkl]
   [app.common.types.container :as ctn]
   [app.common.types.file :as ctf]
   [app.common.types.path :as path]
   [app.common.types.shape.layout :as ctl]
   [app.common.types.text :as txt]
   [app.common.types.variant :as ctv]
   [app.common.uuid :as uuid]
   [clojure.set :as set]
   [clojure.string :as str]
   [penpot-cli.edit :as edit]))

;; ctx: {:file :libs {id file} :tokens :fonts}.  st: the state of `edit/step` ({:page-id :objects :redo :frames :resize :token-resize}) + :asked {id #{kinds}}

(declare start)
(defn- no [& xs] (throw (ex-info (apply str "refused: " xs) {})))

(defn- page-of [{:keys [file]} {:keys [page-id objects]}] (assoc (get-in file [:data :pages-index page-id]) :objects objects))
(defn- container-of [ctx st] (ctn/make-container (page-of ctx st) :page))
(defn- libs-of [{:keys [file libs]} {:keys [page-id objects]}] (assoc libs (:id file) (assoc-in file [:data :pages-index page-id :objects] objects)))
(defn- own [ctx st] (get (libs-of ctx st) (:id (:file ctx))))

(defn- run
  "Applies changes of Penpot's builder to the page in memory and keeps them."
  [ctx {:keys [page-id] :as st} changes]
  (let [redo (:redo-changes changes)]
    (if (empty? redo) st
        (-> st
            (assoc :objects (get-in (ch/process-changes (:data (own ctx st)) redo false) [:pages-index page-id :objects]))
            (update :redo into redo)))))

(defn- ask [st id & kinds] (update-in st [:asked id] (fnil into #{}) kinds))
(defn letters [shape] (when (cfh/text-shape? shape) (str/join "\n" (map (fn [p] (apply str (keep :text (:children p)))) (filter #(= "paragraph" (:type %)) (tree-seq :children :children (:content shape)))))))
(defn component-of [libs shape] (when (:component-id shape) (ctkl/get-component (get-in libs [(:component-file shape) :data]) (:component-id shape) true)))
(defn full-name [c] (if (seq (:path c)) (str (:path c) " / " (:name c)) (:name c)))
(defn- props [c] (into {} (map (juxt :name :value)) (:variant-properties c)))
(defn- fix-width? [s] (contains? #{nil :fix} (:layout-item-h-sizing s)))

;; --- where a layer comes from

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

;; --- content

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

;; --- reset

(defn- keep-content
  "A component can have a layer made again: the copies lose the old one with the text, name, link or visibility that they had given it. (The page loses them.)
  They go to the new layer of the same name in the same place. The colour or size given by hand to the old one does not."
  [ctx st old]
  (let [flags (fn [s] (into #{} (filter #{:text-content-text :text-content-structure :name-group :visibility-group}) (:touched s)))
        nth-of (fn [objects id] (let [s (get objects id) same (filterv #(= (:name s) (:name (get objects %))) (reverse (:shapes (get objects (:parent-id s)))))] [(:name s) (d/index-of same id)]))
        find' (fn [objects up path] (reduce (fn [id [name n]] (when id (nth (filterv #(= name (:name (get objects %))) (reverse (:shapes (get objects id)))) n nil))) up path))]
    (reduce (fn [st [id s]]
              (let [[up path] (loop [i id path ()] (let [p (:parent-id (get old i)) path (cons (nth-of old i) path)] (if (or (nil? p) (contains? (:objects st) p)) [p path] (recur p path))))
                    to (when up (find' (:objects st) up path)) now (get (:objects st) to) f (flags s)]
                (if (or (nil? now) (nil? (:shape-ref now)) (contains? old to) (not= (:type now) (:type s))) st
                    (cond-> (ask st id :layers :links)
                      (and (letters s) (some f [:text-content-text :text-content-structure]) (not= (letters s) (letters now))) (-> (edit/set-text to (letters s)) (ask to :texts))
                      (and (f :visibility-group) (not= (boolean (:hidden s)) (boolean (:hidden now)))) (-> (edit/set-hidden to (boolean (:hidden s))) (ask to :hidden))
                      (and (f :name-group) (not= (:name s) (:name now))) (-> (edit/step [to] #(assoc % :name (:name s))) (ask to :names))
                      (and (seq (:interactions s)) (empty? (:interactions now))) (edit/step [to] #(assoc % :interactions (:interactions s)))
                      true (update :frames into [to (:parent-id now)])))))
            st (filter (fn [[id s]] (and (:shape-ref s) (not (contains? (:objects st) id)) (or (seq (flags s)) (seq (:interactions s))))) old))))

;; What the place chooses and not the component: `@own: width, height, color` in the name of a layer of the main component or, for the whole
;; component, in its annotation. `@own: all`: the piece wears what its place gives it (an icon) and nothing of it is looked at.
(defn- own-marks [text]
  (into #{} (mapcat (fn [[_ l]] (map (comp keyword str/trim) (str/split l #",")))) (re-seq #"@own:\s*([a-z]+(?:\s*,\s*[a-z]+)*)" (or text ""))))

(defn chosen
  "The marks of a layer: the ones of the layer of the main that it follows and, when it is a copy, the ones of its component."
  [libs shape main]
  (let [c (component-of libs shape)] (into (own-marks (:name main)) (own-marks (str (:name c) " " (:annotation c))))))

(defn as-it-is? "A swapped piece that is left as it is." [libs shape] (contains? (chosen libs shape nil) :all))

(def own-attributes
  "What each mark leaves free, with the names that `check` uses."
  {:width #{:width :token-width :width-mode} :height #{:height :token-height :height-mode}
   :color #{:fill :token-fill :stroke :token-stroke-color}})
(defn free-attributes [marks] (into #{} (mapcat own-attributes) marks))

(def ^:private text-flags #{:text-content-text :text-content-structure})
(def ^:private place-groups #{:constraints-group :layout-item-h-sizing :layout-item-absolute})

(defn- kept-flags
  "The marks of `shape` that stay: only the ones of its content."
  [ctx st shape root?]
  (let [t    (or (:touched shape) #{})
        main (when (and (cfh/text-shape? shape) (:content shape)) (near-main ctx st shape))
        diff (when (:content main) (set/intersection text-flags (txt/get-diff-type (:content shape) (:content main))))
        text (when (cfh/text-shape? shape) (into (set/intersection t text-flags) diff))]
    (cond-> (into #{} (filter #(or (ctk/swap-slot? %) (#{:name-group :visibility-group} %))) t)
      (seq text) (-> (conj :content-group) (into text))
      root? (into (filter place-groups) t)
      (and root? (= :fill (:layout-item-v-sizing shape)) (t :layout-item-v-sizing)) (conj :layout-item-v-sizing))))

(defn- walk
  "The layers of a copy, without what is inside the swapped pieces that stay as they are."
  [ctx st id]
  (let [libs (:libs ctx) objects (:objects st)
        f (fn f [id top?]
            (let [s (get objects id)]
              (when-not (and (not top?) (ctk/get-swap-slot s) (as-it-is? libs s))
                (cons id (mapcat #(f % false) (:shapes s))))))]
    (f id true)))

(defn- all-frames [st id] (update st :frames into (conj (cfh/get-children-ids-with-self (:objects st) id) (get-in st [:objects id :parent-id]))))

(defn- sync-head [ctx st id]
  (run ctx st (cll/generate-sync-shape-direct (-> (pcb/empty-changes nil) (pcb/with-container (container-of ctx st)) (pcb/with-objects (:objects st)))
                                              (own ctx st) (libs-of ctx st) (container-of ctx st) id false)))

;; Faults of Penpot's own library update, put right after it.

(defn gap-source
  "The layer that gives its gap to a copy: up the mains until one that has its own."
  [f c libs shape]
  (loop [f f c c shape shape n 0]
    (if (or (nil? (:shape-ref shape)) (contains? (:touched shape) :layout-gap) (> n 12))
      shape
      (if-let [m (ctf/find-ref-shape f c libs shape :include-deleted? true :with-context? true)]
        (recur (:file (meta m)) (:container (meta m)) m (inc n))
        shape))))

(defn follow-gaps
  "The update takes the gap of the main but not its token (`shape-attr->token-attrs` does not know `:layout-gap`), so the old token
  puts the old gap back later. Here the token goes with its value."
  [ctx st ids]
  (let [f (own ctx st) c (container-of ctx st) libs (libs-of ctx st)
        ks [:row-gap :column-gap]
        rows (into [] (keep (fn [id]
                              (let [s (get (:objects st) id)]
                                (when (and (:shape-ref s) (:layout s) (not (contains? (:touched s) :layout-gap)))
                                  (let [m (gap-source f c libs s) tokens (merge (apply dissoc (:applied-tokens s) ks) (select-keys (:applied-tokens m) ks))]
                                    (when (and (not (identical? m s)) (or (not= tokens (or (:applied-tokens s) {})) (not= (:layout-gap m) (:layout-gap s))))
                                      {:type :mod-obj :id id :page-id (:page-id st)
                                       :operations [{:type :set :attr :layout-gap :val (:layout-gap m) :ignore-touched true} {:type :set :attr :applied-tokens :val tokens :ignore-touched true}]}))))))
                   ids)]
    (cond-> (run ctx st {:redo-changes rows}) (seq rows) (update :frames into (map :id) rows))))

(defn keep-order
  "The update orders the swapped pieces by the place they came from: two pieces that crossed change places, with their texts.
  Here the pieces of a copy stay where they were."
  [ctx st before ids]
  (run ctx st {:redo-changes
               (into [] (keep (fn [id]
                                (let [a (:shapes (get before id)) b (:shapes (get (:objects st) id))]
                                  (when (and (:shape-ref (get before id)) (not= a b) (= (set a) (set b)) (some #(ctk/get-swap-slot (get before %)) a))
                                    {:type :reorder-children :parent-id id :page-id (:page-id st) :shapes a :ignore-touched true :allow-altering-copies true}))))
                     ids)}))

(defn follow-parent
  "A layer whose parent has its own size in a copy (an icon) is put by the update where the main has it, not where its parent is:
  the drawing comes out of its icon. Here it keeps its place in the parent: the one of the main, or the one it had if the sizes differ."
  [ctx st before ids]
  (let [f (own ctx st) c (container-of ctx st) libs (libs-of ctx st)
        rel (fn [s p] [(- (get-in s [:selrect :x]) (get-in p [:selrect :x])) (- (get-in s [:selrect :y]) (get-in p [:selrect :y]))])
        size (fn [s] [(get-in s [:selrect :width]) (get-in s [:selrect :height])])
        near (fn [a b] (every? true? (map #(< (abs (- %1 %2)) 0.6) a b)))]
    (reduce (fn [st id]
              (let [objects (:objects st) s (get objects id) p (get objects (:parent-id s)) s0 (get before id) p0 (get before (:parent-id s0))]
                (if-not (and s0 p0 (:shape-ref s) (:shape-ref p) (not (identical? s s0)) (= (:id p) (:id p0))
                             ;; a hidden layer is never laid out by its parent: nothing would bring it back to its place
                             (or (and (:hidden s) (:hidden s0) (near (size s) (size s0)))
                                 (and (not (:layout p)) (contains? (:touched p) :geometry-group) (not (contains? (:touched s) :geometry-group))))
                             (not (every? true? (map #(< (abs (- %1 %2)) 0.001) (rel s p) (rel s0 p0)))))
                  st
                  (let [m  (when-not (:hidden s) (ctf/find-ref-shape f c libs s :include-deleted? true :with-context? true))
                        mp (when m (get-in (meta m) [:container :objects (:parent-id m)]))
                        [x y] (if (and mp (near (size mp) (size p)) (near (size m) (size s))) (rel m mp) (rel s0 p0))
                        [x0 y0] (rel s p)]
                    (edit/step st (cfh/get-children-ids-with-self objects id) #(gsh/move % (gpt/point (- x x0) (- y y0))) {:ignore-touched true})))))
            st ids)))

(defn- keep-size
  "The size that the place gives to a copy (`from`: the layer that had it, the copy itself before or the one of the main) stays, with its tokens."
  [ctx st id from axes]
  (reduce (fn [st axis]
            (let [now (get (:objects st) id) token (get-in from [:applied-tokens axis]) v (get-in from [:selrect axis])
                  far? (> (abs (- v (get-in now [:selrect axis]))) 0.4)
                  sizing (if (= axis :width) :layout-item-h-sizing :layout-item-v-sizing)]
              (cond (not (contains? #{nil :fix} (get now sizing))) st
                    (and token (or far? (not= token (get-in now [:applied-tokens axis])))) (edit/set-token st id token [axis] (:tokens ctx) (:fonts ctx))
                    (and (not token) far?) (edit/resize-by-hand st id {axis v})
                    :else st)))
          st axes))

(defn given-axes
  "The sides of a copy whose size is not the one of its component: the place gave them."
  [libs shape]
  (let [root (when-let [c (component-of libs shape)] (ctf/get-component-root (get-in libs [(:component-file shape) :data]) c))]
    (when root
      (filterv (fn [axis] (or (> (abs (- (get-in shape [:selrect axis]) (get-in root [:selrect axis]))) 0.4)
                              (not= (get-in shape [:applied-tokens axis]) (get-in root [:applied-tokens axis]))))
               [:width :height]))))

(def ^:private place-keys (disj ctk/swap-keep-attrs :interactions))
(defn- place-of [main] (select-keys main place-keys))

(defn- take-places
  "The swapped pieces `heads` take the margin, the sizing and the size that the main gives to their place."
  [ctx st heads]
  (let [libs (libs-of ctx st)]
    (reduce (fn [st h]
              (if-let [m (near-main ctx st (get (:objects st) h))]
                (-> (edit/step st [h] #(d/patch-object % (merge (zipmap (disj ctk/swap-keep-attrs :interactions) (repeat nil)) (place-of m))) {:ignore-touched true})
                    (edit/step [h] (fn [s] (let [t (merge (dissoc (:applied-tokens s) :m1 :m2 :m3 :m4) (select-keys (:applied-tokens m) [:m1 :m2 :m3 :m4]))]
                                             (if (= t (or (:applied-tokens s) {})) s (assoc s :applied-tokens t)))) {:ignore-touched true})
                    (as-> st (keep-size ctx st h m (given-axes libs m))))
                st))
            st heads)))

(defn- own-slots
  "Pieces that crossed: each one takes the slot of the place where it is. (Penpot orders them by the slot and turns them round in the next update.)"
  [ctx st ids]
  (run ctx st
       {:redo-changes
        (into [] (mapcat (fn [id]
                           (let [{:keys [shapes] :as s} (get (:objects st) id)
                                 main (when (and (:shape-ref s) (> (count shapes) 1)) (near-main ctx st s))
                                 kids (map #(get (:objects st) %) shapes)
                                 mains (map #(get-in (meta main) [:container :objects %]) (:shapes main))
                                 slot (fn [m] (or (ctk/get-swap-slot m) (:shape-ref m) (:id m)))]
                             (when (and main (= (count kids) (count mains)) (every? ctk/get-swap-slot kids) (every? some? mains)
                                        (= (set (map ctk/get-swap-slot kids)) (set (map slot mains)))
                                        (not= (map ctk/get-swap-slot kids) (map slot mains)))
                               (map (fn [k m] {:type :mod-obj :id (:id k) :page-id (:page-id st)
                                               :operations [{:type :set-touched :touched (conj (into #{} (remove ctk/swap-slot?) (:touched k)) (ctk/build-swap-slot-group (slot m)))}]})
                                    kids mains)))))
              ids)}))

(defn reset-all
  "The page's `reset-component`: nothing of the copy stays."
  [ctx st id]
  (let [c (container-of ctx st)]
    (-> (run ctx st (cll/generate-reset-component (pcb/empty-changes nil) (own ctx st) (libs-of ctx st) c id))
        (all-frames id) (ask id :reset))))

(defn reset-look
  "Everything changed by hand in the look of a copy goes back to its component. Its content stays: texts, seen and hidden layers, names,
  links, swapped pieces and variants, order; and its place: width or fill, constraints.
  Only the marks of the content are left and then it is synchronised as any library update."
  [ctx st id]
  (let [before (get (:objects st) id)
        ids    (walk ctx st id)
        heads  (into [id] (filter #(and (not= % id) (ctk/get-swap-slot (get (:objects st) %)))) ids)
        libs   (libs-of ctx st)
        marks  (into [] (keep (fn [i] (let [s (get (:objects st) i) k (kept-flags ctx st s (= i id))]
                                        (when (not= k (or (:touched s) #{}))
                                          {:type :mod-obj :id i :page-id (:page-id st) :operations [{:type :set-touched :touched k}]})))) ids)
        st     (run ctx st {:redo-changes marks})
        depth  (fn [i] (- (count (cfh/get-parent-ids (:objects st) i))))
        was    (:objects st)
        st     (reduce #(sync-head ctx %1 %2) st (sort-by depth heads))
        st     (keep-content ctx st (select-keys was (cfh/get-children-ids-with-self was id)))
        inside (cfh/get-children-ids-with-self (:objects st) id)
        st     (-> (keep-order ctx st was inside) (as-> st (follow-gaps ctx st inside)) (as-> st (follow-parent ctx st was inside)))]
    (as-> (all-frames (own-slots ctx st inside) id) st
      (take-places ctx st (filter #(and (not= % id) (ctk/get-swap-slot (get (:objects st) %)) (not (as-it-is? libs (get (:objects st) %)))) (walk ctx st id)))
      (cond-> st (fix-width? before) (as-> st (keep-size ctx st id before [:width]))))))

;; --- another component in the same place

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

(defn- fit-drawings
  "A switch of variant of the page moves the box of a drawing and leaves its path where the one of before was: the icon is painted somewhere else."
  [ctx st ids]
  (reduce (fn [st id]
            (let [s (get (:objects st) id)]
              (if-let [[x y] (when (and (= :path (:type s)) (:shape-ref s)) (drawing-off s (near-main ctx st s)))]
                (edit/step st [id] #(update % :content path/move-content (gpt/point (- x) (- y))) {:ignore-touched true})
                st)))
          st ids))

(defn- put-tokens
  "The new layers take the value that their tokens have in this file (its theme), not the one of the library."
  [ctx st ids]
  (let [{:keys [objects redo]} (edit/with-values (:page-id st) (:objects st) ids (:tokens ctx) {} (:fonts ctx))]
    (-> st (assoc :objects objects) (update :redo into redo))))

(defn- main-order
  "The pieces of a new copy in the order of its main. (The page turns round the ones that an outer component had swapped.)"
  [ctx st ids]
  (reduce (fn [st id]
            (let [{:keys [shapes] :as s} (get (:objects st) id)]
              (if (< (count shapes) 2) st
                  (let [main  (near-main ctx st s)
                        names (into {} (map-indexed (fn [i m] [m i])) (:shapes main))
                        by-name (when main (into {} (map-indexed (fn [i m] [(get-in (meta main) [:container :objects m :name]) i])) (:shapes main)))
                        place (fn [k] (let [c (get (:objects st) k) m (near-main ctx st c)] (or (get names (:id m)) (get names (:shape-ref c)) (get by-name (:name m)) (get by-name (:name c)))))
                        at    (mapv place shapes)]
                    (if (or (some nil? at) (not (apply distinct? at)) (apply < at)) st
                        (run ctx st {:redo-changes [{:type :reorder-children :parent-id id :page-id (:page-id st) :shapes (mapv second (sort-by first (map vector at shapes))) :ignore-touched true :allow-altering-copies true}]}))))))
          st ids))

(declare at)
(defn- way
  "How to come to layer `id` from `root`, by the names of the main; the inverse of `at`."
  [ctx st root id]
  (loop [id id out ()]
    (if (= id root) (vec out)
        (let [objects (:objects st) up (get objects (:parent-id (get objects id))) kids (:shapes up)
              main  (ctf/find-ref-shape (own ctx st) (container-of ctx st) (libs-of ctx st) up :include-deleted? true :with-context? true)
              names (when (= (count kids) (count (:shapes main))) (zipmap kids (map #(get-in (meta main) [:container :objects % :name]) (:shapes main))))
              called (fn [k] (let [s (get objects k)] (or (get names k) (:name (or (near-main ctx st s) s)))))
              n     (called id)
              same  (filterv #(= n (called %)) (reverse kids))]
          (recur (:id up) (cons [n (inc (d/index-of same id))] out))))))

(defn- keep-links
  "The links of the pieces of a copy go to the same pieces of the component that takes its place. (The page loses them.)"
  [ctx was st root]
  (reduce (fn [st id]
            (let [s (get (:objects was) id) path (way ctx was root id)
                  to (try (at ctx st root path) (catch :default _ nil))]
              (cond (nil? to) (update st :lost (fnil conj []) {:kind :links :id (str root) :name (:name (get (:objects was) root)) :what (str "the link of \"" (:name s) "\" is lost: the new piece has no " (str/join " > " (map first path)))})
                    (seq (:interactions (get (:objects st) to))) st
                    :else (edit/step st [to] #(assoc % :interactions (:interactions s))))))
          st (filter #(and (not= % root) (seq (:interactions (get (:objects was) %)))) (cfh/get-children-ids-with-self (:objects was) root))))

(defn swap [ctx st id file-id component-id]
  (let [{:keys [objects]} st
        shape    (or (get objects id) (no "no layer " id))
        _        (when-not (and (ctk/instance-head? shape) (ctk/in-component-copy? shape)) (no "not a copy of a component: " (:name shape)))
        libs     (libs-of ctx st)
        ldata    (get-in libs [file-id :data])
        target   (or (ctkl/get-component ldata component-id true) (no "no component " component-id))
        root     (ctf/get-component-root ldata target)
        tpage    (ctf/get-component-page ldata target)
        parent   (get objects (:parent-id shape))
        _        (when (cfh/components-nesting-loop? (cfh/get-children-with-self (:objects tpage) (:id root)) (cfh/get-parents-with-self objects (:parent-id shape)))
                   (no "a component inside itself: " (full-name target)))
        page     (page-of ctx st)
        cell     (when (ctl/grid-layout? parent) (ctl/get-cell-by-shape-id parent id))
        [new-shape parents changes]
        (cll/generate-component-swap (pcb/empty-changes nil (:id page)) objects shape ldata page libs component-id
                                     (d/index-of (:shapes parent) id) cell (select-keys shape ctk/swap-keep-attrs) true)
        was      st
        [changes more] (clv/generate-keep-touched changes new-shape shape (cfh/get-children-with-self objects id) page libs ldata)
        st       (run ctx st changes)
        kids     (cfh/get-children-ids-with-self (:objects st) (:id new-shape))
        st       (main-order ctx st kids)
        now      (get (:objects st) id)
        st       (cond-> st
                   (not= (:name now) (:name shape)) (edit/step [id] #(assoc % :name (:name shape)))
                   (not= (boolean (:hidden now)) (boolean (:hidden shape))) (edit/step [id] #(assoc % :hidden (boolean (:hidden shape)))))
        st       (put-tokens ctx st kids)
        ;; The page gives the new piece the sizing of the one of before, also when it was only the one of its component.
        first'   (when-not (:shape-ref parent) (when-let [c (component-of libs shape)] (ctf/get-component-root (get-in libs [(:component-file shape) :data]) c)))
        given    (set (given-axes libs shape))
        modes    (into {} (for [[axis k] {:width :layout-item-h-sizing :height :layout-item-v-sizing} :let [is (or (k shape) :fix) to (or (k root) :fix)]
                                :when (and first' (not (given axis)) (= is (or (k first') :fix)) (not= is to))] [k to]))
        st       (cond-> st (seq modes) (edit/step [id] #(merge % modes) {:ignore-touched true}))
        st       (fit-drawings ctx st kids)]
    (-> (keep-links ctx was st id)
        (as-> st (take-places ctx st (filter #(and (not= % id) (ctk/get-swap-slot (get (:objects st) %)) (not (as-it-is? libs (get (:objects st) %)))) (walk ctx st id))))
        (as-> st (keep-size ctx st id shape (given-axes libs shape)))
        (update :frames into (concat parents more kids [(:parent-id shape)]))
        (update :texts (fnil into #{}) (filter #(cfh/text-shape? (get (:objects st) %))) kids)
        (ask id :components))))

(defn- pick
  "The component of the library with that name and exactly those properties."
  [data name values what]
  (let [l (filter #(and (not (:deleted %)) (or (= name (full-name %)) (= name (:name %))) (or (nil? values) (= values (props %)))) (vals (:components data)))]
    (case (count l) 1 (first l) 0 (no "no component " name " " (pr-str values) " for " what) (no (count l) " components " name " " (pr-str values) ": say all its properties"))))

(defn switch
  "The variant of the same component with those properties; the others stay as they are."
  [ctx st id values]
  (let [shape (or (get (:objects st) id) (no "no layer " id))
        libs  (libs-of ctx st)
        data  (get-in libs [(:component-file shape) :data])
        comp  (or (component-of libs shape) (no "not a copy of a component: " (:name shape)))
        _     (when-not (:variant-id comp) (no (full-name comp) " has no variants"))
        have  (props comp)
        _     (when-let [bad (seq (remove #(contains? have %) (keys values)))] (no (full-name comp) " has no property " (str/join ", " bad) "; it has " (str/join ", " (keys have))))
        want  (mapv (fn [p] (update p :value #(get values (:name p) %))) (:variant-properties comp))]
    (if (= want (:variant-properties comp))
      st
      (let [all  (cfv/find-variant-components data (:variant-id comp))
            fits (filter (fn [c] (every? (fn [[k v]] (= v (get (props c) k))) values)) (reverse all))
            best (when (seq fits) (apply min-key #(ctv/distance want (:variant-properties %)) fits))]
        (when-not best (no (full-name comp) " has no variant " (pr-str values)))
        (when (and (next values) (not= want (:variant-properties best))) (no (full-name comp) " has no variant " (pr-str (props {:variant-properties want}))))
        (swap ctx st id (:component-file shape) (:id best))))))

(defn swap-named [ctx st id name values]
  (let [shape (or (get (:objects st) id) (no "no layer " id)) libs (libs-of ctx st)
        file  (or (:component-file shape) (no "not a copy of a component: " (:name shape)))
        comp  (pick (get-in libs [file :data]) name values (:name shape))]
    (if (= (:id comp) (:component-id shape)) st (swap ctx st id file (:id comp)))))

;; --- paths by the names of the component, from the top

(defn- at [ctx st root path]
  (reduce (fn [id [name n]]
            (let [kids (get-in st [:objects id :shapes])
                  main (ctf/find-ref-shape (own ctx st) (container-of ctx st) (libs-of ctx st) (get (:objects st) id) :include-deleted? true :with-context? true)
                  names (when (= (count kids) (count (:shapes main))) (zipmap kids (map #(get-in (meta main) [:container :objects % :name]) (:shapes main))))
                  called (fn [k] (let [s (get (:objects st) k)] (or (get names k) (:name (or (near-main ctx st s) s)))))
                  ;; a component can win or lose an annotation: `Avatar` is also `Avatar @own: width`
                  bare #(str/trim (first (str/split (str %) #" @")))
                  exact (filter #(= name (called %)) (reverse kids))
                  same (if (seq exact) exact (filter #(= (bare name) (bare (called %))) (reverse kids)))]
              (or (nth same (dec n) nil) (no "no layer " (str/join " > " (map first path)) " (" name ") in " (get-in st [:objects root :name])))))
          root path))

(defn hidden-still
  "A hidden layer is not laid out by its parent, but it is dragged when the parent changes size and comes back, and each time it is left some hundredths away.
  It returns to the place that it had in it. Only that rounding: a real move of the layout stays."
  [page-id start objects]
  (let [near? (fn [k a b] (< (abs (- (get-in a [:selrect k]) (get-in b [:selrect k]))) 0.6))
        walk (fn walk [st id]
               (let [s (get (:objects st) id) s0 (get start id) p (get (:objects st) (:parent-id s)) p0 (get start (:parent-id s0))
                     off (when (and (:hidden s) s0 p0 (not (identical? s s0)) (= (:id p) (:id p0)) (:layout p) (not (:layout-item-absolute s)) (near? :width s s0) (near? :height s s0))
                           (mapv (fn [k] (- (- (get-in s0 [:selrect k]) (get-in p0 [:selrect k])) (- (get-in s [:selrect k]) (get-in p [:selrect k])))) [:x :y]))
                     st (if (and off (some #(> (abs %) 0.001) off) (every? #(< (abs %) 0.5) off))
                          (edit/step st (cfh/get-children-ids-with-self (:objects st) id) #(gsh/move % (gpt/point (first off) (second off))) {:ignore-touched true}) st)]
                 (reduce walk st (:shapes s))))]
    (if (identical? start objects) {:objects objects :redo []}
        (reduce walk {:page-id page-id :objects objects :redo []} (:shapes (get objects uuid/zero))))))

(defn put-right
  "After a library update of the file: the order of the crossed pieces and the tokens of the gaps, page by page. page-id -> state."
  [ctx before after]
  (into {} (keep (fn [[page-id {:keys [objects]}]]
                   (let [old (get-in before [:pages-index page-id :objects])]
                     (when-not (identical? old objects)
                       (let [ids (keys objects) st (start page-id objects)
                             ;; a swapped piece takes the margin and the width of its own component, not the ones of its place
                             off (filterv (fn [id] (let [a (get old id) b (get objects id)]
                                                     (and a (ctk/get-swap-slot b) (:shape-ref b) (not (as-it-is? (:libs ctx) b))
                                                          (or (not= (select-keys a place-keys) (select-keys b place-keys))
                                                              (not= (select-keys (:applied-tokens a) [:m1 :m2 :m3 :m4]) (select-keys (:applied-tokens b) [:m1 :m2 :m3 :m4])))))) ids)
                             st  (-> (keep-content ctx st old) (as-> st (keep-order ctx st old ids)) (as-> st (follow-gaps ctx st ids)) (as-> st (follow-parent ctx st old ids)) (as-> st (take-places ctx st off))
                                     (as-> st (fit-drawings ctx st (filter #(not (identical? (get old %) (get objects %))) ids)))
                                     (update :frames into (mapcat #(vector % (:parent-id (get objects %)))) off))]
                         (when (seq (:redo st)) [page-id st]))))))
        (:pages-index after)))

(defn- keep-hug
  "A copy that hugs its content in its place, of a component that does not: a layer that fills would be left without size. It keeps its own mode."
  [ctx st before id]
  (let [root (get (:objects st) id) main (near-main ctx st root)]
    (reduce (fn [st [k size]]
              (if (or (not= :auto (k root)) (= :auto (k main))) st
                  (reduce (fn [st i]
                            (let [now (get (:objects st) i) was (get before i)]
                              (if (and was (= :fill (k now)) (not= :fill (k was)) (not (:layout-item-absolute now)))
                                (-> (edit/step st [i] #(assoc % k (k was)) {:ignore-touched true}) (update-in [:declared i] (fnil conj #{}) size))
                                st)))
                          st (:shapes root))))
            st {:layout-item-h-sizing :width-mode :layout-item-v-sizing :height-mode})))

(defn start [page-id objects] {:page-id page-id :objects objects :redo [] :frames #{} :resize nil :token-resize nil :texts #{} :asked {}})

(defn- hug-children
  "A layer inside a copy that hugs its content by its own choice (the cell of a table): what fills it in the component cannot fill it here, and keeps the mode it had."
  [st before id mode size]
  (reduce (fn [st i]
            (let [was (get before i) now (get (:objects st) i)]
              (if (and was now (not (:layout-item-absolute now)) (= :auto (mode was)) (not= :auto (mode now)))
                (-> (edit/step st [i] #(assoc % mode :auto) {:ignore-touched true}) (update-in [:declared i] (fnil conj #{}) (if (= size :width) :width-mode :height-mode)))
                st)))
          st (:shapes (get (:objects st) id))))

(defn- keep-chosen
  "After a reset: what the place chooses (`@own`) is put back."
  [{:keys [tokens fonts] :as ctx} st before root]
  (let [libs (libs-of ctx st)]
    (reduce
     (fn [st id]
       (let [was (get before id) now (get (:objects st) id) mine (when (:shape-ref now) (chosen libs now (near-main ctx st now)))]
         (cond-> st
           (contains? mine :color)
           (as-> st (reduce (fn [st [attr values]]
                              (let [token (get-in was [:applied-tokens attr])]
                                (cond (= token (get-in now [:applied-tokens attr])) (if (or token (= (values was) (values now))) st (edit/step st [id] #(assoc % values (values was))))
                                      token (edit/set-token st id token [attr] tokens fonts)
                                      :else (edit/step st [id] #(-> % (assoc values (values was)) (update :applied-tokens dissoc attr))))))
                            st {:fill :fills :stroke-color :strokes}))
           (some #{:width :height} mine)
           (as-> st (reduce (fn [st [axis mode]]
                              (let [size (get-in was [:selrect axis]) token (get-in was [:applied-tokens axis]) now (get (:objects st) id) how #(or (get % mode) :fix)]
                                (if-not (contains? mine axis) st
                                        (cond-> st
                                          (not= (how was) (how now)) (edit/set-layout-child id {mode (how was)} nil)
                                          (and (not= (how was) (how now)) (= :auto (how was))) (hug-children before id mode axis)
                                          (and token (not= token (get-in now [:applied-tokens axis]))) (edit/set-token id token [axis] tokens fonts)
                                          (and (not token) (= :fix (how was)) (> (abs (- size (get-in now [:selrect axis]))) 0.4)) (edit/resize-by-hand id {axis size})))))
                            st {:width :layout-item-h-sizing :height :layout-item-v-sizing})))))
     st (cfh/get-children-ids-with-self before root))))

(def ^:private content-keys #{:layer :text :hidden :name :values :component :width-mode :width :height})
(defn- steps "\"Row > Label\", or [\"Row\" [\"Cell\" 2] \"Label\"] for the second Cell; empty, the copy itself." [layer]
  (mapv #(if (string? %) [% 1] %) (if (string? layer) (str/split layer #" > ") layer)))

(defn- put-content
  "What one layer of the copy has of its own: {:layer :text :hidden :name :values {property value} :component :width-mode fill|auto|fix :width number or token :height}."
  [ctx st root {:keys [layer text hidden name values component width-mode width height] :as o}]
  (when-let [odd (seq (remove content-keys (keys o)))] (no "the content of a copy has something not supported: " (pr-str odd)))
  (when (and width-mode (not (#{"fill" "auto" "fix"} width-mode))) (no "`width-mode` is fill, auto or fix"))
  (let [id (at ctx st root (steps layer))
        values (when values (into {} (map (fn [[k y]] [(clojure.core/name k) y])) values))
        st (cond component (swap-named ctx st id component values) values (switch ctx st id values) :else st)
        s  (get (:objects st) id)
        own (cond-> [] width-mode (conj :width-mode) width (conj :width :token-width :width-mode) height (conj :height :token-height :height-mode))]
    (cond-> st
      (seq own) (update-in [:declared id] (fnil into #{}) own)
      (or component values) (ask id :components)
      (and (some? text) (not= text (letters s))) (-> (edit/set-text id text) (ask id :texts))
      (and (some? hidden) (not= hidden (boolean (:hidden s)))) (-> (edit/set-hidden id hidden) (ask id :hidden))
      (and width-mode (not= (keyword width-mode) (or (:layout-item-h-sizing s) :fix))) (edit/set-layout-child id {:layout-item-h-sizing (keyword width-mode)} nil)
      (and (string? width) (not= width (get-in s [:applied-tokens :width]))) (edit/set-token id width [:width] (:tokens ctx) (:fonts ctx))
      (and (number? width) (> (abs (- width (get-in s [:selrect :width]))) 0.4)) (edit/resize-by-hand id {:width width})
      (and height (> (abs (- height (get-in s [:selrect :height]))) 0.4)) (edit/resize-by-hand id {:height height})
      (and name (not= name (:name s))) (-> (edit/step [id] #(assoc % :name name)) (ask id :names)))))

(defn copy!
  "Resets one copy and puts its content. `keep?`: the content that it has stays."
  [ctx st {:keys [id keep?] given :content}]
  (let [shape (or (get (:objects st) id) (no "no copy " id))
        _     (when-not (and (ctk/instance-head? shape) (ctk/in-component-copy? shape)) (no "not a copy of a component: " (:name shape)))
        libs  (libs-of ctx st)
        was   (content libs (:objects st) id)
        pass  (fn [st keep?]
                (let [st (keep-chosen ctx (if keep? (keep-hug ctx (reset-look ctx st id) (:objects st) id) (reset-all ctx st id)) (:objects st) id)]
                  (reduce #(put-content ctx %1 id %2) st given)))
        st    (pass st keep?)
        ;; Another piece or variant brings with it what was changed by hand in the one of before (sizes, marks, forms of a text). A second pass takes it out:
        ;; the pieces are already the ones asked, so it only cleans, and the same job run again finds nothing to do.
        st    (if (some #(or (:component %) (:values %)) given) (pass st true) st)
        st    (fit-drawings ctx st (cfh/get-children-ids-with-self (:objects st) id))
        diff  (when (or keep? (seq given)) (differences was (content libs (:objects st) id) (:asked st)))]
    (update st :copies (fnil conj []) {:id (str id) :name (:name shape) :problems (vec diff)})))
