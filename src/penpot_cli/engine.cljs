;; What the page of Penpot does after a change, without the page: measure the texts and lay out the boards with
;; Penpot's own renderer (render-wasm, started without a screen, as Penpot's exporter does).
(ns penpot-cli.engine
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [penpot-cli.numbers :as numbers]
   [app.common.logging :as l]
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
   [promesa.core :as p]
   [shadow.esm :refer [dynamic-import]]))

;; --- fonts

(defonce stored (atom #{}))
(defonce font-bytes (atom {})) ; face -> the file, to put it again when the renderer starts over

(defn- store-face! [face bytes]
  (wasm/store-font! (assoc face :id (uuid/get-u32 (cfnt/font-id->uuid (:font-id face)))) (js/Uint8Array. bytes))
  (swap! stored conj face))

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

(defn- face-url "Its address in the server." [variants {:keys [font-id weight style]}]
  (let [id (cfnt/font-id->uuid font-id)]
    (if (= uuid/zero id)
      (str "/fonts/" (cfnt/resolve-ttf-file weight style))
      (if-let [v (d/seek #(and (= (:font-id %) id) (= (:font-weight %) weight)) variants)]
        (str "/assets/by-id/" (:ttf-file-id v))
        (some-> (cfnt/resolve-ttf-url id weight style)
                (cfnt/gstatic->proxy-url "/internal/gfonts/font"))))))

(defn font-addresses "Where the fonts that `shapes` use are in the server; a face without one is given as it is." [variants shapes]
  (into #{} (map #(or (face-url variants %) %)) (faces shapes)))

(defn load-fonts!
  "The fonts of `shapes`. All the files are here before the first one goes to the renderer, and they go in the same order: the one that ends first is not the
  first one stored, and the renderer looks for the font of a letter in that order."
  [variants shapes]
  (let [faces (vec (sort-by pr-str (distinct (faces shapes))))]
    (p/let [_ (->> (remove @font-bytes faces)
                   (map (fn [face]
                          (let [url (face-url variants face)]
                            (when-not url (throw (ex-info (str "font without a file: " (pr-str face)) {})))
                            (p/fmap #(swap! font-bytes assoc face %) (server/asset url (str "font " url))))))
                   (p/all))]
      (doseq [face (remove @stored faces)] (store-face! face (get @font-bytes face))))))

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

(defn in-tree-order
  "The layers of `objects` as Penpot's page puts them in the renderer (`set-objects` of render_wasm/api.cljs): from the root, each layer before its children,
  the children in the order of their parent. The order of the map is not used: it comes from the ids, and a board that is made for a picture has a random
  one. What no root reaches goes last, by id."
  [objects]
  (let [seen (into [] (keep #(get objects %)) (cfh/get-children-ids-with-self objects uuid/zero))
        in   (into #{} (map :id) seen)]
    (into seen (sort-by (comp str :id) (remove #(in (:id %)) (vals objects))))))

(defn load-page!
  "Puts a page in the renderer; when it is the one already there, only the layers that changed."
  ([objects] (load-page! nil objects))
  ([page-id objects]
   (let [{old :objects id :page-id size :size} @loaded]
     (if (and page-id (= id page-id) (<= (count objects) size))
       (put-shapes! (into [] (remove #(identical? % (get old (:id %)))) (in-tree-order objects)))
       (let [size (+ 2000 (count objects))]
         (h/call rw/internal-module "_init_shapes_pool" size)
         (put-shapes! (in-tree-order objects))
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

(defn- outer-first
  "Penpot measures how far a layer of a copy moved from the last of its parents in this list, and a map of more than eight layers is in the order of their
  ids, which are random: the same change marked other layers as moved by hand (\"geometry-group\") each time. From the outside in, the nearest one counts."
  [transforms objects]
  (sort-by (fn [[id _]] (count (cfh/get-parent-ids objects id))) transforms))

(defn- goes-with? "Whether the size of a layer comes from one of the tree with no layout between them." [objects tree id]
  (loop [s (get objects id) n 0]
    (let [p (get objects (:parent-id s))]
      (cond (or (nil? p) (= (:id p) (:id s)) (> n 200)) false
            (and (:layout p) (not (:layout-item-absolute s))) false
            (contains? tree (:id p)) true
            :else (recur p (inc n))))))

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
        ignore     (hm/calculate-ignore-tree-wasm (outer-first transforms objects) objects transform)
        changes    (-> (pcb/empty-changes nil page-id)
                       (cls/generate-update-shapes ids update' objects
                                                   {:attrs hm/transform-attrs :ignore-tree ignore :ignore-touched (not touch?)}))
        changes    (cond-> changes (seq (:redo-changes changes)) (pcb/resize-parents ids))
        changes    (cond-> changes touch? (keep-tokens page-id objects ids))
        changes    (whole-numbers changes page-id ids)
        after      (pcb/lookup-objects changes)
        ;; `touch?` :asked -> only the layers of the tree are marked as changed by hand, not what a layout moves inside: it gives them their size.
        ;; What has no layout above goes with the size of its frame, a drawing in its photo, and is marked as in the page: an update must not give it the size of its component.
        unmark     (when (= touch? :asked)
                     (into [] (keep (fn [id] (let [a (:touched (get objects id)) b (:touched (get after id))] (when (and (not (contains? modif-tree id)) (not= (or a #{}) (or b #{})) (not (goes-with? objects modif-tree id))) [id a])))) ids))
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

;; --- pictures: the painter of Penpot's own exporter (Skia on the processor, no screen)

(defn- image-ids [shapes]
  (into #{} (keep #(when (map? %) (some-> (or (:fill-image %) (:stroke-image %)) :id)))
        (mapcat (fn [s] (concat (:fills s) (:strokes s) (when (cfh/text-shape? s) (mapcat :fills (tree-seq :children :children (:content s)))))) shapes)))

(defonce image-bytes (atom {})) ; the pictures of the last command, to put them again when the renderer starts over

(defn load-images!
  "The pictures that fill `shapes`. They stay in the renderer."
  [fetch-bytes shapes]
  (let [ids (vec (sort-by str (image-ids shapes)))]
    (p/let [_ (->> (remove @image-bytes ids)
                   (map (fn [id] (p/fmap #(swap! image-bytes assoc id %) (fetch-bytes id))))
                   (p/all))]
      (swap! image-bytes select-keys ids)
      (doseq [id (remove wasm/image-cached? ids)] (wasm/store-image! id (get @image-bytes id))))))

(defonce ^:private renderer (atom nil)) ; the compiled code of the renderer, to start a new one in a few milliseconds

(defn- new-renderer!
  "A renderer that has done nothing yet, as the one of a process that starts: what `app.wasm/init!` of Penpot's exporter does, with the compiled module kept
  so that it is not compiled again. The old one goes to the garbage."
  []
  (let [dir wasm/artifact-dir]
    (p/let [{:keys [compiled factory]}
            (or @renderer
                (p/let [mod      (dynamic-import (str "file://" (path/resolve dir "render-wasm.js")))
                        compiled (js/WebAssembly.compile (fs/readFileSync (path/resolve dir "render-wasm.wasm")))]
                  (reset! renderer {:compiled compiled :factory (unchecked-get mod "default")})))
            module (factory #js {:instantiateWasm (fn [imports success] (.then (js/WebAssembly.instantiate compiled imports) success) #js {})
                                 :locateFile (fn [p] (path/resolve dir p))
                                 :printErr (fn [text] (l/warn :wasm text))})]
      (set! rw/internal-module module)
      (h/call module "_init_headless" 1920 1080)
      (set! rw/context-initialized? true))))

(defn- only-what-paints
  "The layer `id`, what is inside it and the layers above it, each one with no other child than the next one: what the renderer needs to paint it. The rest of
  the page (25,000 layers in some files) would be put again for each picture."
  [objects id]
  (let [up (vec (reverse (cfh/get-parent-ids objects id)))
        chain (zipmap up (concat (rest up) [id]))]
    (-> (into {} (map (fn [i] [i (assoc (get objects i) :shapes [(chain i)])])) up)
        (into (map (fn [i] [i (get objects i)])) (cfh/get-children-ids-with-self objects id)))))

(defn picture
  "The picture of the layer `id` of `objects`, a promise. Something in the renderer stays from a picture to the next one: a picture painted after a big one
  came out with other edges in some vectors than the same picture painted first. So each one is painted in a renderer that starts new, with only the layer,
  its fonts and its images, and does not depend on the ones that went before."
  [objects id scale]
  (p/let [_ (new-renderer!)]
    (let [objects (only-what-paints objects id) shapes (vals objects)]
      (reset! stored #{})
      (doseq [face (sort-by pr-str (distinct (faces shapes))) :let [bytes (get @font-bytes face)] :when bytes] (store-face! face bytes))
      (doseq [image (sort-by str (image-ids shapes)) :let [bytes (get @image-bytes image)] :when bytes] (wasm/store-image! image bytes))
      (let [size (+ 2000 (count objects))]
        (h/call rw/internal-module "_init_shapes_pool" size)
        (put-shapes! (in-tree-order objects))
        (swap! loaded assoc :size size :page-id nil :objects objects)))
    (wasm/render-shape-raster id scale :png)))
