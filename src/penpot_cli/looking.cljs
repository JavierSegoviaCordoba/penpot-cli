;; What only looks at files: layers, the state against their components, and pictures.
(ns penpot-cli.looking
  (:require
   ["node:fs" :as fs]
   [app.common.data :as d]
   [app.common.files.helpers :as cfh]
   [app.common.files.tokens :as cfo]
   [app.common.geom.matrix :as gmt]
   [app.common.geom.point :as gpt]
   [app.common.geom.shapes :as gsh]
   [app.common.types.modifiers :as ctm]
   [app.common.types.shape :as cts]
   [app.common.types.text :as txt]
   [app.common.types.tokens-lib :as ctob]
   [app.common.types.tokens-status :as ctos]
   [app.common.uuid :as uuid]
   [clojure.string :as cstr]
   [cuerdas.core :as str]
   [penpot-cli.engine :as engine]
   [penpot-cli.files :as files]
   [penpot-cli.log :as log]
   [penpot-cli.read :as read]
   [penpot-cli.saying :as saying]
   [penpot-cli.server :as server]
   [penpot-cli.values :as values]
   [penpot-cli.verify :as verify]
   [penpot-cli.work :as work]
   [promesa.core :as p]))

(defn- uses-tokens? [f] (some (fn [{:keys [objects]}] (some #(seq (:applied-tokens %)) (vals objects))) (vals (get-in f [:data :pages-index]))))

(declare check*)
(defn- with-check [f {:keys [faults no-theme] :as r} t0]
  (p/let [t-look (log/secs t0) pages (check* f)
          faults (cond-> (vec faults) (and no-theme (uses-tokens? f)) (conj {:kind :value :attr :theme :id (str (:id f)) :page "" :name (:name f) :what "no theme is on, so the values of its tokens were not looked at"}))
          moved (reduce + (map #(+ (:moved %) (count (:origin %))) pages)) sized (reduce + (map :resized pages))]
    (assoc r :faults faults :file (:name f) :moved moved :resized sized
           ;; where the page would still change something if it laid it out again
           :origin (into [] (comp (mapcat (fn [{:keys [page origin]}] (map #(assoc % :page page) origin))) (take 40)) pages) :seconds (log/secs t0) :look t-look :state (if (and (empty? faults) (zero? moved) (zero? sized)) "RIGHT" "NOT RIGHT"))))

(defn verify "The state of a file against its components: nothing of its own but content, `check` at 0."
  [{:keys [file]}]
  (p/let [t0 (log/now) f (files/read-file (uuid/uuid file)) libs (work/libs-of f) {:keys [tokens]} (work/values-or-none f)]
    (with-check f (assoc (verify/faults f libs tokens {} (work/rules)) :no-theme (nil? tokens)) t0)))

(defn verify-in-job
  "A library cannot be at 0: a piece inside another main has values of its own on purpose. In a job it is right when no value is against its token and it
  has no fault that it did not have before, layer by layer and attribute by attribute; only those are left in :faults, the count of before and now is said.
  The page process that changed the file has looked already."
  [w id]
  (p/let [t0 (log/now) f (work/look w id) {now' :now had :had} (get-in w [:faults id]) r (with-check f now' t0)]
    (if-not (and had (seq (:faults r))) r
      (let [left (filterv #(or (= :value (:kind %)) (= :drawing (:attr %)) (not (had ((juxt :id :kind :attr) %)))) (:faults r))]
        (assoc r :faults left :library {:before (count had) :now (count (:faults r)) :new (count left)}
               :state (if (and (empty? left) (zero? (:moved r)) (zero? (:resized r))) "RIGHT" "NOT RIGHT"))))))

(defn find-layers
  "Layers whose name or text has `what`, or the layer with that id."
  [{:keys [file what]}]
  (p/let [f (files/read-file (uuid/uuid file))]
    (let [w (.toLowerCase what) text (fn [s] (when (cfh/text-shape? s) (apply str (interpose " / " (keep :text (tree-seq :children :children (:content s)))))))]
      {:layers (into [] (comp (mapcat (fn [{:keys [name objects]}]
                                        (for [s (vals objects) :let [t (text s)]
                                              :when (or (= what (str (:id s))) (.includes (.toLowerCase (:name s)) w) (and t (.includes (.toLowerCase t) w)))]
                                          (let [up (cfh/get-parent-ids objects (:id s))]
                                            {:id (str (:id s)) :page name :board (:name (get objects (last (butlast up)))) :in (:name (get objects (:parent-id s))) :name (:name s) :type (:type s) :text t
                                             :box (mapv #(js/Math.round (get (:selrect s) %)) [:x :y :width :height]) :hidden (boolean (some #(:hidden (get objects %)) (cons (:id s) up)))
                                             :sizing [(:layout-item-h-sizing s) (:layout-item-v-sizing s)] :tokens (:applied-tokens s)}))))
                              (take 200))
                     (vals (get-in f [:data :pages-index])))})))

(defn layers-named
  "The layers that `name` can be: an id, a name, or the end of the way to it, \"Board > Row > Label\"."
  [{:keys [file name page]}]
  (p/let [f (files/read-file (uuid/uuid file))]
    (let [names (mapv #(.trim %) (.split name " > "))]
      {:layers (into [] (comp (mapcat (fn [{page-name :name :keys [objects]}]
                                        (when (or (nil? page) (= page page-name))
                                          (for [s (vals objects) :when (not= uuid/zero (:id s))
                                                :let [way (fn [] (mapv #(:name (get objects %)) (concat (reverse (butlast (cfh/get-parent-ids objects (:id s)))) [(:id s)])))]
                                                :when (or (= name (str (:id s))) (= name (:name s))
                                                          (and (next names) (= (last names) (:name s)) (= names (vec (take-last (count names) (cons page-name (way)))))))]
                                            {:id (str (:id s)) :type (:type s) :path (apply str (interpose " > " (cons page-name (way))))}))))
                              (take 50))
                     (vals (get-in f [:data :pages-index])))})))

(defn- check* [file]
  (p/let [pages (vals (get-in file [:data :pages-index]))
          _ (engine/load-fonts! (get @files/font-variants (:id file)) (mapcat #(vals (:objects %)) pages))]
    (mapv (fn [{:keys [id name objects]}]
            (let [r (engine/check-page id objects 0.5) sized (sort-by (comp - :size) (filter #(> (:size %) 0.5) (:moved r)))]
              (assoc (dissoc r :moved) :page name :moved (count (:moved r)) :resized (count sized) :names (take 8 (sort-by (comp - val) (frequencies (map :name sized)))))))
          pages)))

(defn check [fid] (p/mcat check* (files/read-file fid)))

(defn- with-theme
  "The file with the theme `path` (Mode/Dark) on instead of the one of its group. Only in memory."
  [file source path]
  (let [lib (cfo/get-tokens-lib (:data source)) status (cfo/get-tokens-status (:data file))
        theme (or (ctob/get-theme-by-path lib path) (throw (ex-info (str "refused: no theme " path) {})))
        on (into [theme] (filter #(and (contains? (ctos/get-active-theme-ids status) (ctob/get-id %)) (not= (:group %) (:group theme)))) (ctob/get-themes lib))
        names (into #{} (mapcat :sets) on)
        set-ids (into #{} (comp (filter #(contains? names (ctob/get-name %))) (map ctob/get-id)) (ctob/get-sets lib))]
    (assoc-in file [:data :tokens-status] (ctos/make-tokens-status :active-theme-ids (into #{} (map ctob/get-id) on) :active-set-ids set-ids))))

(defn- fetch-image [id] (server/asset (str "/assets/by-file-media-id/" id) (str "picture " id)))

(defn- boards-named
  "Boards and components of the file by id or by a part of their name; all the boards of a page with \"page:Name\"."
  [data what]
  (into [] (mapcat (fn [{:keys [id name objects]}]
                     (let [tops (:shapes (get objects uuid/zero))
                           own  (into (set tops) (comp (filter :main-instance) (map :id)) (vals objects))
                           sel  (fn [w s] (or (= w (str (:id s))) (.includes (.toLowerCase (:name s)) (.toLowerCase w))))]
                       (for [w what :let [page (second (re-find #"^page:(.*)$" w))]
                             i (cond page (when (= page name) tops) (re-matches uuid/regex w) (when (contains? objects (uuid/uuid w)) [(uuid/uuid w)]) :else own)
                             :let [s (get objects i)] :when (or page (sel w s))]
                         {:page id :page-name name :id i :name (:name s)}))))
        (vals (:pages-index data))))

(defn- put-around "The `objects` of a page with a board `at` in the corner of the page, `space` bigger at each side than the layer `id`, which goes in it alone:
  the renderer counts with 32 bits, and far from the corner a side that is in a whole pixel is painted a bit out of it, so what is under it shows." [objects id at space back]
  (let [near (fn [v] (let [r (js/Math.round v)] (if (< (abs (- v r)) 0.01) r v))) ; the noise of the sums isn't a pixel more
        root uuid/zero {:keys [x y width height]} (update-vals (select-keys (:selrect (get objects id)) [:x :y :width :height]) near)
        dx (- space (:x (:selrect (get objects id)))) dy (- space (:y (:selrect (get objects id)))) inside (cfh/get-children-ids-with-self objects id)
        board (assoc (cts/setup-shape {:id at :type :frame :name "around" :x 0 :y 0 :width (+ (js/Math.ceil width) (* 2 space)) :height (+ (js/Math.ceil height) (* 2 space))
                                       :fills (if back [{:fill-color back :fill-opacity 1}] [])})
                     :parent-id root :frame-id root :shapes [id])
        there (reduce (fn [o i] (update o i #(gsh/move % (gpt/point dx dy)))) objects inside)]
    (-> there (assoc at board) (update-in [root :shapes] (fnil conj []) at) (update id assoc :parent-id at :frame-id at))))

(defn- smooth-corners
  "Only for a picture: a board with round corners that clips its content cuts it without smoothing in Penpot's renderer, and its shadow is the one of
  the content before the cut. Here its content is in a mask with the shape of the board, which is smooth, and its fill ends in the middle of a line that
  covers it, so it isn't seen out of the line. A board with an inner shadow or a blur stays as it is."
  [objects ids]
  (reduce
   (fn [o id]
     (let [{:keys [fills shadow] :as s} (get o id)]
       (if-not (and (= :frame (:type s)) (not (:show-content s)) (seq (:shapes s)) (nil? (:blur s)) (nil? (:background-blur s))
                    (some #(pos? (or (get s %) 0)) [:r1 :r2 :r3 :r4]) (not-any? #(= :inner-shadow (:style %)) shadow))
         o
         (let [group (uuid/next)
               like (fn [fills] (merge (cts/setup-shape {:id (uuid/next) :type :rect :name "corners" :x (:x s) :y (:y s) :width (:width s) :height (:height s)})
                                       (select-keys s [:selrect :points :transform :transform-inverse :rotation :r1 :r2 :r3 :r4])
                                       {:fills fills :strokes [] :parent-id group :frame-id id}))
               line (first (:strokes s))
               covers (when (and (= 1 (count (:strokes s))) (= :solid (:stroke-style line)) (= 1 (:stroke-opacity line)) (zero? (or (:rotation s) 0))) (:stroke-alignment line))
               under (if (= :inner covers) (/ (:stroke-width line) 2) 0)
               out   (/ (or (:stroke-width line) 0) 2)
               ; under a line that is out of the board, once more and up to its middle: with the same edge what is behind shows between both
               wide  (when (and (seq fills) (= :outer covers) (pos? out) (every? #(and (:fill-color %) (= 1 (or (:fill-opacity %) 1))) fills))
                       (merge (like fills)
                              (select-keys (cts/setup-shape {:id id :type :rect :name "" :x (- (:x s) out) :y (- (:y s) out) :width (+ (:width s) (* 2 out)) :height (+ (:height s) (* 2 out))})
                                           [:x :y :width :height :selrect :points])
                              (into {} (map (fn [k] [k (+ (or (get s k) 0) out)])) [:r1 :r2 :r3 :r4])
                              {:parent-id id}))
               ; up to the middle of a line that is inside the board
               short (fn [fills]
                       (if (zero? under) (like fills)
                           (merge (like fills)
                                  (select-keys (cts/setup-shape {:id id :type :rect :name "" :x (+ (:x s) under) :y (+ (:y s) under) :width (- (:width s) (* 2 under)) :height (- (:height s) (* 2 under))})
                                               [:x :y :width :height :selrect :points])
                                  (into {} (map (fn [k] [k (max 0 (- (or (get s k) 0) under))])) [:r1 :r2 :r3 :r4]))))
               ; what is inside ends there too, as the fill. With a shadow no: it is the one of the mask, and it has the size of the board
               mask ((if (seq shadow) like short) [{:fill-color "#000000" :fill-opacity 1}])
               back (when (seq fills) (short fills))
               inside (into (if back [(:id mask) (:id back)] [(:id mask)]) (:shapes s))]
           (-> (reduce #(assoc-in %1 [%2 :parent-id] group) o (:shapes s))
               (assoc (:id mask) mask)
               (cond-> back (assoc (:id back) back))
               (cond-> wide (assoc (:id wide) wide))
               (assoc group (merge (cts/setup-shape {:id group :type :group :name "corners" :x (:x s) :y (:y s) :width (:width s) :height (:height s)})
                                   (select-keys s [:selrect :points :transform :transform-inverse :rotation])
                                   {:masked-group true :shapes inside :shadow (vec shadow) :parent-id id :frame-id id}))
               (update id assoc :shapes (if wide [(:id wide) group] [group]) :fills [] :shadow [] :show-content true)
               (cond-> wide (update id dissoc :layout)))))))
   objects ids))

(defn- whole-pixels
  "Only for a picture: each layer inside the board `id` begins and ends in a whole pixel of a picture of that `scale`, as every screen places them. Penpot
  places them between two pixels, as a third of a row, and their letters and lines come out blurred. A drawing, and what is turned, moves as one thing."
  [objects id scale]
  (let [whole (fn [v] (/ (js/Math.floor (+ (* v scale) 0.5001)) scale))
        shift (fn [o ids dx dy] (if (and (zero? dx) (zero? dy)) o (let [d (gpt/point dx dy)] (reduce (fn [o i] (update o i #(gsh/move % d))) o ids))))
        drawn #{:path :bool :svg-raw :group}]
    (letfn [(go [o id]
              (let [s (get o id) {:keys [x y width height]} (:selrect s) nx (whole x) ny (whole y) kids (:shapes s)
                    turned (not (zero? (or (:rotation s) 0)))]
                (cond
                  (or turned (= :group (:type s)) (and (seq kids) (nil? (:layout s)) (some #(drawn (:type (get o %))) kids)))
                  (shift o (cfh/get-children-ids-with-self o id) (- nx x) (- ny y))

                  (contains? #{:frame :rect} (:type s))
                  (let [w (max (/ 1 scale) (- (whole (+ x width)) nx)) h (max (/ 1 scale) (- (whole (+ y height)) ny))
                        o (if (and (= x nx) (= y ny) (= width w) (= height h)) o
                              (assoc o id (merge s (select-keys (cts/setup-shape {:id id :type :rect :name "" :x nx :y ny :width w :height h})
                                                                [:x :y :width :height :selrect :points]))))]
                    (reduce go o kids))

                  :else (shift o [id] (- nx x) (- ny y)))))]
      (let [{:keys [layout shapes]} (get objects id)] ; a board that is only a drawing: moved, it would no longer be where its board cuts it
        (if (and (nil? layout) (seq shapes) (every? #(drawn (:type (get objects %))) shapes)) objects
            (reduce go objects shapes))))))

(defn- boxes
  "The layers that are seen inside the board `id`, from the ones behind to the ones in front, with their box in pixels of its picture: for the one that
  compares pictures to say which layer is different."
  [objects id scale]
  (let [{ox :x oy :y} (:selrect (get objects id)) near (fn [v] (/ (js/Math.round (* v scale 100)) 100))]
    (letfn [(go [i]
              (let [{:keys [type name selrect hidden opacity shapes strokes] :as s} (get objects i)]
                (when-not (or (nil? s) hidden (= 0 opacity))
                  (into (if (= "corners" name) []
                            [(cond-> {:name name :type (clojure.core/name type) :x (near (- (:x selrect) ox)) :y (near (- (:y selrect) oy)) :w (near (:width selrect)) :h (near (:height selrect))}
                               (= :text type) (assoc :text (txt/content->text (:content s)))
                               (some #(pos? (or (:stroke-width %) 0)) strokes) (assoc :stroke (near (apply max (map #(or (:stroke-width %) 0) strokes)))))])
                        (mapcat go) shapes))))]
      (into [] (mapcat go) (:shapes (get objects id))))))

(defn picture
  "Pictures of boards from the file in memory, in each theme. Nothing is saved nor changed. With `only-board` a board has no shadow, so the picture is as
  big as the board: with it, it begins where the shadow does, often in the middle of a pixel. With `around` each one is painted in the middle of a board
  with the color `back` and that space at each side, so its shadow and what sticks out of it are in the picture, always in the same place. With `says` its
  texts have other words, the ones of `language`, and it is laid out again: [{id, runs: [{text, like}]} or {id, left: why it stays as it is}]."
  [{:keys [file what themes scale out only-board around back whole layers now-is says language]}]
  (p/let [t0 (log/now)
          f (or now-is (files/read-file (uuid/uuid file)))
          sid (cfo/get-effective-tokens-source (:data f))
          source (if (= sid (:id f)) f (files/read-file sid))
          t-read (log/secs t0)
          found (into [] (distinct) (boards-named (:data f) what))
          _ (when (empty? found) (throw (ex-info "refused: no board or component with that name" {})))
          pages (into #{} (map :page) found)
          drawn #(get-in f [:data :pages-index % :objects])
          [said left] (saying/asked says)
          with-words (into {} (map (fn [page] [page (saying/say (drawn page) said)])) pages)
          objs with-words
          unfit (volatile! {})
          t1 (log/now)
          {was :tokens fonts :fonts} (if (every? #(= "as-is" %) themes) (work/values-or-none f) (work/tokens-of f)) ; as it is it needs no theme
          sets (p/all (map (fn [t] (if (= t "as-is") (p/resolved [t nil]) (p/let [v (values/token-values (with-theme f source t) source)] [t v]))) themes))
          t-tokens (log/secs t1)
          t2 (log/now)
          _ (engine/load-fonts! (get @files/font-variants (:id f)) (mapcat #(vals (objs %)) pages))
          inside (into {} (map (fn [{:keys [page id]}] [id (cfh/get-children-ids-with-self (objs page) id)])) found)
          _ (engine/load-images! fetch-image (mapcat (fn [{:keys [page id]}] (map #(get (objs page) %) (inside id))) found))
          t-load (log/secs t2)
          t3 (log/now)
          raw (into #{} (keep (fn [[o s]] (when (and (= :svg-raw (:type s)) (or (string? (:content s)) (seq (:content (:content s))))) o)))
                    (for [{:keys [page id]} found i (inside id)] [id (get (objs page) i)]))
          clock (volatile! {:theme 0 :scene 0 :paint 0 :write 0})
          timed (fn [k g] (let [a (log/now) r (g)] (vswap! clock update k + (- (log/now) a)) r))
          ; one picture after another: each one in a renderer of its own, see `engine/picture`
          rows (p/loop [groups (seq (for [[theme values] sets [page bs] (group-by :page found)] [theme values page bs])) rows []]
                 (if-not groups rows
                   (let [[theme values page bs] (first groups)
                         objects (timed :theme #(if values (:objects (values/with-values page (objs page) (into [] (comp (mapcat (comp inside :id)) (distinct)) bs) values was fonts)) (objs page)))]
                     (p/let [objects (if (empty? said) objects (saying/laid-out objects (map :id bs) (set (keys said))))
                             _ (vswap! unfit into (for [{:keys [id name]} bs i (inside id) :when (and (said i) (saying/seen? objects id i) (saying/does-not-fit? (drawn page) objects i))]
                                                    [[id i] {:board name :id (str i) :words (saying/words-of objects i)}]))
                             objects (if only-board (reduce (fn [o {:keys [id]}] (assoc-in o [id :shadow] [])) objects bs) objects)
                             boards (if around (into {} (map (fn [{:keys [id]}] [id (uuid/next)])) bs) {})
                             objects (reduce (fn [o {:keys [id]}] (if-let [at (boards id)] (put-around o id at around back) o)) objects bs)
                             objects (if whole (reduce (fn [o {:keys [id]}] (whole-pixels o id (or scale 1))) objects bs) objects)
                             objects (smooth-corners objects (into [] (comp (mapcat (comp inside :id)) (distinct)) bs))
                             rows (p/loop [todo (seq bs) rows rows]
                                    (if-not todo rows
                                      (let [{:keys [id name page-name]} (first todo) a (log/now)]
                                        (p/let [bytes (engine/picture objects (get boards id id) (or scale 1))
                                                _ (vswap! clock update :paint + (- (log/now) a))
                                                short (.slice (.replace (.toLowerCase (first (.split name " @"))) (js/RegExp. "[^a-z0-9]+" "g") "-") 0 70)
                                                path (str out "/" short "." (.slice (str id) -6) (when values (str "." (.toLowerCase (last (.split theme "/"))))) (when language (str "." language)) ".png")]
                                          (timed :write #(fs/writeFileSync path bytes))
                                          (when layers (fs/writeFileSync (.replace path #"png$" "json") (js/JSON.stringify (clj->js (boxes objects (get boards id id) (or scale 1))))))
                                          (p/recur (next todo) (conj rows {:name name :page page-name :id (str id) :theme theme :path path :bytes (.-length bytes) :incomplete (contains? raw id)}))))))]
                       (p/recur (next groups) rows)))))]
    {:unknown (into {} (for [[theme values] sets :when values]
                         [theme (into (sorted-map) (comp (mapcat (comp vals :applied-tokens)) (distinct)
                                                         (keep (fn [n] (let [t (get values n)] (when (nil? (:resolved-value t)) [n (pr-str (or (:errors t) "not in the active sets"))])))))
                                      (for [{:keys [page id]} found i (inside id)] (get (objs page) i)))]))
     ; the texts that are seen and stay as in the design, and the ones that some board cuts now
     :left (into [] (for [{:keys [page id name]} found i (inside id) :let [why (get left i)] :when (and why (saying/seen? (drawn page) id i))]
                      {:board name :id (str i) :words (saying/words-of (drawn page) i) :why why}))
     :unfit (vec (vals @unfit))
     :pictures rows :read t-read :tokens t-tokens :load t-load :paint (log/secs t3) :clock (update-vals @clock #(/ (js/Math.round %) 1000)) :seconds (log/secs t0)}))

(defn picture-of-boards
  "Pictures of boards that are in no file: `boards` is a JSON with [{name width height back shapes: [{type: frame|rect|group|text x y width height text
  tokens: {attribute token} fills strokes radius clip shadow masked shapes}]}], and every value comes from the tokens of `file`. To see one token alone, as Penpot paints it, without drawing anything in a file."
  [{:keys [file boards themes scale out]}]
  (p/let [t0 (log/now) f (files/read-file (uuid/uuid file)) sid (cfo/get-effective-tokens-source (:data f)) source (if (= sid (:id f)) f (files/read-file sid))
          {fonts :fonts} (work/tokens-of f)
          list (js->clj (js/JSON.parse (fs/readFileSync boards "utf8")) :keywordize-keys true)
          color (fn [c] {:fill-color c :fill-opacity 1})
          layer (fn layer [frame parent dx {:keys [type x y width height text tokens fills strokes radius clip shadow masked shapes]}]
                 (let [x (+ x dx) made (cts/setup-shape (cond-> {:id (uuid/next) :type (keyword type) :name type :x x :y y :width width :height height :fills (mapv color fills)
                                                :strokes (mapv (fn [w] {:stroke-color "#000000" :stroke-opacity 1 :stroke-width w :stroke-style :solid :stroke-alignment :inner}) strokes)}
                                         radius (assoc :r1 radius :r2 radius :r3 radius :r4 radius)
                                         (= type "frame") (assoc :show-content (not clip))
                                         masked (assoc :masked-group true)
                                         shadow (assoc :shadow [(merge {:id (uuid/next) :style :drop-shadow :hidden false :offset-x 0 :offset-y 4 :blur 12 :spread 0} shadow)])
                                         text (assoc :grow-type :auto-height :content (txt/change-text nil text))))
                       id (:id made) kids (mapv #(layer (if (= type "frame") id frame) id dx %) shapes)]
                   (cons (cond-> (assoc made :parent-id parent :frame-id frame :applied-tokens (update-vals tokens identity)) (seq kids) (assoc :shapes (mapv (comp :id first) kids))) (apply concat kids))))
          ; each board is painted alone and at the same place: its place in the list must not change its pixels
          made (mapv (fn [_ {:keys [name width height back shapes]}]
                       (let [id (uuid/next) x 0 inside (mapv #(layer id id x %) shapes)]
                         {:id id :name name :all (cons (assoc (cts/setup-shape {:id id :type :frame :name name :x x :y 0 :width width :height height :fills []})
                                                              :parent-id uuid/zero :frame-id uuid/zero :shapes (mapv (comp :id first) inside) :applied-tokens {:fill back}) (apply concat inside))})) (range) list)
          root (assoc (cts/setup-shape {:id uuid/zero :type :frame :name "Root Frame" :x 0 :y 0 :width 1 :height 1}) :parent-id uuid/zero :frame-id uuid/zero :shapes (mapv :id made))
          plain (into {uuid/zero root} (comp (mapcat :all) (map (juxt :id identity))) made)
          names (into #{} (mapcat #(vals (:applied-tokens %))) (vals plain))
          rows (p/loop [l (seq themes) rows []]
                 (if-not l rows
                   (p/let [theme (first l) values (values/token-values (with-theme f source theme) source)
                           none (into [] (filter #(nil? (:resolved-value (get values %)))) names) _ (when (seq none) (throw (ex-info (str "refused: tokens without a value: " (pr-str (vec (take 10 none)))) {})))
                           objects (:objects (values/with-values (uuid/next) plain (vec (keys plain)) values {} fonts))
                           _ (engine/load-fonts! (get @files/font-variants (:id f)) (vals objects))
                           done (p/loop [todo (seq made) done []]
                                  (if-not todo done
                                    (let [{:keys [id name]} (first todo) path (str out "/" name "." (.toLowerCase (last (.split theme "/"))) ".png")]
                                      (p/let [bytes (engine/picture objects id (or scale 1))]
                                        (fs/writeFileSync path bytes)
                                        (p/recur (next todo) (conj done {:name name :theme theme :path path :bytes (.-length bytes)}))))))]
                     (p/recur (next l) (into rows done)))))]
    {:pictures rows :read 0 :tokens 0 :load 0 :paint (log/secs t0) :clock {} :seconds (log/secs t0)}))

(defn reading [{:keys [do file] :as e}]
  (p/let [f (files/read-file (uuid/uuid file)) links (server/rpc "get-file-libraries" {:file-id (:id f)}) libs (p/all (mapv #(files/read-file (:id %)) links))]
    (case do
      "tree" (read/tree f libs e) "layer" (read/layer f libs e) "components" (read/components f libs e)
      "tokens" (p/let [sid (cfo/get-effective-tokens-source (:data f)) source (if (or (nil? sid) (= sid (:id f))) f (files/read-file sid)) v (p/catch (work/tokens-of f) (fn [_] nil))]
                 (read/tokens (cfo/get-tokens-lib (:data source)) (:tokens v) e)))))

(defn odd-copies "The copies that `check` finds different from their component." [f w]
  (p/let [libs (work/libs-of f w) {:keys [tokens]} (work/values-or-none f w)]
    (into [] (comp (filter #(= :own (:kind %))) (keep :copy-id) (distinct)) (:faults (verify/faults f libs tokens {} (work/rules))))))
