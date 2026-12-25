;; More operations: rows, columns and cells of a grid, masks, booleans, paths, pages, colours, typographies, tokens and "update main".
;; As in layers.cljs, each one is the event of the page, with the same shared functions; its name is beside it.
(ns penpot-cli.more
  (:require
   ["@penpot/svgo$default" :as svgo]
   [app.common.data :as d]
   [app.common.files.changes :as ch]
   [app.common.files.changes-builder :as pcb]
   [app.common.files.helpers :as cfh]
   [app.common.files.shapes-builder :as sb]
   [app.common.files.tokens :as cfo]
   [app.common.geom.point :as gpt]
   [app.common.geom.rect :as grc]
   [app.common.logic.libraries :as cll]
   [app.common.logic.tokens :as clo]
   [app.common.path-names :as cpn]
   [app.common.render-wasm.helpers :as h]
   [app.common.render-wasm.mem :as mem]
   [app.common.render-wasm.mem.heap32 :as mem.h32]
   [app.common.render-wasm.serializers :as sr]
   [app.common.render-wasm.wasm :as rw]
   [app.common.schema :as sm]
   [app.common.svg :as csvg]
   [app.common.svg.path :as svg.path]
   [app.common.types.color :as ctc]
   [app.common.types.component :as ctk]
   [app.common.types.components-list :as ctkl]
   [app.common.types.container :as ctn]
   [app.common.types.path :as path]
   [app.common.types.path.impl :as path.impl]
   [app.common.types.shape :as cts]
   [app.common.types.shape.layout :as ctl]
   [app.common.types.text :as txt]
   [app.common.types.token :as cto]
   [app.common.types.tokens-lib :as ctob]
   [app.common.types.typography :as ctt]
   [app.common.uuid :as uuid]
   [app.main.data.style-dictionary :as sd]
   [cuerdas.core :as str]
   [penpot-cli.edit :as edit]
   [penpot-cli.engine :as engine]
   [penpot-cli.layers :as l :refer [no asked commit in-copy? libraries named objects-of page-of start steps the-id update-shapes]]
   [penpot-page.attributes :as page]
   [promesa.core :as p]
   [tubax.core :as tubax]))

(defn- bare "Changes that move nothing in a page." [st changes]
  (let [redo (vec (:redo-changes changes))] (-> st (update :data ch/process-changes redo false) (update :redo into redo))))
(defn- on-file [st] (-> (pcb/empty-changes nil) (pcb/with-library-data (:data st))))
(defn- only! [e what & ks] (when-let [odd (seq (remove (into #{:op} ks) (keys e)))] (no what " does not take " (str/join ", " (map name odd)))))
(defn- word! [v what] (if (and (string? v) (seq (str/trim v))) (str/trim v) (no what " needs letters")))

;; --- grids by hand

(defn- the-grid [st id]
  (let [id (the-id st id) page-id (page-of st id) shape (get (objects-of st page-id) id)]
    (when-not (ctl/grid-layout? shape) (no (:name shape) " is not a grid"))
    (when (or (ctk/in-component-copy? shape) (in-copy? (objects-of st page-id) id)) (no "the rows and cells of a copy come from its component"))
    [page-id shape]))

(def ^:private track-types #{:percent :flex :auto :fixed})
(defn- track [st {:keys [id kind index type value to] :as e}] ;; dwsl/add-, remove-, change- and reorder-layout-track
  (only! e "track" :id :kind :do :index :type :value :to :content)
  (let [[page-id grid] (the-grid st id) row? (case kind "row" true "column" false (no "kind is row or column")) id (:id grid)
        attr (if row? :layout-grid-rows :layout-grid-columns) n (count (get grid attr))
        type (when type (or (track-types (keyword type)) (no "type is percent, flex, auto or fixed")))
        _    (when-not (or (nil? value) (and (number? value) (not (neg? value)))) (no "value is a number"))
        there (fn [i last] (if (and (int? i) (<= 0 i last)) i (no "there are " n " " kind "s, from 0")))
        do'  (fn [f] (update-shapes (asked st id) page-id [id] f {:with-objects? true} {:frames [id]}))]
    (case (:do e)
      "add"    (let [v {:type (or type (no "type is missing")) :value value}]
                 (when index (there index n))
                 (do' (fn [s _] (if row? (ctl/add-grid-row s v index) (ctl/add-grid-column s v index)))))
      "remove" (let [i (there index (dec n))] (do' (fn [s objects] (if row? (ctl/remove-grid-row s i objects) (ctl/remove-grid-column s i objects)))))
      "change" (let [i (there index (dec n)) v (d/without-nils {:type type :value value})]
                 (when (empty? v) (no "type or value is missing"))
                 (do' (fn [s _] (update-in s [attr i] merge v))))
      "move"   (let [i (there index (dec n)) j (there to (dec n)) c? (not (false? (:content e)))]
                 (do' (fn [s _] (if row? (ctl/reorder-grid-row s i j c?) (ctl/reorder-grid-column s i j c?)))))
      (no "do is add, remove, change or move"))))

(defn- cells-mode [mode id] ;; dwsl/change-cells-mode, for one cell
  (fn [shape objects]
    (let [{:keys [row column position row-span column-span]} (get-in shape [:layout-grid-cells id])]
      (case mode
        :auto   (cond-> shape
                  (or (contains? #{:area :manual} position) (> row-span 1) (> column-span 1))
                  (-> (d/update-in-when [:layout-grid-cells id] assoc :shapes [] :position :auto) (d/update-in-when [:layout-grid-cells id] dissoc :area-name)
                      (ctl/resize-cell-area row column row column 1 1) (ctl/assign-cells objects)))
        :manual (cond-> shape
                  (contains? #{:area :auto} position)
                  (-> (d/assoc-in-when [:layout-grid-cells id :position] :manual) (d/update-in-when [:layout-grid-cells id] dissoc :area-name) (ctl/assign-cells objects)))
        :area   (let [{:keys [first-row first-column last-row last-column]} (ctl/cells-coordinates [(get-in shape [:layout-grid-cells id])]) cell (ctl/get-cell-by-position shape first-row first-column)]
                  (-> shape (ctl/resize-cell-area (:row cell) (:column cell) first-row first-column (inc (- last-row first-row)) (inc (- last-column first-column))) (ctl/assign-cells objects)
                      (d/update-in-when [:layout-grid-cells (:id cell)] assoc :position :area)))))))

(defn- cell [st {:keys [id] :as e}] ;; `layoutCell` of the plugins: one event for each value, in this order
  (only! e "cell" :id :position :row :column :row-span :rowSpan :column-span :columnSpan :area-name :areaName :align-self :alignSelf :justify-self :justifySelf)
  (let [id (the-id st id) page-id (page-of st id) e (l/kebab-map (dissoc e :op :id)) [_ grid] (the-grid st (:parent-id (get (objects-of st page-id) id))) gid (:id grid)
        where (fn [st] (or (ctl/get-cell-by-shape-id (get (objects-of st page-id) gid) id) (no "the layer has no cell: it is absolute")))
        do'   (fn [f] (fn [st] (let [c (where st)] (update-shapes st page-id [gid] (f c) {:with-objects? true} {:frames [gid]}))))
        place (fn [k] (when-let [v (get e k)]
                        (when-not (and (int? v) (pos? v)) (no (name k) " is a number from 1"))
                        (do' (fn [c] (fn [s objects] (let [was (select-keys c [:row :column :row-span :column-span]) now (assoc was k v)]
                                                       (-> s (ctl/resize-cell-area (:row was) (:column was) (:row now) (:column now) (:row-span now) (:column-span now)) (ctl/assign-cells objects))))))))
        give  (fn [k v] (when (some? v) (do' (fn [c] (fn [s _] (d/update-in-when s [:layout-grid-cells (:id c)] d/patch-object {k v}))))))
        one   (fn [k ok?] (when-let [v (get e k)] (or (ok? (keyword v)) (no (name k) " cannot be " v))))]
    (when (empty? e) (no "no change given"))
    (let [mode (one :position ctl/grid-position-types)]
      (steps (asked st gid)
             [(when mode (do' (fn [c] (cells-mode mode (:id c))))) (place :row) (place :column) (place :row-span) (place :column-span) (give :area-name (:area-name e))
              (give :align-self (one :align-self ctl/grid-cell-align-self-types)) (give :justify-self (one :justify-self ctl/grid-cell-justify-self-types))]))))

;; --- masks, booleans, paths

(defn- mask [st e] ;; dwg/mask-group
  (only! e "mask" :ids :id :as :name)
  (let [[page-id shapes] (l/layers-to-join st (or (:ids e) [(:id e)])) one (first shapes)
        [group changes] (if (and (= 1 (count shapes)) (= :group (:type one))) [one (start st page-id)] (l/new-group st page-id shapes "Mask"))
        gid (:id group)
        changes (-> changes
                    (pcb/update-shapes (:shapes group) #(assoc % :constraints-h :scale :constraints-v :scale))
                    (pcb/update-shapes [gid] #(assoc % :masked-group true :selrect (:selrect one) :points (:points one) :transform (:transform one) :transform-inverse (:transform-inverse one)))
                    (pcb/resize-parents [gid]))]
    (p/let [st (commit (asked st gid) page-id changes :frames [gid])]
      (l/into-place (named st e gid) (select-keys e [:name]) gid))))

(defn- unmask [st e] ;; dwg/unmask-group
  (only! e "unmask" :id)
  (let [id (the-id st (:id e)) page-id (page-of st id) shape (get (objects-of st page-id) id)]
    (when-not (cfh/mask-shape? shape) (no (:name shape) " is not a mask"))
    (when (in-copy? (objects-of st page-id) id) (no "it is inside a copy: change its component"))
    (commit (asked st id) page-id (-> (start st page-id) (pcb/update-shapes [id] #(dissoc % :masked-group)) (pcb/resize-parents [id])))))

(defn- drawn-bool "wasm.api/calculate-bool: the page asks its renderer for the drawing of a boolean." [shape objects]
  (let [all (into [] (mapcat #(cfh/get-children-with-self objects %)) (:shapes shape)) ids (vec (:shapes shape))]
    (h/call rw/internal-module "_start_temp_objects")
    (try
      (h/call rw/internal-module "_init_shapes_pool" (count all))
      (engine/put-shapes! all)
      (let [offset (mem/alloc->offset-32 (mem/get-alloc-size ids 16)) heap (mem/get-heap-u32)]
        (reduce (fn [offset id] (mem.h32/write-uuid offset heap id)) offset (rseq ids))
        (let [offset (mem/->offset-32 (h/call rw/internal-module "_calculate_bool" (sr/translate-bool-type (:bool-type shape)))) heap (mem/get-heap-u32)]
          (path.impl/path-data (path/from-bytes (mem/slice heap (+ offset 1) (* (aget heap offset) path.impl/SEGMENT-U32-SIZE))))))
      (finally (mem/free) (h/call rw/internal-module "_end_temp_objects")))))

(defn- boolean' [st e] ;; dwb/create-bool
  (only! e "boolean" :ids :type :as :name)
  (let [type (or (cts/bool-types (keyword (:type e))) (no "type is " (str/join ", " (map name cts/bool-types)))) [page-id _] (l/layers-to-join st (:ids e)) objects (objects-of st page-id)
        ids (cfh/clean-loops objects (into #{} (map #(the-id st %)) (:ids e)))
        shapes (into [] (comp (map (d/getf objects)) (remove cfh/frame-shape?) (remove ctk/is-variant?) (remove #(ctn/has-any-copy-parent? objects %))) (cfh/order-by-indexed-shapes objects ids))
        _    (when-not (and (< 1 (count ids)) (= (count shapes) (count ids))) (no "a boolean is made of two or more drawings, not of boards"))
        turned (reverse shapes) id (uuid/next) head (if (= type :difference) (first turned) (last turned))
        head (cond-> head (and (contains? head :svg-attrs) (empty? (:fills head))) (assoc :fills (path/get-default-bool-fills)))
        shape (-> {:id id :type :bool :bool-type type :frame-id (:frame-id head) :parent-id (:parent-id head) :name (str/capital (name type)) :shapes (into [] d/xf:map-id turned)}
                  (merge (select-keys head path/bool-style-properties)) (cts/setup-shape))
        shape (path/update-geometry shape (drawn-bool shape objects))
        changes (-> (start st page-id) (pcb/add-object shape {:index (inc (cfh/get-position-on-parent objects (:id head)))})
                    (pcb/update-shapes (map :id shapes) ctl/remove-layout-item-data) (pcb/change-parent id shapes))]
    (p/let [st (commit st page-id changes)]
      (l/into-place (named st e id) (select-keys e [:name]) id))))

(defn- drawing [d]
  (let [segments (try (vec (svg.path/parse d)) (catch :default _ (no "d is not a drawing: " d)))]
    (when-not (and (seq segments) (sm/validate path/schema:segments segments)) (no "d is not a drawing: " d))
    (let [selrect (path/calc-selrect segments)] {:content (path/from-plain segments) :selrect selrect :points (grc/rect->points selrect)})))

(defn- path' [st {:keys [d id] :as e}] ;; createPath and `d` of the plugins
  (let [drawn (drawing (word! d "d")) give (fn [st page-id id] (update-shapes st page-id [id] #(merge % drawn)))]
    (if id
      (let [id (the-id st id) page-id (page-of st id) objects (objects-of st page-id) shape (get objects id)]
        (only! e "path with id" :id :d)
        (when-not (cfh/path-shape? shape) (no (:name shape) " is not a path"))
        (when (some #(cfh/bool-shape? (get objects %)) (cfh/get-parent-ids objects id)) (no (:name shape) " is inside a boolean: its drawing would not follow"))
        (give (asked st id) page-id id))
      (let [page-id (l/the-page st e) shape (cts/setup-shape {:type :path :content [{:command :move-to :params {:x 0 :y 0}} {:command :line-to :params {:x 100 :y 100}}]}) id (:id shape)]
        (p/let [st (commit st page-id (pcb/add-object (start st page-id) shape)) st (give (named st e id) page-id id)]
          (l/into-place st (dissoc e :d) id))))))

;; --- pages

(defn- the-page-id [st v]
  (cond (nil? v) (no "page is missing") (= "$" (first v)) (the-id st v)
        :else (let [l (keep (fn [[id p]] (when (or (= v (:name p)) (= v (str id))) id)) (get-in st [:data :pages-index]))]
                (case (count l) 1 (first l) 0 (no "no page " v) (no (count l) " pages are called " v ": use the id")))))

(defn- mod-page [st id values]
  (let [page (get-in st [:data :pages-index id])] (bare st (pcb/mod-page (pcb/with-page (on-file st) page) page values))))
(defn- values-of-page [st id e]
  (let [name (when (contains? e :name) (word! (:name e) "a name")) background (:background e)]
    (when (and background (not (re-matches #"#[0-9a-fA-F]{6}" background))) (no "background is a colour, #rrggbb"))
    (cond-> st name (mod-page id {:name name}) background (mod-page id {:background background :background-token nil}))))

(defn- order-page [st id index]
  (let [pages (get-in st [:data :pages])]
    (when-not (and (int? index) (< -1 index (count pages))) (no "index is the place of the page, from 0 to " (dec (count pages))))
    (bare st (pcb/move-page (on-file st) id index (d/index-of pages id)))))

(defn- new-page [st e] ;; dw/create-page
  (only! e "new-page" :name :background :index :as)
  (let [id (uuid/next) st (bare st (pcb/add-empty-page (on-file st) id (cfh/generate-unique-name "Page" (cfh/get-used-names (get-in st [:data :pages-index])) :immediate-suffix? true)))]
    (cond-> (values-of-page (assoc-in st [:names (or (:as e) "$page")] id) id e) (:index e) (order-page id (:index e)))))

(defn- set-page [st e] ;; dw/rename-page, dw/change-canvas-color, the order by hand
  (only! e "set-page" :page :name :background :index)
  (let [id (the-page-id st (:page e))] (cond-> (values-of-page st id e) (:index e) (order-page id (:index e)))))

(defn- remove-page [st e] ;; dw/delete-page
  (only! e "remove-page" :page)
  (let [id (the-page-id st (:page e)) page (get-in st [:data :pages-index id])]
    (when (= 1 (count (get-in st [:data :pages]))) (no "a file keeps at least one page"))
    (bare st (-> (reduce #(pcb/delete-component %1 %2 id) (on-file st) (into [] (comp (filter #(true? (:main-instance %))) (map :component-id)) (vals (:objects page))))
                 (pcb/del-page page)))))

(defn- duplicate-page [st e] ;; dw/duplicate-page
  (only! e "duplicate-page" :page :name :index :as)
  (let [page-id (the-page-id st (:page e)) new-page-id (uuid/next) fdata (:data st) pages (:pages-index fdata) page (get pages page-id)
        name'   (cfh/generate-unique-name (:name page) (cfh/get-used-names pages) :suffix-fn (fn [n] (str " (copy)" (when (> n 1) (str " " n)))))
        objects (update-vals (:objects page) #(dissoc % :use-for-thumbnail))
        mains   (into #{} (keep #(when (and (ctk/main-instance? (val %)) (not (ctk/is-variant? (val %)))) (key %))) objects)
        gone    (into #{} (mapcat #(cfh/get-children-ids objects %)) mains)
        copy    (fn [objs id shape]
                  (let [[new-shape new-shapes] (ctn/make-component-instance page (ctkl/get-component fdata (:component-id shape)) fdata (gpt/point (:x shape) (:y shape))
                                                                            {:keep-ids? true :force-frame-id (:frame-id shape) :force-parent-id (when (not= (:parent-id shape) uuid/zero) (:parent-id shape))})]
                    (merge (assoc objs id new-shape) (into {} (map (juxt :id identity)) new-shapes))))
        variants (filter ctk/is-variant? (vals objects))
        ids     (reduce (fn [m s] (assoc m (:id s) (uuid/next) (:component-id s) (uuid/next) (:variant-id s) (uuid/next))) {} variants)
        fresh   (fn [s] (cond-> s (contains? s :component-id) (assoc :component-id (get ids (:component-id s))) (contains? s :variant-id) (assoc :variant-id (get ids (:variant-id s)))))
        objects (reduce (fn [objs [id shape]] (cond (contains? mains id) (copy objs id shape) (contains? gone id) objs (contains? ids id) (assoc objs id (fresh shape)) :else (assoc objs id shape))) {} objects)
        objects (reduce-kv (fn [objs _ {:keys [id parent-id frame-id] :as shape}]
                             (assoc objs (get ids id id) (-> shape (assoc :id (get ids id id) :parent-id (get ids parent-id parent-id) :frame-id (get ids frame-id frame-id))
                                                             (cond-> (contains? shape :shapes) (assoc :shapes (mapv #(get ids % %) (:shapes shape)))))))
                           {} objects)
        page    (assoc page :name name' :id new-page-id :objects objects)
        changes (reduce (fn [c main]
                          (let [comp (ctkl/get-component fdata (:component-id main))]
                            (pcb/add-component c (get ids (:component-id main)) (:path comp) (:name comp) [] (get ids (:id main)) new-page-id (:annotation comp) (get ids (:variant-id main)) (:variant-properties comp))))
                        (-> (on-file st) (pcb/add-page new-page-id page) (pcb/with-page page) (pcb/with-objects objects)) variants)]
    (cond-> (values-of-page (assoc-in (bare st changes) [:names (or (:as e) "$page")] new-page-id) new-page-id e) (:index e) (order-page new-page-id (:index e)))))

;; --- colours and typographies of the library

(defn- asset [st kind v word]
  (cond (nil? v) (no "the " word " is missing") (= "$" (first v)) (the-id st v)
        :else (let [l (keep (fn [[id c]] (when (or (= v (str id)) (= v (cpn/merge-path-item (:path c) (:name c)))) id)) (get-in st [:data kind]))]
                (case (count l) 1 (first l) 0 (no "no " word " " v) (no (count l) " " word "s are called " v ": use the id")))))
(defn- laid [st redo edits]
  (if (and (empty? redo) (empty? edits)) (p/resolved st)
      (p/let [r ((:lay st) (:data st) (ch/process-changes (:data st) redo false) redo edits)] (-> st (assoc :data (:data r)) (update :redo into (:redo r))))))
(defn- use-asset "sync-file: the layers of the file that use it." [st kind id]
  (let [fid (:id (:file st)) changes (cll/generate-sync-file-changes (pcb/empty-changes nil) nil kind fid id fid (libraries st) fid)]
    (p/let [st (laid st (vec (:redo-changes changes)) nil)] (update st :assets (fnil conj #{}) [kind id]))))

(defn- color-values [e c]
  (let [e (l/kebab-map (dissoc e :op :id :as)) [path n] (when (:name e) (cpn/split-group-name (word! (:name e) "a name")))]
    (when-let [v (:color e)] (when-not (re-matches #"#[0-9a-fA-F]{6}" (str v)) (no "color is #rrggbb")))
    (l/valid! ctc/schema:library-color
              (d/without-nils (cond-> c (:name e) (assoc :path path :name n) (:color e) (-> (assoc :color (str/lower (:color e))) (dissoc :gradient :image)) (contains? e :opacity) (assoc :opacity (:opacity e))
                                      (:gradient e) (-> (assoc :gradient (update (l/plain (:gradient e)) :type keyword)) (dissoc :color :image))))
              "a colour")))
(defn- color [st e] ;; dwl/add-color, dwl/update-color
  (only! e "color" :id :as :name :color :opacity :gradient)
  (if (:id e)
    (let [id (asset st :colors (:id e) "colour")] (use-asset (bare st (pcb/update-color (on-file st) (color-values e (get-in st [:data :colors id])))) :colors id))
    (let [id (uuid/next)] (when-not (:name e) (no "name is missing"))
         (named (bare st (pcb/add-color (on-file st) (color-values (merge (if (:gradient e) {} {:color "#000000"}) {:opacity 1} e) {:id id}))) e id))))
(defn- remove-color [st e] (only! e "remove-color" :id) (bare st (pcb/delete-color (on-file st) (asset st :colors (:id e) "colour"))))

(defn- typography-values [st e now]
  (let [e (dissoc e :op :id :as :name) odd (remove #{:font-family :font-weight :font-style :font-size :line-height :letter-spacing :text-transform} (keys (l/kebab-map e)))]
    (when (seq odd) (no "a typography does not take " (str/join ", " (map name odd))))
    (if (empty? e) {} (l/text-values st {:content {:text "x" :font-family (:font-family now) :font-weight (:font-weight now) :font-style (:font-style now)}} e))))
(defn- typography [st e] ;; dwl/add-typography, dwl/update-typography
  (let [with-name (fn [t] (if (:name e) (let [[path n] (cpn/split-group-name (word! (:name e) "a name"))] (assoc t :path path :name n)) t))
        made (fn [t] (l/valid! ctt/schema:typography (with-name (merge t (typography-values st e t))) "a typography"))]
    (if (:id e)
      (let [id (asset st :typographies (:id e) "typography")] (use-asset (bare st (pcb/update-typography (on-file st) (made (get-in st [:data :typographies id])))) :typographies id))
      (let [_ (when-not (:name e) (no "name is missing")) t (made (ctt/make-typography {}))] (named (bare st (pcb/add-typography (on-file st) t)) e (:id t))))))
(defn- remove-typography [st e] (only! e "remove-typography" :id) (bare st (pcb/delete-typography (on-file st) (asset st :typographies (:id e) "typography"))))

(defn- apply-typography [st {:keys [id typography library] :as e}] ;; dwt/apply-typography
  (only! e "apply-typography" :id :typography :library)
  (let [id (the-id st id) page-id (page-of st id) shape (get (objects-of st page-id) id)
        lib (if library (or (some #(when (or (= library (:name %)) (= library (str (:id %)))) %) (vals (libraries st))) (no "no library " library)) (get (libraries st) (:id (:file st))))
        tid (asset (assoc st :data (:data lib)) :typographies typography "typography")
        attrs (-> (get-in lib [:data :typographies tid]) (assoc :typography-ref-file (:id lib) :typography-ref-id tid) (dissoc :id :name))]
    (when-not (cfh/text-shape? shape) (no (:name shape) " is not a text"))
    (update-shapes (asked st id) page-id [id] #(txt/update-text-content % (fn [n] (or (txt/is-text-node? n) (txt/is-paragraph-node? n))) d/txt-merge attrs) nil {:texts [id]})))

;; --- tokens

(defn- own-tokens [st]
  (when-not (= (cfo/get-effective-tokens-source (:data st)) (:id (:file st))) (no "the tokens of this file are in another one (its library): change them there"))
  (cfo/get-tokens-lib (:data st)))
(defn- the-set [lib v] (or (when lib (or (ctob/get-set-by-name lib v) (some #(when (= v (str (ctob/get-id %))) %) (ctob/get-sets lib)))) (no "no set of tokens " v)))

(defn new-values
  "The layers of a file that use tokens whose value is another one now, page by page: what propagate-workspace-tokens does. page-id -> state for `lay`."
  [data now was fonts & [only]]
  (into {} (keep (fn [[page-id {:keys [objects]}]]
                   (let [r (edit/with-values page-id objects (or (when only (get only page-id [])) (keep (fn [[id s]] (when (seq (:applied-tokens s)) id)) objects)) now was fonts)
                         ids (into #{} (comp (map :id) (filter #(cfh/text-shape? (get objects %)))) (:redo r))]
                     (when (or (seq (:redo r)) (seq (:token-resize r))) [page-id (assoc r :texts (into (set (:texts r)) ids))]))))
        (:pages-index data)))

(defn backgrounds "update-canvas-background: the pages whose colour is not the one of its token." [data now]
  (into [] (keep (fn [[id p]] (let [c (some-> (get-in now [(:background-token p) :resolved-value]) page/value->color :color)]
                                (when (and c (not= c (:background p))) {:type :mod-page :id id :background c :background-token (:background-token p)})))) (:pages-index data)))

(defn stale "page-id -> ids of the layers with a value that is not the one of their token any more." [data now fonts]
  (into {} (keep (fn [[page-id {:keys [objects]}]] (let [l (into [] (comp (filter #(seq (:applied-tokens %))) (filter #(seq (edit/stale % now fonts))) (map :id)) (vals objects))] (when (seq l) [page-id l]))))
        (:pages-index data)))

(defn- values-now "With the tokens of the file itself or of the library that gives them to it." [st data]
  (let [sid (cfo/get-effective-tokens-source data) own? (= sid (:id (:file st)))]
    (p/catch (p/do (edit/token-values {:data data} (if own? {:data data} (get (libraries st) sid)))) (fn [_] {}))))
(defn- propagate [st before]
  (p/let [was (values-now st before) now (values-now st (:data st)) pages (new-values (:data st) now was (:fonts st))
          st (laid st (into [] (mapcat :redo) (vals pages)) pages)
          st (let [b (backgrounds (:data st) now)] (if (seq b) (bare st {:redo-changes b}) st))]
    (assoc st :tokens now :new-tokens true)))

(defn- used? [data n] (some (fn [p] (some (fn [s] (some #{n} (vals (:applied-tokens s)))) (vals (:objects p)))) (vals (:pages-index data))))

(defn- token [st e] ;; dwtl/create-token, dwtl/update-token, and the values to the layers as its form does
  (only! e "token" :set :name :type :value :description :rename :remove)
  (let [lib (own-tokens st) sid (ctob/get-id (the-set lib (:set e))) n (word! (:name e) "a token") before (:data st)
        old (some #(when (= n (:name %)) %) (vals (ctob/get-tokens lib sid)))]
    (if (:remove e)
      (propagate (bare st (pcb/set-token (on-file st) sid (:id (or old (no "no token " n " in " (:set e)))) nil)) before)
      (let [type (or (:type e) (when old (cto/token-type->dtcg-token-type (:type old))) (no "type is missing")) name' (or (:rename e) n)
            _    (when-not (cto/dtcg-token-type->token-type type) (no "not a type of token: " type))
            _    (when-not (or old (contains? e :value)) (no "value is missing"))
            made (if (contains? e :value) (cfo/convert-dtcg-token {"name" name' "type" type "value" (js->clj (clj->js (:value e))) "description" (:description e)})
                     (d/without-nils {:name name' :type (:type old) :value (:value old) :description (:description e)}))
            _    (when (and old (not= (:type made) (:type old))) (no "a token does not change its type: remove it and make it again"))
            tree (ctob/tokens-tree (into {} (remove #(= n (:name (val %)))) (ctob/get-tokens lib sid)))
            _    (when-not (sm/validate (cfo/make-token-schema tree (:type made) nil) (into {} (ctob/make-token made))) (no "not a valid token: " (pr-str made)))
            _    (when (and (:rename e) (used? before n)) (no "\"" n "\" is used by layers and they would keep the old name: make the new token, change the layers and remove this one"))
            new  (ctob/make-token (if old (merge (into {} old) made) made))
            st'  (bare st (pcb/set-token (on-file st) sid (:id new) new)) lib' (cfo/get-tokens-lib (:data st'))]
        (p/let [all (sd/resolve-tokens (merge (ctob/get-all-tokens-map lib') (ctob/get-tokens lib' sid))) v (get all name')]
          (when (or (seq (:errors v)) (nil? (:resolved-value v))) (no "the value of " name' " cannot be worked out: " (pr-str (:value new))))
          (propagate st' before))))))

(defn- token-set [st e] ;; dwtl/create-token-set, rename-, delete-, set-enabled-
  (only! e "token-set" :name :rename :remove :on)
  (let [lib (own-tokens st) before (:data st) n (ctob/normalize-set-name (word! (:name e) "a set")) old (when lib (ctob/get-set-by-name lib n))]
    (cond
      (:remove e) (propagate (bare st (pcb/set-token-set (on-file st) (ctob/get-id (the-set lib n)) nil)) before)
      (:rename e) (let [to (ctob/normalize-set-name (:rename e))]
                    (when (ctob/get-set-by-name lib to) (no "there is a set " to))
                    (propagate (bare st (pcb/rename-token-set (on-file st) (ctob/get-id (the-set lib n)) to)) before))
      :else
      (let [made (when-not old (ctob/make-token-set {:name n})) id (ctob/get-id (or old made))
            _    (when (and old (nil? (:on e))) (no "there is a set " n))
            st   (cond-> st made (bare (pcb/set-token-set (on-file st) id made)))]
        (propagate (cond-> st (some? (:on e)) (bare (clo/generate-set-enabled-token-set (on-file st) (cfo/get-tokens-status (:data st)) (cfo/get-tokens-lib (:data st)) id (boolean (:on e))))) before)))))

(defn- theme [st e] ;; dwtl/create-token-theme, update-, delete-, set-token-theme-active
  (only! e "theme" :name :sets :on :rename :remove)
  (let [lib (or (own-tokens st) (no "make a set of tokens first")) before (:data st)
        split (fn [s] (let [l (map str/trim (str/split s "/"))] [(str/join "/" (butlast l)) (last l)]))
        [group n] (split (word! (:name e) "a theme")) old (ctob/get-theme-by-name lib group n)
        sets (when (:sets e) (into #{} (map #(ctob/get-name (the-set lib %))) (:sets e)))]
    (if (:remove e)
      (propagate (bare st (pcb/set-token-theme (on-file st) (ctob/get-id (or old (no "no theme " (:name e)))) nil)) before)
      (let [[group' n'] (if (:rename e) (split (:rename e)) [group n])
            _    (when (and (:rename e) (nil? old)) (no "no theme " (:name e)))
            made (if old (assoc old :group group' :name n' :sets (or sets (:sets old))) (ctob/make-token-theme {:group group :name n :sets (or sets #{})}))
            id   (ctob/get-id made)
            st   (cond (nil? old) (bare st (pcb/set-token-theme (on-file st) id made)) (or sets (:rename e)) (bare st (clo/generate-update-token-theme (on-file st) made)) :else st)]
        (propagate (cond-> st (some? (:on e)) (bare (clo/generate-set-theme-status (on-file st) (cfo/get-tokens-status (:data st)) (cfo/get-tokens-lib (:data st)) id (boolean (:on e))))) before)))))

;; --- drawings from an SVG, notes and names of components, data of plugins

(defn- tokens-from [st {:keys [library] :as e}] ;; dwtl/set-tokens-source
  (only! e "tokens-from" :library)
  (let [own (:id (:file st)) all (libraries st)
        lib (if (nil? library) (get all own) (or (some #(when (and (not= own (:id %)) (or (= library (:name %)) (= library (str (:id %))))) %) (vals all)) (no "no library " library ": link it to the file first")))]
    (when-not (or (nil? library) (cfo/has-own-tokens? (:data lib))) (no library " has no tokens"))
    (propagate (bare st (-> (on-file st) (clo/generate-set-tokens-source lib) (pcb/set-tokens-source (:id lib)))) (:data st))))

(defn- svg [st e] ;; dwm/create-svg-shape
  (let [words (word! (:svg e) "svg (the drawing itself)")
        data  (try (assoc (tubax/xml->clj (.optimize svgo words (.-defaultOptions svgo))) :name "svg") (catch :default x (no "not a drawing that can be read: " (ex-message x))))
        _     (when (seq (csvg/collect-images data)) (no "the drawing has pictures inside: give the picture as a fill, \"image\""))
        page-id (l/the-page st e) objects (objects-of st page-id) id (uuid/next)
        [shape children] (sb/create-svg-shapes id data (gpt/point 0 0) objects uuid/zero uuid/zero #{} true)
        changes (reduce pcb/add-object (pcb/add-object (start st page-id) shape) children)
        changes (pcb/resize-parents changes (->> (:redo-changes changes) (filter #(= :add-obj (:type %))) (map :id) reverse vec))]
    (p/let [st (commit st page-id changes {:frames [id]})]
      (l/into-place (named st e id) (dissoc e :svg) id))))

(defn- edit-component [st e] ;; dwv/rename-comp-or-variant-and-main, dwl/update-component-annotation
  (only! e "edit-component" :component :id :name :annotation)
  (let [c (if (:component e) (l/component-by-id st (:component e)) (let [id (the-id st (:id e))] (l/component-by-id st (str (:component-id (get (objects-of st (page-of st id)) id))))))
        id (:id c) page-id (:main-instance-page c) main (:main-instance-id c)]
    (when-not (or (contains? e :name) (contains? e :annotation)) (no "give a name or an annotation"))
    (when (and (:name e) (:variant-id c)) (no "the name of a variant is made of its properties: change them with \"property\", or the name of its group with \"set\""))
    (when-not (or (nil? (:annotation e)) (and (string? (:annotation e)) (<= (count (:annotation e)) 300))) (no "an annotation has at most 300 letters"))
    (steps (asked st main)
           [(when (:name e)
              (let [clean (cpn/normalize-path-name (word! (:name e) "name"))]
                #(update-shapes (bare % (cll/generate-rename-component (pcb/empty-changes nil) id clean (:data %))) page-id [main] (fn [s] (assoc s :name clean)))))
            (when (contains? e :annotation)
              (let [v (:annotation e)] #(bare % (pcb/update-component (on-file %) id (fn [c] (when c (if (str/blank? v) (dissoc c :annotation) (assoc c :annotation v))))))))])))

(defn- plugin-data [st e] ;; dp/set-plugin-data: what the plugins keep with setSharedPluginData (`namespace`) or setPluginData (`plugin`)
  (only! e "plugin-data" :id :page :component :namespace :plugin :key :value)
  (let [space (cond (:namespace e) (keyword "shared" (:namespace e)) (:plugin e) (keyword "plugin" (:plugin e)) :else (no "namespace is missing"))
        [type id page-id] (cond (:id e) (let [id (the-id st (:id e))] [:shape id (page-of st id)])
                                (:page e) [:page (the-page-id st (:page e)) nil]
                                (:component e) [:component (:id (l/component-by-id st (:component e))) nil]
                                :else [:file nil nil])]
    (when-not (or (nil? (:value e)) (string? (:value e))) (no "value is text, or nothing to take it away"))
    (bare st (-> (pcb/empty-changes nil) (pcb/with-file-data (:data st)) (assoc :file-id (:id (:file st))) (pcb/set-plugin-data type id page-id space (word! (:key e) "key") (:value e))))))

;; --- "update main"

(defn- update-main [st e] ;; dwl/update-component-sync
  (only! e "update-main" :id)
  (let [id (the-id st (:id e)) page-id (page-of st id) objects (objects-of st page-id) shape (get objects id) own (:id (:file st)) lib (get (libraries st) (:component-file shape))
        comp (when lib (ctkl/get-component (:data lib) (:component-id shape)))]
    (when-not (and (ctk/instance-head? shape) (ctk/in-component-copy? shape)) (no (:name shape) " is not a copy"))
    (when (in-copy? objects id) (no "it is inside another copy: update from the outer one"))
    (when (or (nil? comp) (:deleted comp)) (no "its component is not there any more"))
    (let [container (ctn/get-container (:data st) :page page-id)
          redo  (:redo-changes (-> (pcb/empty-changes nil) (pcb/with-container container) (cll/generate-sync-shape-inverse (:data st) (libraries st) container id)))
          only  (fn [f] (into [] (comp (f :local-change?) (map #(dissoc % :local-change?))) redo)) here (only filter) there (only remove)
          st    (asked st id)]
      (if (= own (:id lib))
        (laid st (into there here) nil)
        ;; The library is another file: pieces.cljs changes it, and takes it from there to its copies.
        (-> (bare st {:redo-changes here}) (update-in [:foreign (:id lib)] (fnil into []) there))))))

(def ^:private new-kinds #{:layers :order :texts :tokens :names})
(def operations
  "op -> {:run (fn [st e]) :allows kinds of the guard}: goes in `:more` of the state of layers/run-ops."
  {"track" {:run track :allows #{:order :layers}} "cell" {:run cell :allows #{:order}}
   "mask" {:run mask :allows new-kinds} "unmask" {:run unmask} "boolean" {:run boolean' :allows new-kinds} "path" {:run path' :allows new-kinds}
   "new-page" {:run new-page} "set-page" {:run set-page} "remove-page" {:run remove-page} "duplicate-page" {:run duplicate-page}
   "color" {:run color :allows #{:tokens}} "remove-color" {:run remove-color} "typography" {:run typography :allows #{:tokens}} "remove-typography" {:run remove-typography}
   "apply-typography" {:run apply-typography :allows #{:tokens}}
   "token" {:run token :allows #{}} "token-set" {:run token-set :allows #{}} "theme" {:run theme :allows #{}} "tokens-from" {:run tokens-from :allows #{}} "svg" {:run svg :allows new-kinds} "edit-component" {:run edit-component :allows #{:names :components}} "plugin-data" {:run plugin-data}
   "update-main" {:run update-main :allows (conj new-kinds :hidden :components)}})
