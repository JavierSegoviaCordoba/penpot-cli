;; What the page of Penpot does after a change, without the page: measure the texts and lay out the boards with
;; Penpot's own renderer (render-wasm, started without a screen, as Penpot's exporter does).
(ns penpot-cli.engine
  (:require
   [penpot-cli.numbers :as numbers]
   [app.common.data :as d]
   [app.common.files.changes :as ch]
   [app.common.files.changes-builder :as pcb]
   [app.common.files.helpers :as cfh]
   [app.common.fonts :as cfnt]
   [app.common.geom.matrix :as gmt]
   [app.common.geom.point :as gpt]
   [app.common.geom.shapes.text :as gsht]
   [app.common.logic.shapes :as cls]
   [app.common.render-wasm.api.select :as wselect]
   [app.common.render-wasm.helpers :as h]
   [app.common.render-wasm.mem :as mem]
   [app.common.render-wasm.mem.heap32 :as mem.h32]
   [app.common.render-wasm.serialize-shape :as serialize-shape]
   [app.common.render-wasm.serializers :as sr]
   [app.common.render-wasm.wasm :as rw]
   [app.common.types.modifiers :as ctm]
   [app.common.types.shape.layout :as ctl]
   [app.common.types.text :as txt]
   [app.common.uuid :as uuid]
   [app.wasm :as wasm]
   [app.wasm.text :as text]
   [cuerdas.core :as str]
   [penpot-cli.server :as server]
   [penpot-page.grid :as grid]
   [penpot-page.modifiers :as hm]
   [promesa.core :as p]))

;; --- fonts

(defonce stored (atom #{}))

(defn- text-nodes [shape]
  (filter #(string? (:text %)) (tree-seq :children :children (:content shape))))

(defn- faces
  "Every font face the texts of `shapes` use, with the fallback ones."
  [shapes]
  (let [nodes  (into [] (comp (filter cfh/text-shape?) (mapcat text-nodes)) shapes)
        own    (into #{} (map (fn [n] [(:font-id n "sourcesanspro")
                                       (js/parseInt (or (re-find #"\d+" (str (:font-weight n "400"))) "400") 10)
                                       (if (= "italic" (:font-style n)) 1 0)]))
                     nodes)
        texts  (map :text nodes)
        langs  (reduce cfnt/collect-used-languages #{} texts)
        extra  (cond-> (cfnt/add-noto-fonts [] langs)
                 (some cfnt/contains-emoji? texts) (cfnt/add-emoji-font))]
    (concat (map (fn [[id w s]] {:font-id id :weight w :style s}) own)
            (map (fn [{:keys [font-id weight style is-emoji is-fallback]}]
                   {:font-id font-id :weight (or weight 400) :style (if (number? style) style 0) :emoji? is-emoji :fallback? is-fallback})
                 extra))))

(defn- face-url [variants {:keys [font-id weight style]}]
  (let [id (cfnt/font-id->uuid font-id)]
    (if (= uuid/zero id)
      (str (server/url) "/fonts/" (cfnt/resolve-ttf-file weight style))
      (if-let [v (d/seek #(and (= (:font-id %) id) (= (:font-weight %) weight)) variants)]
        (str (server/url) "/assets/by-id/" (:ttf-file-id v))
        (some-> (cfnt/resolve-ttf-url id weight style)
                (cfnt/gstatic->proxy-url (str (server/url) "/internal/gfonts/font")))))))

(defn load-fonts!
  [variants shapes]
  (->> (faces shapes)
       (remove @stored)
       (map (fn [face]
              (let [url (face-url variants face)]
                (when-not url (throw (ex-info (str "font without a file: " (pr-str face)) {})))
                (->> (js/fetch url)
                     (p/mcat (fn [^js r] (if (.-ok r) (.arrayBuffer r) (throw (ex-info (str "font " (.-status r) " " url) {})))))
                     (p/fmap (fn [bytes]
                               (wasm/store-font! (assoc face :id (uuid/get-u32 (cfnt/font-id->uuid (:font-id face)))) (js/Uint8Array. bytes))
                               (swap! stored conj face)))))))
       (p/all)))

;; --- scene

;; As the workspace loads a page: all the layers in batches with their layout, then texts and grids one by one.
;; (`app.wasm.serialize` of the exporter leaves the layouts out: it only draws.)
(defn put-shapes! [shapes]
  (doseq [chunk (partition-all 500 (map numbers/clean-shape shapes))
          shape (serialize-shape/serialize-shapes-batch (vec chunk) {:include-layout? true :include-fills-strokes? true})]
    (let [text? (cfh/text-shape? shape) grid? (ctl/grid-layout? shape)]
      (when (or text? grid?)
        (wselect/use-shape (:id shape))
        (when grid? (grid/set-grid-layout shape))
        (when text? (text/set-shape-text! (:content shape)))))))

(defonce loaded (atom {}))

(defn load-page!
  "Puts a page in the renderer; when it is the one already there, only the layers that changed."
  ([objects] (load-page! nil objects))
  ([page-id objects]
   (let [{old :objects id :page-id size :size} @loaded]
     (if (and page-id (= id page-id) (<= (count objects) size))
       (put-shapes! (into [] (remove #(identical? % (get old (:id %)))) (vals objects)))
       (let [size (+ 2000 (count objects))]
         (h/call rw/internal-module "_init_shapes_pool" size)
         (put-shapes! (vals objects))
         (swap! loaded assoc :size size)))
     (swap! loaded assoc :page-id page-id :objects objects))))

(defn text-dimensions [id]
  (wselect/use-shape id)
  (let [ptr (h/call rw/internal-module "_get_text_dimensions")]
    (when-not (zero? ptr)
      (let [o (mem/->offset-32 ptr) f (mem/get-heap-f32)
            r {:width (aget f o) :height (aget f (+ o 1))}]
        (mem/free)
        r))))

;; `calculate-position-data` of frontend/src/app/render_wasm/api.cljs: where each run of text is drawn.
(defn position-data [{:keys [id content]}]
  (wselect/use-shape id)
  (let [o (mem/->offset-32 (h/call rw/internal-module "_calculate_position_data"))
        f (mem/get-heap-f32) u (mem/get-heap-u32) n (aget u o)
        rows (into [] (map (fn [i] (let [b (+ o 1 (* i 9)) uu #(aget u (+ b %)) ff #(aget f (+ b %))]
                                     {:paragraph (uu 0) :span (uu 1) :start (uu 2) :end (uu 3) :x (ff 4) :y (ff 5) :width (ff 6) :height (ff 7) :direction (uu 8)})))
                   (range n))]
    (mem/free)
    (into []
          (keep (fn [{:keys [paragraph span start end x y width height direction]}]
                  (let [e (-> content :children (get 0) :children (get paragraph) :children (get span))]
                    (when (:text e)
                      (d/patch-object
                       (txt/get-default-text-attrs)
                       (d/without-nils
                        {:x x :y (+ y height) :width width :height height
                         :direction (case direction 0 "rtl" 1 "ltr" "ltr")
                         :font-id (:font-id e) :font-family (:font-family e) :font-size (str (:font-size e) "px") :font-weight (:font-weight e)
                         :text-transform (:text-transform e) :text-decoration (:text-decoration e) :letter-spacing (str (:letter-spacing e) "px")
                         :font-style (:font-style e) :fills (:fills e) :text (subs (:text e) start end)}))))))
          rows)))

;; `propagate-modifiers` of frontend/src/app/render_wasm/api.cljs, with the pixel grid on as in a new workspace.
(defn- propagate [entries snap?]
  (let [offset (mem/alloc->offset-32 (mem/get-alloc-size entries 44)) f (mem/get-heap-f32) u (mem/get-heap-u32)]
    (reduce (fn [o [id {:keys [transform kind]}]]
              (-> o (mem.h32/write-uuid u id) (mem.h32/write-matrix f transform)
                  (mem.h32/write-u32 u (sr/translate-transform-entry-kind kind))))
            offset entries)
    (let [o (mem/->offset-32 (h/call rw/internal-module "_propagate_modifiers" (if snap? 1 0)))
          f (mem/get-heap-f32) u (mem/get-heap-u32) n (aget u o)
          r (into [] (map (fn [i]
                            (let [b (+ o 1 (* i 10))]
                              [(uuid/from-unsigned-parts (aget u b) (aget u (+ b 1)) (aget u (+ b 2)) (aget u (+ b 3)))
                               (gmt/matrix (aget f (+ b 4)) (aget f (+ b 5)) (aget f (+ b 6)) (aget f (+ b 7)) (aget f (+ b 8)) (aget f (+ b 9)))])))
                  (range n))]
      (mem/free)
      r)))

;; `apply-wasm-modifiers` and `update-shapes` of the workspace, for size and position only.
(defn- moves?
  "Whether a transform changes the box of a layer by more than what the rounding of the renderer leaves."
  [objects [id t]]
  (when-let [{:keys [width height x y]} (:selrect (get objects id))]
    (let [{:keys [a b c d e f]} t far (fn [px py] (max (abs (- (+ (* a px) (* c py) e) px)) (abs (- (+ (* b px) (* d py) f) py))))]
      (> (max (far x y) (far (+ x width) (+ y height))) 0.005))))

(defn- keep-tokens
  "A size asked by hand drops the size tokens of every layer below, also of the ones whose size only changed in its last decimals (48.000006 -> 48).
  Those keep theirs."
  [changes page-id before ids]
  (let [after (pcb/lookup-objects changes)
        rows  (into [] (keep (fn [id]
                               (let [a (get before id) b (get after id)
                                     lost (filterv (fn [k] (and (get-in a [:applied-tokens k]) (not (get-in b [:applied-tokens k]))
                                                                (< (abs (- (get-in a [:selrect k]) (get-in b [:selrect k]))) 0.02))) [:width :height])]
                                 (when (seq lost)
                                   {:type :mod-obj :id id :page-id page-id
                                    :operations [{:type :set :attr :applied-tokens :ignore-touched true
                                                  :val (merge (:applied-tokens b) (select-keys (:applied-tokens a) lost))}]}))))
                    ids)]
    (if (empty? rows) changes
        (-> changes (update :redo-changes into rows) (pcb/apply-changes-local)))))

(defn- whole-numbers
  "142.99998 is 143 (see numbers.cljs). It is rounding, not a size given by hand: the layer is not marked as changed for it."
  [changes page-id ids]
  (let [after (pcb/lookup-objects changes)
        rows  (into [] (keep (fn [id]
                               (let [a (get after id) b (numbers/clean-shape a)
                                     ks (when-not (identical? a b) (filterv #(not= (get a %) (get b %)) [:x :y :width :height :selrect :points]))]
                                 (when (seq ks)
                                   {:type :mod-obj :id id :page-id page-id
                                    :operations (mapv (fn [k] {:type :set :attr k :val (get b k) :ignore-touched true :ignore-geometry true}) ks)}))))
                    ids)]
    (if (empty? rows) changes
        (-> changes (update :redo-changes into rows) (pcb/apply-changes-local)))))

(defn apply-modifiers
  "Returns [objects redo-changes] of a page after laying it out again."
  [page-id objects modif-tree & {:keys [touch? raw?]}]
  (let [all        (when (seq modif-tree) (propagate (hm/parse-geometry-modifiers modif-tree) (not raw?)))
        transforms (into {} (filter #(moves? objects %)) all)
        transform  (hm/cached-transform transforms)
        ;; The page also writes the layers that stay where they are: that assigns again the cells of the grids laid out.
        grids      (when-not (every? #(ctm/only-move? (:modifiers %)) (vals modif-tree))
                     (filter #(ctl/grid-layout? objects %) (concat (keys modif-tree) (map first all))))
        ;; What is not a place or a size and goes with it, as the angle of a turned layer and of the ones inside.
        tree'      (if (some #(ctm/has-structure? (:modifiers %)) (vals modif-tree)) (hm/propagate-structure-modifiers modif-tree objects) {})
        update'    (if (empty? tree') transform #(ctm/apply-structure-modifiers (transform %) (get-in tree' [(:id %) :modifiers])))
        ids        (into #{} (remove uuid/zero?) (concat (keys transforms) grids (keys tree')))
        ids        (into [] (filter #(contains? objects %)) ids)
        ignore     (hm/calculate-ignore-tree-wasm transforms objects transform)
        changes    (-> (pcb/empty-changes nil page-id)
                       (cls/generate-update-shapes ids update' objects
                                                   {:attrs hm/transform-attrs :ignore-tree ignore :ignore-touched (not touch?)}))
        changes    (cond-> changes (seq (:redo-changes changes)) (pcb/resize-parents ids))
        changes    (cond-> changes touch? (keep-tokens page-id objects ids))
        changes    (whole-numbers changes page-id ids)
        after      (pcb/lookup-objects changes)
        ;; `touch?` :asked -> only the layers of the tree are marked as changed by hand, not what they move inside: the layout gives them their size.
        unmark     (when (= touch? :asked)
                     (into [] (keep (fn [id] (let [a (:touched (get objects id)) b (:touched (get after id))] (when (and (not (contains? modif-tree id)) (not= (or a #{}) (or b #{}))) [id a])))) ids))
        after      (reduce (fn [o [id t]] (update o id (fn [s] (if (seq t) (assoc s :touched t) (dissoc s :touched))))) after unmark)]
    (load-page! page-id after)
    [after (into (vec (:redo-changes changes)) (map (fn [[id t]] {:type :mod-obj :id id :page-id page-id :operations [{:type :set-touched :touched (or t #{})}]})) unmark)]))

(defn- auto-grow? [shape]
  (and (cfh/text-shape? shape) (contains? #{:auto-width :auto-height} (:grow-type shape))))

(defn text-modifiers
  "The new size of the auto-grow texts `ids`, as `resize-wasm-text-modifiers` does."
  [objects ids]
  (into {}
        (keep (fn [id]
                (let [{:keys [selrect points grow-type] :as shape} (get objects id)]
                  (when (auto-grow? shape)
                    (when-let [size (text-dimensions id)]
                      (let [child? (ctl/any-layout-immediate-child? objects shape)
                            w (if (or (= :auto-height grow-type) (and child? (ctl/fill-width? shape))) (:width selrect) (:width size))
                            hh (if (and child? (ctl/fill-height? shape)) (:height selrect) (:height size))]
                        [id {:modifiers (ctm/resize-modifiers (gpt/point (/ w (:width selrect)) (/ hh (:height selrect)))
                                                              (first points)
                                                              (:transform shape (gmt/matrix))
                                                              (:transform-inverse shape (gmt/matrix)))}]))))))
        ids))

(defn stale-texts
  "Auto-grow texts whose stored size is not the measured one, the check of the page when it opens."
  [objects tolerance]
  (into [] (comp (filter auto-grow?)
                 (filter (fn [{:keys [id] :as s}] (when-let [{:keys [width height]} (text-dimensions id)] (gsht/text-size-drifted? s width height tolerance))))
                 (map :id))
        (vals objects)))

(defn- reflow-tree [ids] (into {} (map (fn [id] [id {:modifiers (ctm/reflow-modifiers)}])) ids))
(defn- moved [before after]
  (into #{} (keep (fn [[id s]] (when-not (identical? s (get before id)) id))) after))

(defn- taller
  "The modifiers that give a board the height `to`."
  [board to]
  {:modifiers (ctm/resize-modifiers (gpt/point 1 (/ to (get-in board [:selrect :height]))) (first (:points board)) (:transform board (gmt/matrix)) (:transform-inverse board (gmt/matrix)))})

(defn- follow-boards
  "Boards of the page with a fixed height that was the one of their content, or that their content now overflows: they follow it.
  Never lower than the lowest board of the same width."
  [start objects]
  (let [tops  (keep #(get start %) (:shapes (get start uuid/zero)))
        floor (reduce (fn [m s] (update m (js/Math.round (get-in s [:selrect :width])) (fnil min js/Infinity) (get-in s [:selrect :height]))) {} (filter cfh/frame-shape? tops))
        low   (fn [o id] (let [s (get o id) {:keys [y]} (:selrect s) pad (get-in s [:layout-padding (if (= :simple (:layout-padding-type s)) :p1 :p3)] 0)
                               l (keep (fn [k] (let [c (get o k)] (when (and c (not (:hidden c)) (not (ctl/position-absolute? c)) (= :auto (:layout-item-v-sizing c)))
                                                                    (- (+ (get-in c [:selrect :y]) (get-in c [:selrect :height])) y)))) (:shapes s))]
                           (when (seq l) (+ pad (apply max l)))))]
    (into {} (keep (fn [{:keys [id] :as s}]
                     (when (and (cfh/frame-shape? s) (ctl/flex-layout? s) (not (ctl/auto-height? s)) (not (:component-id s)))
                       (let [b (get objects id) h (get-in b [:selrect :height]) was (low start id) now (low objects id)]
                         (when (and was now (or (> now (+ h 0.5)) (and (< (abs (- was (get-in s [:selrect :height]))) 0.6) (< now (- h 0.5)))))
                           (let [to (max now (get floor (js/Math.round (get-in s [:selrect :width])) 0))]
                             (when (> (abs (- to h)) 0.5)
                               [id to])))))))
          tops)))

(defn settle-page
  "`frames`: boards to lay out again; `texts`: texts whose content changed; `touched`: layers the change wrote.
  `boards`: fixed boards as tall as their content follow it (the page leaves them). `resize`: modifiers asked by hand. Repeats until nothing moves. Returns [objects redo-changes report]."
  [page-id start frames texts touched & {:keys [resize token-resize boards]}]
  (load-page! page-id start)
  (let [step   (fn [[objects redo] tree]
                 (if (seq tree) (let [[o r] (apply-modifiers page-id objects tree)] [o (into redo r)]) [objects redo]))
        ids    (into (set texts) (comp (remove uuid/zero?) (filter #(contains? start %))) frames)
        first' (-> [start []] (step token-resize) (step (text-modifiers start texts)) (step (reflow-tree ids)))
        ;; A size given by hand marks what it moves inside a copy, so everything else must be in its place before.
        first' (if (seq resize)
                 (let [[o r] first' [o' r'] (apply-modifiers page-id o resize :touch? (if boards :asked true) :raw? true)]
                   (step [o' (into r r')] (reflow-tree ids)))
                 first')
        [objects redo passes]
        (loop [[objects redo] first' n 1]
          (let [stale (stale-texts objects 1)
                state (-> [objects redo] (step (text-modifiers objects stale)) (step (reflow-tree ids)))]
            (if (or (= n 6) (= (count redo) (count (second state)))) [objects redo n] (recur state (inc n)))))
        tall   (when boards (follow-boards start objects))
        [objects redo] (let [tree tall]
                         (if (empty? tree) [objects redo] ;; Penpot takes a size that changes less than 1 in 1,000 for a move and leaves it: 2,000 -> 2,001 goes in two steps.
                             (let [grow (fn [[o _ :as state] more] (step state (into {} (map (fn [[id to]] [id (taller (get o id) (+ to more))])) tree)))]
                               (-> [objects redo] (grow 100) (grow 0) (step (reflow-tree (into ids (keys tree))))))))
        report-moved (count (moved start objects))
        _      (when (seq redo) (load-page! page-id objects)) ;; the places of the words are read from a clean layout, not from the one of the last step
        place  (into [] (comp (distinct) (map #(get objects %)) (filter cfh/text-shape?)) (concat touched (moved start objects)))
        redo   (into redo (keep (fn [{:keys [id] :as shape}]
                                  (let [data (position-data shape)]
                                    (when (not= data (:position-data shape))
                                      {:type :mod-obj :id id :page-id page-id
                                       :operations [{:type :set :attr :position-data :val data :ignore-touched true :ignore-geometry true}]}))))
                     place)]
    [objects redo {:texts (count texts) :boards (count ids) :passes passes :taller (mapv #(vector (str %) (:name (get start %)) (get-in objects [% :selrect :height])) (keys tall)) :moved report-moved :placed (count place)}]))

(defn check-page
  "Lays out the whole page again without saving: the layers that would move more than `tolerance`."
  [page-id start tolerance]
  (load-page! page-id start)
  (let [boards (into [] (comp (filter ctl/any-layout?) (map :id)) (vals start))
        texts  (stale-texts start 1)
        [o1 _] (if (seq texts) (apply-modifiers page-id start (text-modifiers start texts)) [start nil])
        [o2 _] (apply-modifiers page-id o1 (reflow-tree boards))]
    {:layers (count start) :boards (count boards) :stale-texts (count texts)
     ;; Where it starts: resized layers with no resized layer inside.
     :origin (let [d   (fn [id k] (- (get-in o2 [id :selrect k] 0) (get-in start [id :selrect k] 0)))
                   big (into #{} (filter #(> (max (abs (d % :width)) (abs (d % :height))) tolerance)) (keys start))]
               (into [] (comp (remove (fn [id] (some big (get-in start [id :shapes]))))
                              (map (fn [id] (let [s (get start id) up (cfh/get-parent-ids start id) sz (fn [o] (mapv #(/ (js/Math.round (* 100 (get-in o [id :selrect %]))) 100) [:width :height]))]
                                              {:id (str id) :name (:name s) :type (:type s) :in (:name (get start (first up))) :board (:name (get start (last (butlast up))))
                                               :from (sz start) :to (sz o2) :sizing [(:layout-item-h-sizing s) (:layout-item-v-sizing s) (:grow-type s)]})))
                              (take 40))
                     big))
     :moved (into [] (keep (fn [[id s]] (let [t (get o2 id) d (fn [k] (abs (- (k (:selrect s) 0) (k (:selrect t) 0))))
                                              m (max (d :width) (d :height)) q (max (d :x) (d :y))]
                                          (when (> (max m q) tolerance) {:id (str id) :name (:name s) :size m :pos q}))))
                  start)}))

(defn wrong-boards
  "The boards to lay out again on a page: the ones whose size, or the size of a layer in them, is not what their layout gives."
  [objects {:keys [moved]}]
  (into #{} (comp (filter #(> (:size %) 0.5))
                  (mapcat (fn [{:keys [id]}] (let [id (uuid/uuid id)] [id (get-in objects [id :parent-id])])))
                  (filter #(ctl/any-layout? (get objects %))))
        moved))

;; --- pictures: the painter of Penpot's own exporter (Skia on the processor, no screen)

(defn- image-ids [shapes]
  (into #{} (keep #(when (map? %) (some-> (or (:fill-image %) (:stroke-image %)) :id)))
        (mapcat (fn [s] (concat (:fills s) (:strokes s) (when (cfh/text-shape? s) (mapcat :fills (tree-seq :children :children (:content s)))))) shapes)))

(defn load-images!
  "The pictures that fill `shapes`. They stay in the renderer."
  [fetch-bytes shapes]
  (p/all (map (fn [id] (p/fmap #(wasm/store-image! id %) (fetch-bytes id))) (remove wasm/image-cached? (image-ids shapes)))))

(defn picture [id scale] (wasm/render-shape-raster id scale :png))
