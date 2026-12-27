;; One file in one process: opens it as the page of Penpot does, does what is asked with the page's own calls, and leaves on disk the changes that the page
;; would have sent. It never writes to the server. The program (tree.cljs) starts one for each file and reads its answer.
;;   {"file": id, "given": {id: "file.transit"}, "names": {"$x": id}, "steps": [{"do": "update", "libraries": [ids]}, {"do": "ops", "ops": [...]},
;;    {"do": "script", "code": "..."}, {"do": "themes", "themes": [...], "sets": [...]}, {"do": "pages"}, {"do": "changes", "changes": "x.transit"}], "out": "answer.transit"}
(ns penpot-cli.worker
  (:require
   ["node:fs" :as fs]
   [app.common.data :as d]
   [app.common.files.changes :as ch]
   [app.common.files.changes-builder :as pcb]
   [app.common.files.helpers :as cfh]
   [app.common.files.tokens :as cfo]
   [app.common.geom.rect]
   [app.common.logic.shapes :as cls]
   [app.common.path-names :as cpn]
   [app.common.transit :as t]
   [app.common.types.component :as ctk]
   [app.common.types.file :as ctf]
   [app.common.types.container :as ctn]
   [app.common.types.shape.layout :as ctl]
   [app.common.types.components-list :as ctkl]
   [app.common.types.fills.impl]
   [app.common.types.objects-map]
   [app.common.types.path.impl]
   [app.common.types.shape]
   [app.common.types.tokens-lib :as ctob]
   [app.common.uuid :as uuid]
   [app.main.data.changes :as dch]
   [app.main.data.helpers :as dsh]
   [app.main.data.plugins :as dp]
   [app.main.data.workspace :as dw]
   [app.main.data.workspace.libraries :as dwl]
   [app.main.data.workspace.wasm-text :as dwwt]
   [app.common.types.path :as path]
   [penpot-cli.numbers :as numbers]
   [app.main.data.workspace.transforms :as dwt]
   [app.common.geom.point :as gpt]
   [app.common.types.modifiers :as ctm]
   [app.main.data.workspace.modifiers :as dwm]
   [penpot-cli.seen :as seen]
   [penpot-cli.server :as server]
   [app.main.data.workspace.shape-layout :as dwsl]
   [app.main.data.workspace.shapes :as dwsh]
   [app.main.data.workspace.tokens.library-edit :as dwtle]
   [app.main.data.workspace.tokens.application :as dwta]
   [app.main.data.workspace.tokens.propagation :as dwtp]
   [app.main.data.workspace.variants :as dwv]
   [app.main.store :as st]
   [app.plugins]
   [app.plugins.api :as api]
   [app.plugins.flags :as flags]
   [app.plugins.library :as library]
   [app.plugins.shape :as shape]
   [app.plugins.tokens :as tokens]
   [cuerdas.core :as str]
   [penpot-cli.asked :as asked]
   [penpot-cli.files :as files]
   [penpot-cli.fixes :as fixes]
   [penpot-cli.guard :as guard]
   [penpot-cli.kept :as kept]
   [penpot-cli.page :as page]
   [penpot-cli.values :as values]
   [penpot-cli.verify :as verify]
   [potok.v2.core :as ptk]
   [promesa.core :as p]
   [shadow.resource :as rc]))

(def env (.. js/process -env))
(def t0 (js/performance.now))
(defn- secs [a] (/ (js/Math.round (- (js/performance.now) a)) 1000))
(defn say [& xs] (when (.-DEBUG env) (.error js/console (str (.toFixed (/ (- (js/performance.now) t0) 1000) 1) " s " (apply str (interpose " " xs))))))
(defn- mem [] (js/Math.round (/ (.-rss (.memoryUsage js/process)) 1e6)))
(defn no [& why] (throw (ex-info (apply str why) {})))

(defn- upload "A picture that a script brings, as the page sends it." [params]
  (let [form (js/FormData.)]
    (doseq [[k v] params] (.append form (name k) (if (or (string? v) (instance? js/Blob v)) v (str v))))
    (server/upload "upload-file-media-object" form "the picture")))

(defn- bytes-of "A font." [url]
  (let [u (js/URL. url "http://page")] (p/catch (server/asset (str (.-pathname u) (.-search u)) (str "font " url)) (fn [e] (say (ex-message e)) nil))))

;; --- what goes on: every change that came out, in its order, and the names of the layers

(defonce done (atom {:commits [] :visited []}))
(defonce names (atom {}))
(defn- take! [r] (swap! done update :commits into (:commits r)) r)
(defn- drain! [] (take! (page/drain!)))
(defn- data-now [] (get-in (page/state) [:file :data]))
(defn- goto! [page-id] (when (not= page-id (:page-id (page/state))) (->> (page/go! page-id) (p/fmap take!))))

(def me "00000000-0000-0000-0000-000000000000")
(def the-api (delay (api/create-context me)))
(defn- set-flags! "Any call that is not right is an error, and the children go in the order that is seen." []
  (st/emit! (flags/initialize me 2)) (unchecked-set (unchecked-get @the-api "flags") "naturalChildOrdering" true))

(defn- id-of [v]
  (cond (uuid? v) v (nil? v) (no "an id is missing") (not (string? v)) (no "not an id: " (pr-str v))
        (str/starts-with? v "$") (uuid/uuid (or (get @names v) (no "nothing is called " v " yet")))
        (re-matches uuid/regex v) (uuid/uuid v) :else (no "not an id: " v)))
(defn- page-with [id] (or (some (fn [[p {:keys [objects]}]] (when (contains? objects id) p)) (:pages-index (data-now))) (no "no layer " id)))
(defn- layer [id] (get-in (data-now) [:pages-index (page-with id) :objects id]))
(defn- file-id [] (get-in (page/state) [:file :id]))
(defn- the-page [v]
  (cond (str/starts-with? (str v) "$") (id-of v)
        :else (let [l (keep (fn [[id p]] (when (or (= v (:name p)) (= v (str id))) id)) (:pages-index (data-now)))] (case (count l) 1 (first l) 0 (no "no page " v) (no (count l) " pages are called " v ": use the id")))))
(defn- open-files "Own file first." [] (let [fs (:files (page/state)) own (file-id)] (cons (get fs own) (vals (dissoc fs own)))))
(defn- in-library [library l] (if library (or (seq (filter #(or (= library (:name %)) (= library (str (:id %)))) l)) (no "no library " library)) l))
(defn- full [c] (cpn/merge-path-item (:path c) (:name c)))
(defn- near [s] (str/replace (str/lower s) #"\s*/\s*" "/"))

(defn- find-component [v {:keys [library props own like]}]
  (let [v (if (str/starts-with? (str v) "$") (str (id-of v)) (str v)) from (when like (:component-file (or (layer (id-of like)) (no "no layer " like))))
        l (cond own (take 1 (open-files)) library (in-library library (open-files)) from (filter #(= from (:id %)) (open-files)) :else (open-files))
        props (into {} (map (fn [[k v]] [(str/lower (name k)) (str v)])) props)
        all (for [f l c (vals (get-in f [:data :components])) :when (and (not (:deleted c)) (or (= v (str (:id c))) (= (near v) (near (full c)))))] [f c])
        all (cond->> all (seq props) (filter (fn [[_ c]] (let [m (into {} (map (juxt (comp str/lower :name) :value)) (:variant-properties c))] (every? (fn [[k v]] (= v (get m k))) props)))))]
    (case (count all) 0 (no "no component " v (when (seq props) (str " with " (pr-str props)))) 1 (first all)
          (no (count all) " components are called " v ": add props, library or use its id. " (str/join "; " (map (fn [[f c]] (str (:name f) " " (str/join ", " (map #(str (:name %) "=" (:value %)) (:variant-properties c))))) (take 12 all)))))))
(defn- find-asset [kind v library word]
  (let [v (if (str/starts-with? (str v) "$") (str (id-of v)) (str v))
        l (for [f (if library (in-library library (open-files)) (take 1 (open-files))) [id c] (get-in f [:data kind]) :when (or (= v (str id)) (= (near v) (near (full c))))] [f id])]
    (case (count l) 1 (first l) 0 (no "no " word " " v) (no (count l) " " word "s are called " v ": use the id"))))
(defn- component-at [id] (let [s (layer id) f (get (:files (page/state)) (:component-file s))] (when (:component-id s) (ctkl/get-component (:data f) (:component-id s) true))))
(defn- props-of [id] (clj->js (mapv #(select-keys % [:name :value]) (:variant-properties (component-at id)))))

(defn- keywords [m] (into {} (map (fn [[k v]] [k (cond (string? v) (keyword v) (map? v) (keywords v) :else v)])) m))
(defn- layout! [id values]
  (let [id (id-of id) values (keywords (update-keys values asked/kebab)) item? #(str/starts-with? (name (key %)) "layout-item") item (into {} (filter item?) values) own (into {} (remove item?) values)]
    (when-let [odd (seq (remove #(str/starts-with? (name %) "layout") (keys values)))] (no "layout not supported: " (str/join ", " (map name odd))))
    (when (seq own) (st/emit! (dwsl/update-layout [id] own)))
    (when (seq item) (st/emit! (dwsl/update-layout-child [id] item)))))

(defn- token! [id n attrs]
  (let [id (id-of id) state @st/state lib (dsh/lookup-tokens-lib state) status (dsh/lookup-tokens-status state)
        active (when (and lib status) (cfo/get-tokens-in-active-sets status lib)) attrs (tokens/expand-token-attrs attrs)
        token (get active n) now (:applied-tokens (layer id))
        ;; the page takes one kind of value in each event; with several, it would only give the first
        kinds (vals (group-by #(cond (#{:r1 :r2 :r3 :r4} %) :radius (#{:p1 :p2 :p3 :p4} %) :padding (#{:m1 :m2 :m3 :m4} %) :margin (#{:row-gap :column-gap} %) :gap (#{:width :height} %) :size
                                     (str/starts-with? (name %) "stroke-width") :stroke (str/starts-with? (name %) "layout-item") :limits :else %) attrs))]
    (when (empty? active) (no "the file has no active theme, so its tokens have no value"))
    (when-not token (no "no token " n " in the active sets"))
    (when (empty? attrs) (no "the token " n " needs the values that it gives"))
    (when-let [odd (seq (remove tokens/token-attr? attrs))] (no "a token does not give " (str/join ", " (map name odd))))
    (doseq [l kinds :when (not (every? #(= n (get now %)) l))]
      (st/emit! (dwta/toggle-token {:token token :attrs (set l) :shape-ids [id] :expand-with-children false})))))

(defn- reset-copies!
  "\"Reset overrides\" of the page, one page after another. `keep` #{\"text\" \"hidden\" \"name\"}: put again after it, with the page's own calls."
  [ids keep]
  (let [keep (set keep) by-page (group-by page-with (map id-of ids))]
    (doseq [[_ l] by-page id l :let [s (layer id)]] (when-not (and (ctk/instance-head? s) (ctk/in-component-copy? s)) (no (:name s) " is not a copy of a component")))
    (p/loop [todo (seq by-page)]
      (when-let [[page-id l] (first todo)]
        (p/let [_    (goto! page-id)
                objs (get-in (data-now) [:pages-index page-id :objects])
                was  (for [id l i (cfh/get-children-ids-with-self objs id) :let [s (get objs i)] :when (seq (:touched s))] s)
                _    (st/emit! (dwl/reset-components l))
                _    (page/settle!)
                objs (get-in (data-now) [:pages-index page-id :objects])
                put  (fn [s] (when-let [now (get objs (:id s))]
                               (let [^js x (shape/shape-proxy me (file-id) page-id (:id s)) touched (:touched s)]
                                 (when (and (keep "text") (cfh/text-shape? s) (some touched [:text-content-text :text-content-structure]) (not= (:content s) (:content now)))
                                   (let [letters (fn [c] (str/join "\n" (map #(apply str (map :text (:children %))) (filter #(= "paragraph" (:type %)) (tree-seq :children :children c)))))]
                                     (when (not= (letters (:content s)) (letters (:content now))) (set! (.-characters x) (letters (:content s))))))
                                 (when (and (keep "hidden") (touched :visibility-group) (not= (boolean (:hidden s)) (boolean (:hidden now)))) (set! (.-hidden x) (boolean (:hidden s))))
                                 (when (and (keep "name") (touched :name-group) (not= (:name s) (:name now))) (set! (.-name x) (:name s))))))
                _    (run! put (doall was))
                _    (page/settle!)]
          (p/recur (next todo)))))))

(defn- linked? [id e]
  (let [a (get e "action") same (fn [i] (and (= (or (get e "event") "click") (name (:event-type i))) (= (get a "type") (case (:action-type i) :navigate "navigate-to" :prev-screen "previous-screen" (name (:action-type i))))
                                             (= (some-> (get a "destination") id-of) (:destination i)) (or (nil? (get a "url")) (= (get a "url") (:url i))) (or (nil? (get a "position")) (= (get a "position") (some-> (:overlay-pos-type i) name)))))]
    (boolean (some same (:interactions (layer (id-of id)))))))

(declare redraw! lay-out-page! frame-drawings! words-of base-name whole-key)

;; --- a piece drawn by hand that is a component: a copy of it takes its place, with all that the piece has

(defn- wrapped "The layers of a piece down to the copies in it, them too, in their order as they are seen: [heads others]." [objects id]
  (let [walk (fn walk [id] (mapcat (fn [i] (let [s (get objects i)] (if (ctk/instance-head? s) [s] (cons s (walk i))))) (reverse (:shapes (get objects id)))))]
    ((juxt filter remove) ctk/instance-head? (walk id))))
(defn- family "Variants of one component go in the place of one another." [s]
  (let [c (component-at (:id s))] (or (:variant-id c) (:component-id s))))
(defn- in-order "[[of the piece, of the copy]] by `key-of`, the first with the first. What the piece has and the copy has no place for is an error, and nothing is lost in silence."
  [what key-of mine places]
  (first (reduce (fn [[out free] s] (let [k (key-of s) to (first (filter #(= k (key-of %)) free))]
                                      (when-not to (no "the component has no place for " what " \"" (:name s) "\"" (when-let [n (seq (filter #(= k (key-of %)) places))] (str ": it has " (count n) " of them"))))
                                      [(conj out [s to]) (remove #(= (:id to) (:id %)) free)])) [[] places] mine)))

(defn- take-places!
  "What is in the piece `id` goes to the copy `copy-id`: each copy that it has to the next place of the same component, as a swap does, so it keeps everything
  of its own; its words to the text with the same name; its name, links and place to the copy. A place that is left over is hidden, and one that has a size
  of its own, as the one of an icon, gives it to what comes. `into`: id of a copy of the piece -> name of the place where it goes, when the first one is not it."
  [id copy-id into']
  (let [id (id-of id) copy-id (id-of copy-id) page-id (page-with copy-id) page (get-in (data-now) [:pages-index page-id]) objects (:objects page) piece (get objects id) copy (get objects copy-id)
        [mine others] (wrapped objects id) [places inside] (wrapped objects copy-id)
        chosen (into {} (map (fn [[i n]] [(id-of (whole-key i)) n])) (js->clj into'))
        _      (when-let [i (first (remove (set (map :id mine)) (keys chosen)))] (no "\"into\" says " i ", that is not a copy of the piece"))
        given  (into [] (comp (filter #(chosen (:id %))) (map (fn [s] (let [n (chosen (:id s)) l (filter #(= n (base-name %)) places)] (if (= 1 (count l)) [s (first l)] (no "the component has " (count l) " places called " n)))))) mine)
        _      (when-not (= (count given) (count (distinct (map (comp :id second) given)))) (no "\"into\" gives one place twice"))
        pairs  (into given (in-order "the copy" family (remove #(chosen (:id %)) mine) (remove (set (map second given)) places)))
        texts  (in-order "the text" base-name (filter cfh/text-shape? others) (filter cfh/text-shape? inside))
        drawn  (remove #(or (cfh/text-shape? %) (cfh/frame-shape? %)) others)
        _      (when-let [s (first drawn)] (no "the component has no place for \"" (:name s) "\", that is drawn by hand too"))
        frames (for [s others :when (and (cfh/frame-shape? s) (or (seq (:interactions s)) (str/includes? (:name s) "@")))]
                 (let [l (filter #(and (cfh/frame-shape? %) (= (base-name s) (base-name %))) inside)] (if (= 1 (count l)) [s (first l)] (no "the component has no board \"" (base-name s) "\", and the one of the piece has marks or links"))))
        libs   (dsh/lookup-libraries @st/state) file {:id (file-id) :data (data-now)} cont (ctn/make-container page :page)
        slots  (into {} (map (fn [[s to]] [(:id s) (ctf/find-swap-slot to cont file libs)])) pairs)
        at     (fn [now i] (let [p (get now (:parent-id (get now i)))] [(:id p) (d/index-of (:shapes p) i)]))
        base   (-> (pcb/empty-changes nil page-id) (pcb/with-page page) (pcb/with-objects objects))
        moved  (reduce (fn [c [s to]]
                         (let [[parent index] (at (pcb/get-objects c) (:id to))
                               c (pcb/update-shapes c [(:id s)] #(-> % (dissoc :component-root) (ctk/set-swap-slot (get slots (:id s)))) {:ignore-touched true})
                               c (second (cls/generate-delete-shapes c (:data file) page (pcb/get-objects c) (d/ordered-set (:id to)) {:allow-altering-copies true :ignore-touched true}))]
                           (pcb/change-parent c parent [(get (pcb/get-objects c) (:id s))] index {:allow-altering-copies true :ignore-touched true})))
                       base pairs)
        tokens (select-keys (:applied-tokens piece) [:m1 :m2 :m3 :m4])
        keep'  (cond-> (select-keys piece [:layout-item-h-sizing :layout-item-margin :layout-item-margin-type :layout-item-absolute :layout-item-align-self :layout-item-z-index :constraints-h :constraints-v :interactions :hidden])
                 (= :fill (:layout-item-v-sizing piece)) (assoc :layout-item-v-sizing :fill))]
    (st/emit! (dch/commit-changes moved))
    (st/emit! (dwsh/update-shapes [copy-id] (fn [s] (cond-> (merge s keep') (seq tokens) (update :applied-tokens merge tokens)))))
    (p/do (page/settle!)
          ;; the width of its place; it is given before anything is hidden, as the height that goes with it is the one of now
          (when (and (not (#{:fill :auto} (:layout-item-h-sizing piece))) (> (abs (- (:width piece) (:width copy))) 0.01))
            (p/do (let [^js c (shape/shape-proxy me (file-id) page-id copy-id)] (.resize c (:width piece) (.-height c)))
                  (page/settle!)
                  (when-let [v (:layout-item-v-sizing copy)] (st/emit! (dwsl/update-layout-child [copy-id] {:layout-item-v-sizing v})))))
          (page/settle!)
          (let [proxy (fn [i] (shape/shape-proxy me (file-id) page-id i)) ^js c (proxy copy-id) used (into #{} (map (comp :id second)) pairs)]
            (when (not= (:name piece) (:name copy)) (set! (.-name c) (:name piece)))
            (doseq [[s to] pairs :let [size (select-keys (:applied-tokens to) [:width :height]) sizing (select-keys to [:layout-item-h-sizing :layout-item-v-sizing])]
                    :when (every? #(contains? #{nil :fix} %) (vals (merge {:h (:layout-item-h-sizing to) :v (:layout-item-v-sizing to)} sizing)))
                    :when (or (not= size (select-keys (:applied-tokens s) [:width :height])) (> (abs (- (:width s) (:width to))) 0.01) (> (abs (- (:height s) (:height to))) 0.01))]
              (.resize ^js (proxy (:id s)) (:width to) (:height to))
              (st/emit! (dwsh/update-shapes [(:id s)] (fn [x] (update x :applied-tokens #(merge (dissoc % :width :height) size))))))
            (doseq [[s to] frames] (let [^js x (proxy (:id to))] (when (not= (:name s) (:name to)) (set! (.-name x) (:name s))) (when (seq (:interactions s)) (st/emit! (dwsh/update-shapes [(:id to)] #(assoc % :interactions (:interactions s)))))))
            (doseq [[s to] texts] (let [^js x (proxy (:id to))]
                                    (when (not= (words-of (:content s)) (words-of (:content to))) (set! (.-characters x) (words-of (:content s))))
                                    (when (not= (:name s) (:name to)) (set! (.-name x) (:name s)))
                                    (when (not= (boolean (:hidden s)) (boolean (:hidden to))) (set! (.-hidden x) (boolean (:hidden s))))))
            (doseq [to places :when (not (or (used (:id to)) (:hidden to)))] (set! (.-hidden (proxy (:id to))) true))
            (let [with-text (into #{} (map (comp :id second)) texts)]
              (doseq [to inside :when (and (cfh/text-shape? to) (not (with-text (:id to))) (not (:hidden to)))] (set! (.-hidden (proxy (:id to))) true)))
            (page/settle!))
          ;; what was hidden or came in changes the height of the copy, and so of everything around it
          (st/emit! (ptk/data-event :layout/update {:ids (let [now (get-in (data-now) [:pages-index page-id :objects])] (into [] (filter #(:layout (get now %))) (concat (cfh/get-children-ids-with-self now copy-id) (cfh/get-parent-ids now copy-id))))}))
          (page/settle!))))

(def ctx
  (let [clj #(js->clj % :keywordize-keys true)]
    #js {:settle (fn [] (page/settle!))
         :name (fn [as id] (when (and as id) (swap! names assoc as (str id))) nil)
         :id (fn [v] (str (id-of v)))
         :shape (fn [v only?] (p/let [id (if (= v (str uuid/zero)) uuid/zero (id-of v)) page-id (page-with id) _ (when-not only? (goto! page-id))] (shape/shape-proxy me (file-id) page-id id)))
         :samePage (fn [a b] (= (unchecked-get a "$page") (unchecked-get b "$page")))
         :pageOf (fn [v] (goto! (page-with (id-of v))))
         :page (fn [v] (if v (goto! (the-page v)) (when (< 1 (count (:pages (data-now)))) (no "say \"to\", the layer where it goes, or \"page\""))))
         :pageId (fn [v] (str (the-page (or v (no "page is missing")))))
         :component (fn [v opts] (let [[f c] (find-component v (clj opts))] (library/lib-component-proxy me (:id f) (:id c))))
         :componentOf (fn [v] (let [s (layer (id-of v)) c (or (:component-id s) (some #(when (and (:variant-id %) (= (:id s) (:variant-id %))) (:id %)) (vals (:components (data-now)))))] (str (or c (no (:name s) " is not a component")))))
         :variant (fn [v] (let [c (component-at (id-of v))] (when (:variant-id c) (props-of (id-of v)))))
         :properties (fn [id] (clj->js (mapv :name (:variant-properties (ctkl/get-component (data-now) (uuid/uuid id))))))
         :rename (fn [id n] (st/emit! (dwv/rename-comp-or-variant-and-main (uuid/uuid id) n)))
         :color (fn [v lib] (let [[f id] (find-asset :colors v lib "colour")] (library/lib-color-proxy me (:id f) id)))
         :typography (fn [v lib] (let [[f id] (find-asset :typographies v lib "typography")] (library/lib-typography-proxy me (:id f) id)))
         :renameAsset (fn [x n] (let [id (unchecked-get x "$id")] (st/emit! (if (library/lib-color-proxy? x) (dwl/rename-color (file-id) id n) (dwl/rename-typography (file-id) id n)))))
         :token token!
         :dropTokens (fn [id attrs] (let [l (tokens/expand-token-attrs attrs)] (st/emit! (dwsh/update-shapes [(id-of id)] (fn [s] (update s :applied-tokens #(apply dissoc % l)))))))
         :ignored (fn [id asked layout] ; the tokens and the values of the layout that Penpot has not put where they were asked; the last one of a place wins
                    (let [now (layer (id-of id)) has (:applied-tokens now) values (keywords (update-keys (or (clj layout) {}) asked/kebab)) same? (fn [a b] (or (= a b) (and (number? a) (number? b) (< (abs (- a b)) 0.02)))) want (reduce (fn [m [n attrs]] (reduce #(assoc %1 %2 n) m (tokens/expand-token-attrs (js->clj (if (array? attrs) attrs #js [attrs]))))) {} (map vec (js/Object.entries asked)))]
                      (clj->js (into (into [] (keep (fn [[k n]] (when (not= n (get has k)) (str (name k) " does not take the token " n)))) want)
                                     (keep (fn [[k v]] (let [is (get now k)] (when-not (if (and (map? v) (map? is)) (every? (fn [[q x]] (same? x (get is q))) v) (same? v is)) (str (name k) " is " (pr-str is) " and not " (pr-str v)))))) values))))
         :tokensFrom (fn [lib]
                       (let [f (when lib (or (some (fn [[_ f]] (when (or (= lib (str (:id f))) (= lib (:name f))) f)) (:files (page/state))) (no "the file does not use the library " lib)))]
                         (st/emit! (dwtle/set-tokens-source (if f (:id f) (file-id))))))
         :tokenUsed (fn [n] (boolean (some (fn [p] (some (fn [s] (some #{n} (vals (:applied-tokens s)))) (vals (:objects p)))) (vals (:pages-index (data-now))))))
         :layout (fn [id values] (layout! id (clj values)))
         :moveTrack (fn [id kind from to content?] (st/emit! (dwsl/reorder-layout-track [(id-of id)] (keyword kind) from to content?)))
         :reset (fn [ids keep] (reset-copies! ids keep))
         :layOut (fn [v] (p/let [id (the-page v) _ (goto! id)] (st/emit! (dwtp/propagate-workspace-tokens)) (p/do (page/settle!) (lay-out-page! id) (page/settle!))))
         :redraw (fn [ids] (redraw! (mapv id-of (js->clj ids))))
         :placeTokens (fn [id] (select-keys (:applied-tokens (layer (id-of id))) seen/place-tokens))
         :givePlaceTokens (fn [id given] (when (seq given) (st/emit! (dwsh/update-shapes [(id-of id)] #(seen/with-place-tokens % given) {:ignore-touched true}))) nil)
         :renamed (fn [id] (contains? (:touched (layer (id-of id))) :name-group))
         :followAgain (fn [id] (let [id (id-of id) objects (:objects (get-in (data-now) [:pages-index (page-with id)])) s (get objects id)
                                     to (or (fixes/follow-again (:files (page/state)) objects s) (no (:name s) " is not made as its component, or its component is not there: swap the whole copy"))]
                                 (st/emit! (dwsh/update-shapes (vec (keys to)) (fn [x] (assoc x :shape-ref (get to (:id x)))) {:ignore-touched true})) nil))
         :takePlaces take-places!
         :linked (fn [id e] (linked? id (js->clj e)))
         :renamePage (fn [id n] (st/emit! (dw/rename-page (uuid/uuid id) n)))
         :background (fn [id c] (when-not (re-matches #"#[0-9a-fA-F]{6}" (str c)) (no "background is a colour, #rrggbb")) (st/emit! (dw/change-canvas-color (uuid/uuid id) {:color c})))
         :movePage (fn [id i] (when-not (< -1 i (count (:pages (data-now)))) (no "index is the place of the page, from 0 to " (dec (count (:pages (data-now)))))) (st/emit! (dw/relocate-page (uuid/uuid id) i)))
         :removePage (fn [id] (p/let [id (uuid/uuid id) others (remove #{id} (:pages (data-now))) _ (when (empty? others) (no "a file keeps at least one page")) _ (when (= id (:page-id (page/state))) (goto! (first others)))]
                                (st/emit! (dw/delete-page id)) (page/settle!)))
         :duplicatePage (fn [id] (let [was (set (:pages (data-now)))] (st/emit! (dw/duplicate-page (uuid/uuid id))) (p/let [_ (page/settle!)] (str (or (first (remove was (:pages (data-now)))) (no "the page was not duplicated"))))))
         :pluginData (fn [id page comp kind space key value]
                       (let [space (keyword kind space) fid (file-id)]
                         (st/emit! (cond id (dp/set-plugin-data fid :shape (uuid/uuid id) (page-with (uuid/uuid id)) space key value) page (dp/set-plugin-data fid :page (uuid/uuid page) space key value)
                                         comp (dp/set-plugin-data fid :component (uuid/uuid comp) space key value) :else (dp/set-plugin-data fid :file space key value)))))}))

(defn- give-back! "The tokens of the sizes that Penpot took off for a change in the last decimals (kept.cljs)." [op named before n]
  (let [ids     (into #{} (comp (filter #(= (file-id) (:file-id %))) (mapcat :redo) (filter #(= :mod-obj (:type %))) (map :id)) (subvec (:commits @done) n))
        find-in (fn [data] (let [pages (map :objects (vals (:pages-index data)))] (fn [id] (some #(get % id) pages))))
        back    (kept/slipped op named ids (find-in before) (find-in (data-now)))]
    (p/loop [l (seq (group-by page-with (keys back)))]
      (when-let [[page-id ids] (first l)]
        (p/do (goto! page-id)
              (st/emit! (dwsh/update-shapes ids (fn [s] (update s :applied-tokens merge (get back (:id s)))) {:ignore-touched true}))
              (page/settle!)
              (drain!)
              (p/recur (next l)))))))

(def AsyncFunction (.-constructor (js/eval "(async function(){})")))
(def operations (delay ((js/Function. "penpot" "ctx" (str (.replace (rc/inline "./ops.js") (js/RegExp. "^export " "gm") "") "\nreturn operations;")) @the-api ctx)))

(defn- whole-key [k] (if (keyword? k) (subs (str k) 1) (str k)))
(defn- run-op!
  "One operation, and what it changed on purpose."
  [acc e]
  (p/let [f      (unchecked-get @operations (or (:op e) "")) _ (when-not f (no "unknown operation " (pr-str (:op e))))
          before (data-now) n (count (:commits @done))
          _      (f (clj->js e :keyword-fn whole-key))
          _      (page/settle!)
          _      (when (#{"token" "token-set" "theme"} (:op e)) (st/emit! (dwtp/propagate-workspace-tokens)) (page/settle!))
          _      (drain!)
          named  (into #{} (keep #(try (id-of %) (catch :default _ nil))) (concat [(:id e) (:as e)] (:ids e)))
          _      (give-back! (:op e) named before n)
          redo   (into [] (comp (filter #(= (file-id) (:file-id %))) (mapcat :redo)) (subvec (:commits @done) n))
          s      {:names @names :ids (into #{} (keep #(try (id-of %) (catch :default _ nil))) (cons (:id e) (:ids e)))}]
    (-> acc (update :asked #(merge-with into % (asked/asked-of before (data-now) e redo s))) (update :declared #(merge-with into % (asked/declared-of s before redo))))))

;; --- the tokens that the operations ask for are there after the last one (kept.cljs)

(defn- place-of "The objects of the page of a layer, or nil without it." [id] (some (fn [{:keys [objects]}] (when (contains? objects id) objects)) (vals (:pages-index (data-now)))))
(defn- tokens-of "nil if the layer is not there." [id] (when-let [objects (place-of id)] (or (:applied-tokens (get objects id)) {})))
(defn- still-asked [asked {:keys [tokens] :as e}]
  (let [named   (into #{} (keep #(try (id-of %) (catch :default _ nil))) (concat [(:id e) (:as e)] (:ids e)))
        inside? (fn [id] (boolean (some named (when-let [objects (place-of id)] (cfh/get-parent-ids objects id)))))
        given   (into {} (for [[n attrs] tokens a (tokens/expand-token-attrs (if (coll? attrs) attrs [attrs]))] [a (whole-key n)]))]
    (kept/after asked e {:named named :inside? inside? :tokens-of tokens-of :given given})))
(defn- keep-tokens! "Puts back the ones that Penpot took off without being asked, and it is an error if they do not stay." [asked]
  (p/loop [l (seq (kept/lost asked tokens-of))]
    (if l
      (let [[[id attr] token] (first l)] (p/do (goto! (page-with id)) (token! id token [(name attr)]) (page/settle!) (p/recur (next l))))
      (when-let [[[id attr] token] (first (kept/lost asked tokens-of))]
        (no "the token " token " does not stay in the " (name attr) " of " (:name (layer id)) ": another operation takes it off")))))

(defn- beat! "Says that this process is there, and in what." [step] (when (and (.-send js/process) (.-connected js/process)) (.send js/process #js {:beat true :step step})))

(defn- run-ops! [ops]
  (p/loop [acc {:asked {} :declared {}} i 1 l (seq ops) wanted {}]
    (if-not l (p/do (keep-tokens! wanted) (drain!) acc)
            (p/let [_ (beat! (str "operation " i " of " (count ops) " (" (:op (first l)) ")"))
                    acc (p/catch (p/do (run-op! acc (first l))) (fn [e] (throw (ex-info (str "operation " i " (" (:op (first l)) "): " (or (ex-message e) e)) {} e))))] (p/recur acc (inc i) (next l) (still-asked wanted (first l)))))))

(defn- run-script! "A script as the ones of the plugins: `penpot`, `storage`, `wait(ms)`, `layer(id)`, `open(page)`." [{:keys [code]}]
  (p/let [before (data-now) n (count (:commits @done)) a @the-api
          open   (fn [p] (goto! (the-page (if (string? p) p (.-id ^js p)))))
          penpot (js/Proxy. a #js {:get (fn [o k] (case k "openPage" open ("waitForLayoutUpdate" "waitForSave") page/settle! (js/Reflect.get o k))) :set (fn [o k v] (js/Reflect.set o k v))})
          f      (AsyncFunction. "penpot" "storage" "wait" "layer" "open" code)
          r      (f penpot #js {} (fn [ms] (p/do (p/delay (or ms 0)) (page/settle!))) (.-shape ctx) open)
          _      (page/settle!) _ (drain!)
          redo   (into [] (comp (filter #(= (file-id) (:file-id %))) (mapcat :redo)) (subvec (:commits @done) n)) s {:names {} :ids (into #{} (keep :id) redo)}]
    {:asked (asked/asked-of before (data-now) {:op "script"} redo s) :declared (asked/declared-of s before redo) :returned (when (some? r) (js->clj (js/JSON.parse (or (js/JSON.stringify r) "null"))))}))

(defn- run-themes! "Penpot's import loses which themes and sets are on." [{:keys [themes sets]}]
  (p/let [lib (or (dsh/lookup-tokens-lib @st/state) (no "the file has no tokens")) by-name (into {} (map (juxt ctob/get-name ctob/get-id)) (ctob/get-sets lib))
          sets (or sets (into [] (comp (mapcat #(:sets (or (ctob/get-theme-by-path lib %) (no "no theme " %)))) (distinct)) themes))
          change {:type :set-tokens-status :theme-ids (into #{} (map #(or (some-> (ctob/get-theme-by-path lib %) ctob/get-id) (no "no theme " %))) themes) :set-ids (into #{} (map #(or (by-name %) (no "no set " %))) sets)}
          _ (st/emit! (dch/commit-changes {:redo-changes [change] :undo-changes [] :origin (ptk/data-event ::asked) :file-id (file-id)}))
          _ (st/emit! (dwtp/propagate-workspace-tokens)) _ (page/settle!)] {}))

;; --- what a person had put in a layer that its component has made again

(defn- words-of [content] (str/join "\n" (map #(apply str (map :text (:children %))) (filter #(= "paragraph" (:type %)) (tree-seq :children :children content)))))
(defn- base-name "Without what comes after an @, that is for other programs." [s] (str/trim (first (str/split (str (:name s)) #" ?@"))))
(defn- held "What a person chose in a copy: its words, which component goes in that place, or only if it is seen." [s]
  (cond (and (cfh/text-shape? s) (some (set (:touched s)) [:text-content-text :text-content-structure])) :text
        (and (:component-id s) (ctk/get-swap-slot s)) :swap
        (contains? (:touched s) :visibility-group) :hidden))

(defn- place-for
  "The new layer that has taken the place of `s`, that is not there any more: of the same kind and name, inside of the nearest parent that is still there.
  With several, the one with more parents of the same names. nil when it is not clear: nobody guesses."
  [old new s kind claimed]
  (let [near (some #(when (contains? new %) %) (cfh/get-parent-ids old (:id s)))
        path (fn [objs id] (map #(base-name (get objs %)) (take-while #(not= near %) (cfh/get-parent-ids objs id))))
        mine (path old (:id s))
        same (fn [id] (count (take-while true? (map = mine (path new id)))))
        l    (when (and near (not= near uuid/zero))
               (filter (fn [id] (let [x (get new id)] (and (not (contains? old id)) (not (claimed id)) (= (base-name x) (base-name s)) (case kind :text (cfh/text-shape? x) :swap (ctk/instance-head? x) (= (:type x) (:type s))))))
                       (cfh/get-children-ids new near)))
        most (when (seq l) (apply max (map same l))) l (filter #(= most (same %)) l)]
    (when (= 1 (count l)) (first l))))

(defn- carry!
  "An update of the page throws away what a person had put in a layer when its component has another one in its place. With `keep` it goes to the new one:
  first the components chosen, then the words, then what is only seen or hidden. {id of the old layer #{:layers}} of the ones that have their place."
  [before kinds]
  (p/loop [todo (for [kind [:swap :swap :text :hidden] :when (contains? kinds kind) [page-id p] (:pages-index before)] [kind page-id (:objects p)]) done {} claimed #{}]
    (if-let [[kind page-id old] (first todo)]
      (let [new  (get-in (data-now) [:pages-index page-id :objects])
            lost (when (and new (not (identical? new old)))
                   (filter (fn [s] (and (not (contains? new (:id s))) (not (done (:id s))) (= kind (held s)))) (vals old)))
            [pairs claimed] (reduce (fn [[l used] s] (if-let [id (place-for old new s kind used)] [(conj l [s id]) (conj used id)] [l used])) [[] claimed] lost)]
        (if (empty? pairs) (p/recur (next todo) done claimed)
          (p/do (goto! page-id)
                (doseq [[s id] pairs]
                  (let [^js x (shape/shape-proxy me (file-id) page-id id) now (get new id)
                        inside (take-while #(contains? new %) (cfh/get-parent-ids new id))
                        covered? (some #(and (not (contains? old %)) (:hidden (get new %))) inside)]
                    (when (and (contains? kinds :hidden) (contains? (:touched s) :visibility-group) (not covered?) (not= (boolean (:hidden s)) (boolean (:hidden now)))) (set! (.-hidden x) (boolean (:hidden s))))
                    (case kind
                      :text (let [w (words-of (:content s))] (when (not= w (words-of (:content now))) (set! (.-characters x) w)))
                      :swap (when (not= (:component-id s) (:component-id now)) (.swapComponent x (library/lib-component-proxy me (:component-file s) (:component-id s))))
                      nil)))
                (page/settle!)
                (p/recur (next todo) (into done (map (fn [[s _]] [(:id s) #{:layers}])) pairs) claimed))))
      done)))

(declare faults all-files)
;; In an update a layer whose place was touched stays where it is, and what it has inside goes where it would be in the component: the drawing of an icon
;; is left out of its frame. Each one goes back to the place that its frame gives it, with the renderer of the page, the outer ones first.
(defn- frame-drawings! [page-id]
  (p/loop [left 4]
    (let [objects (get-in (data-now) [:pages-index page-id :objects]) libs (all-files) file (get libs (file-id))
          main-of (fn [s] (try (seen/near-main {:file file :libs libs} {:page-id page-id :objects objects} s) (catch :default _ nil)))
          odd     (into {} (keep (fn [s] (when-let [to (seen/out-of-scale objects s main-of)] [(:id s) to]))) (vals objects))
          tree    (into {} (comp (remove (fn [[id _]] (some odd (cfh/get-parent-ids objects id))))
                                 (map (fn [[id to]] (let [b (:selrect (get objects id)) by (fn [k] (if (> (k b) 0.01) (/ (k to) (k b)) 1)) x (by :width) y (by :height)]
                                                      [id {:modifiers (cond-> (ctm/empty)
                                                                        (or (> (abs (- 1 x)) 0.0001) (> (abs (- 1 y)) 0.0001)) (ctm/resize (gpt/point x y) (gpt/point (:x b) (:y b)))
                                                                        true (ctm/move (gpt/point (- (:x to) (:x b)) (- (:y to) (:y b)))))}]))))
                        odd)]
      (when (and (seq tree) (pos? left))
        (p/do (st/emit! (dwm/apply-wasm-modifiers tree :ignore-touched true :ignore-constraints true :ignore-snap-pixel true :skip-component-sync? true))
              (->> (page/end!) (p/fmap take!))
              (p/recur (dec left)))))))

;; An update lays out the page that is open with the renderer, and every other page of the file with the old engine of the browser, that knows less
;; of texts and of boxes that hug: its heights are not the ones that a person sees when that page is touched. So each one is opened and laid out again.
;; A paragraph is broken into lines in the whole part of its width: in a box of 144.99998 a title that needs 145 has two lines. The layout leaves such numbers.
(defn- hairs "The texts of a page whose width is a hair under a whole number." [objects]
  (filter (fn [t] (and (= :auto-height (:grow-type t)) (let [w (get-in t [:selrect :width] 0) r (js/Math.round w)] (and (< w r) (< (- r w) 0.001))))) (vals objects)))

(defn- lay-out-page!
  "Measures the texts and lays out the boards of a page. A text that has another width after it, or a hair less than a whole one, is measured again, a few times at most."
  [p]
  (p/loop [left 4]
    (let [objects #(get-in (data-now) [:pages-index p :objects]) all (vals (objects)) texts (filter #(and (cfh/text-shape? %) (not= :fixed (:grow-type %))) all)
          boards (into #{} (comp (filter ctl/any-layout?) (map :id)) all)]
      (when-let [l (seq (hairs (objects)))]
        (st/emit! (dwsh/update-shapes (into [] (comp (mapcat #(cons (:id %) (cfh/get-parent-ids (objects) (:id %)))) (distinct) (remove #{uuid/zero})) l) numbers/clean-shape {:ignore-touched true})))
      (when (seq texts) (st/emit! (dwwt/resize-wasm-text-all (mapv :id texts) {:skip-component-sync? true})))
      (when (seq boards) (st/emit! (ptk/data-event :layout/update {:page-id p :ids boards :skip-component-sync? true})))
      (p/do (->> (page/end!) (p/fmap take!))
            (let [now (objects)]
              (when (and (> left 1) (or (and (= left 4) (seq (hairs now))) (some (fn [t] (> (abs (- (get-in t [:selrect :width]) (get-in now [(:id t) :selrect :width] 0))) 0.1)) (filter #(= :auto-height (:grow-type %)) texts))))
                (p/recur (dec left))))))))

(defn- lay-out-again! [n drawings?]
  (p/loop [l (into [] (comp (filter #(= (file-id) (:file-id %))) (mapcat :pages) (distinct) (filter (set (:pages (data-now))))) (subvec (:commits @done) n))]
    (when-let [p (first l)]
      (p/do (goto! p) (lay-out-page! p) (when drawings? (frame-drawings! p)) (p/recur (next l))))))

;; The update of the page brings the value of a gap and forgets its token, and never looks at the tokens of a layer that was swapped or whose size was
;; touched: the old token puts the old value again right after. A piece that was swapped also loses that it fills its place, and gets the fixed width that
;; its component has on its own. With `follow` the tokens of every copy and its plain styles are the ones that its component gives; what
;; the rules of the design call content stays (see verify.cljs).
(defonce ^:private the-task (atom nil))
(defn- as-asked "A layer with the styles and tokens of `wants`; the size is for the page." [s {:keys [own tokens]}]
  (cond-> (reduce-kv (fn [s k v] (if (nil? v) (dissoc s k) (assoc s k v))) s (dissoc own :width :height :drawing))
    (:drawing own) (update :content path/move-content (let [[x y] (:drawing own)] (gpt/point (- x) (- y)))) ; its drawing goes back into its box
    (seq tokens) (update :applied-tokens (fn [now] (reduce-kv (fn [m k v] (if v (assoc m k v) (dissoc m k))) (or now {}) tokens)))))
(defn- follow! []
  (p/let [found (faults (:file @the-task) (data-now) {} (:rules @the-task))
          token? (fn [attr] (str/starts-with? (name attr) "token-"))
          odd   (filter #(and (= :own (:kind %)) (or (:take %) (token? (:attr %)))) (:faults found))
          wants (reduce (fn [m {:keys [id attr want] own :take}]
                          (cond-> m own (update-in [(uuid/uuid id) :own] merge own) (token? attr) (assoc-in [(uuid/uuid id) :tokens (keyword (subs (name attr) 6))] want))) {} odd)]
    (doseq [{:keys [page name attr what] own :take} odd :when (or (:width own) (:height own))] (say "follow size:" page ">" name (clojure.core/name attr) what))
    (p/loop [l (seq (group-by page-with (keys wants)))]
      (when-let [[page-id ids] (first l)]
        (p/do (goto! page-id)
              (st/emit! (dwsh/update-shapes ids (fn [s] (as-asked s (get wants (:id s)))) {:ignore-touched true}))
              (page/settle!)
              (doseq [id ids k [:width :height] :let [v (get-in wants [id :own k])] :when v] (st/emit! (dwt/update-dimensions [id] k v {:ignore-touched true})))
              (page/settle!)
              (p/recur (next l)))))
    (update-vals wants (fn [_] #{:tokens}))))

(defn- redraw!
  "The drawings of copies that are painted away from their box go back into it: the ones inside of `ids`, or all of the file."
  [ids]
  (p/let [found (faults (:file @the-task) (data-now) {} (:rules @the-task))
          inside? (fn [id page-id] (or (empty? ids) (some (set ids) (cons id (cfh/get-parent-ids (get-in (data-now) [:pages-index page-id :objects]) id)))))
          off (into {} (keep (fn [{:keys [attr id take]}] (let [id (uuid/uuid id)] (when (and (= :drawing attr) (inside? id (page-with id))) [id {:own take}])))) (:faults found))]
    (say "redraw" (count off))
    (p/loop [l (seq (group-by page-with (keys off)))]
      (when-let [[page-id ids] (first l)]
        (p/do (goto! page-id)
              (st/emit! (dwsh/update-shapes ids (fn [s] (as-asked s (get off (:id s)))) {:ignore-touched true}))
              (page/settle!)
              (p/recur (next l)))))))

;; The update takes a piece that was swapped as a copy on its own: what the copy never said about its place (that it is hidden, that it fills it, its
;; size, its name) comes from the component of the piece, and not from the layer whose place it has. So an icon that nobody sees is seen again.
(defn- in-their-place!
  "The swapped pieces that the update took out of their place have again what the layer of that place says."
  [before]
  (let [wants (seen/out-of-place before (get (all-files) (file-id)) (all-files))]
    (say "in their place" (count wants))
    (p/loop [l (seq (group-by #(:page (get wants %)) (keys wants)))]
      (when-let [[page-id ids] (first l)]
        (p/do (goto! page-id)
              (st/emit! (dwsh/update-shapes ids (fn [s] (let [{:keys [own tokens]} (get wants (:id s))] (seen/with-place-tokens (reduce-kv (fn [s k v] (if (nil? v) (dissoc s k) (assoc s k v))) s own) tokens))) {:ignore-touched true}))
              (page/settle!)
              (doseq [id ids [k v] (:size (get wants id))] (st/emit! (dwt/update-dimensions [id] k v {:ignore-touched true})))
              (page/settle!)
              (p/recur (next l)))))))

(defn- run-update! "\"Update\" of the page, for each library, and then the values of the tokens, as its button does. `keep`: see `carry!`; `follow`: see `follow!`." [{:keys [libraries keep follow]}]
  (p/loop [l libraries before (data-now) n (count (:commits @done))]
    (if-let [lib (first l)]
      (p/do (->> (page/event! (dwl/sync-file (file-id) (uuid/uuid lib))) (p/fmap take!)) (p/recur (next l) before n))
      (p/let [_ (in-their-place! before) followed (when follow (follow!)) _ (->> (page/event! (dwtp/propagate-workspace-tokens)) (p/fmap take!))]
            (p/let [asked (when (seq keep) (carry! before (into #{} (map {"text" :text "component" :swap "hidden" :hidden}) keep))) _ (->> (page/end!) (p/fmap take!))
                    _     (lay-out-again! n follow)
                    ;; a piece that was just put in its place has the size of its component on its own, and a frame of another size leaves its drawing as it was
                    more  (p/loop [left 3 got {}]
                            (p/let [now (when (and follow (pos? left)) (follow!))]
                              (if (empty? now) got
                                (p/do (->> (page/end!) (p/fmap take!)) (lay-out-again! n follow) (p/recur (if (= now got) 0 (dec left)) (merge got now))))))]
              {:asked (merge-with into {} asked followed more) :carried (count asked) :followed (count followed)})))))

(defn- visit!
  "Goes to pages as a person does, so that the page mends there what it mends when it is opened."
  [ids] (p/loop [l ids] (when-let [p (first l)] (say "page" p) (p/do (if (= p (:page-id (page/state))) (->> (page/end!) (p/fmap take!)) (goto! p)) (p/recur (next l))))))

(defn- run-step! [{:keys [do] :as step}]
  (beat! (str do))
  (case do
    "ops" (run-ops! (:ops step))
    "script" (run-script! step)
    "themes" (run-themes! step)
    "update" (run-update! step)
    ;; what "update main" changed here from a copy in another file
    "changes" (p/let [redo (t/decode-str (fs/readFileSync (:changes step) "utf8")) _ (st/emit! (dch/commit-changes {:redo-changes redo :undo-changes [] :origin (ptk/data-event ::asked) :file-id (file-id)})) _ (page/settle!)]
                {:asked (into {} (keep (fn [c] (when-let [id (or (:id c) (:parent-id c))] [id (disj guard/kinds :outside :sizes)]))) redo)})
    "pages" (p/let [data (data-now) l (into [] (filter #(or (empty? (:pages step)) (contains? (set (:pages step)) (get-in data [:pages-index % :name])))) (:pages data))] (when (empty? l) (no "no page with that name")) (visit! l) {})
    (no "a page does not do " (pr-str do))))

(defn- all-files "Every file that is open, with this one as it is now." [] (:files (page/state)))
(defn- looked-at
  "What a step did that nobody asked for. `allow`: the kinds that the piece says by name."
  [f before after asked was allow]
  (let [libs (all-files) allow (into #{} (map keyword) allow) id (:id f)]
    (into [] (comp (remove #(guard/allowed? allow %)) (map #(-> % (dissoc :in) (assoc :file (:name f)))) (take 400))
          (guard/problems (assoc f :data before) (assoc f :data after) (assoc libs id (assoc f :data after)) asked (assoc was id before)))))

(defn- faults
  "The state of the file against its components, for `verify`."
  [f data declared rules]
  (p/let [libs (assoc (all-files) (:id f) (assoc f :data data)) sid (cfo/get-effective-tokens-source data) source (get libs sid)
          tokens (when source (p/catch (p/do (values/token-values (assoc f :data data) source)) (fn [_] nil)))]
    (assoc (verify/faults (assoc f :data data) libs tokens declared rules) :no-theme (nil? tokens))))

(defn- changes-since [n id] (into [] (comp (filter #(= id (:file-id %))) (mapcat :redo)) (subvec (:commits @done) n)))

(def ^:private broken (atom false))
(defn run
  "`given`: files on disk as the job has them; `was`: the libraries as they were before it. A step has its own `allow`. `verify`: {:declared :rules}."
  [{:keys [file given was steps out dry verify] :as task}]
  (p/let [_     (page/start!)
          _     (reset! names (into {} (map (fn [[k v]] [(whole-key k) v])) (:names task)))
          _     (reset! the-task {:rules (:rules task)})
          a     (js/performance.now)
          id    (uuid/uuid file)
          get'  (fn [id] (if-let [f (get given (keyword (str id)))] (files/plain (t/decode-str (fs/readFileSync f "utf8"))) (p/fmap files/plain (server/rpc "get-file" {:id id}))))
          [f rows vars] (p/all [(get' id) (server/rpc "get-file-libraries" {:file-id id}) (server/rpc "get-font-variants" {:file-id id})])
          libs  (p/all (mapv (fn [{:keys [id] :as row}] (p/fmap (fn [l] [id (merge row (dissoc l :synced-at))]) (get' id))) rows))
          libs  (into {} libs)
          _     (swap! the-task assoc :file f)
          was   (into {} (map (fn [[k path]] [(uuid/uuid (whole-key k)) (:data (files/plain (t/decode-str (fs/readFileSync path "utf8"))))])) was)
          open! (fn [data] (p/let [r (page/open! {:file (assoc f :data data) :libs libs :page-id (first (:pages data)) :team-id (:team-id f) :profile {:id (uuid/next)} :team-features (:features f)
                                                 :font-variants vars :bytes bytes-of :upload (when-not dry upload)})] (set-flags!) (take! r)))
          t-read (secs a)
          _     (open! (:data f))
          t-open (- (secs a) t-read)
          _     (say (:name f) "open" (count libs) "libraries" (mem) "MB")
          rows  (p/loop [todo (map-indexed vector steps) rows [] n 0 before (:data f)]
                  (if-let [[i step] (first todo)]
                    (let [t1 (js/performance.now) named @names last? (nil? (next todo))]
                      (p/let [r (->> (p/do (p/let [r (run-step! step) _ (say "done" (:do step)) _ (->> (page/end!) (p/fmap take!)) _ (say "ended")
                                                   ;; the last one also opens each page that changed
                                                   _ (when (and last? (not= "pages" (:do step))) (visit! (into [] (distinct) (filter (set (:pages (data-now))) (mapcat (fn [c] (when (= id (:file-id c)) (:pages c))) (:commits @done))))))
                                                   _ (say "looking")
                                                   found (looked-at f before (data-now) (:asked r) was (:allow step))]
                                             (if (seq found) {:failed (str "it would do " (count found) " things that nobody asked for") :problems (vec (take 200 found))} r)))
                                     (p/merr (fn [e] (say "failed" (or (.-stack e) e)) (p/resolved {:failed (or (ex-message e) (str e)) :stack (when-not (ex-data e) (.-stack e))}))))]
                        (cond
                          ;; the renderer does not work any more after one of its own errors: the steps left need another process
                          (and (:failed r) (str/includes? (:failed r) "WASM Error"))
                          (do (reset! broken true) (swap! done update :commits subvec 0 n) (reset! names named)
                              (conj rows {:step i :failed (:failed r) :stack (:stack r) :seconds (secs t1)}))
                          (:failed r)
                          ;; the page may be half way: it is opened again as it was before this step, so that the next ones are tried too
                          (p/do (page/close!) (swap! done update :commits subvec 0 n) (reset! names named) (open! before)
                                (p/recur (next todo) (conj rows {:step i :failed (:failed r) :problems (:problems r) :stack (:stack r) :seconds (secs t1)}) n before))
                          :else
                          (let [others (into {} (comp (map :file-id) (remove #{id}) (distinct) (map (fn [o] [o (changes-since n o)]))) (subvec (:commits @done) n))]
                            ;; PENPOT_CLI_SHOW=id,id: every change of those layers, one by one
                            (when-let [ids (some-> (.. js/process -env -PENPOT_CLI_SHOW) (str/split #",") set)]
                              (doseq [c (subvec (:commits @done) n) x (:redo c) :when (ids (str (:id x)))]
                                (say (str (some-> (:origin c) str)) (pr-str (update x :operations (fn [l] (mapv (juxt :attr :val :ignore-touched) l)))))))
                            (say "step" i (:do step) (count (changes-since n id)) "changes" (secs t1) "s" (mem) "MB")
                            (p/recur (next todo) (conj rows (merge r {:step i :redo (changes-since n id) :foreign others :seconds (secs t1)})) (count (:commits @done)) (data-now))))))
                    rows))
          end   (if @broken nil (data-now))
          here  (ch/process-changes (:data f) (into [] (mapcat :redo) rows) false)
          odd   (into [] (comp (mapcat (fn [[pid p]] (map (fn [s] [pid s]) (vals (:objects p))))) (keep (fn [[pid s]] (let [x (get-in here [:pages-index pid :objects (:id s)])] (when-not (identical? x s) (when-let [k (seq (remove #(or (= :position-data %) (= (get s %) (get x %))) (keys s)))] [(:name s) (vec k)]))))) (take 5)) (:pages-index end))]
    (say "compared")
    (when (seq odd) (no "the page has something that its changes do not give: " (pr-str odd)))
    (p/let [as-set (fn [m] (into {} (map (fn [[k v]] [(whole-key k) (into #{} (map keyword) v)])) m))
            given' (when verify (reduce (fn [m r] (merge-with into m (update-keys (:declared r) str))) (as-set (:declared verify)) rows))
            now    (when (and verify end) (faults f end given' (:rules verify)))
            had    (when (and verify end (:is-shared f)) (faults f (if (get was id) (get was id) (:data f)) {} (:rules verify)))]
    (fs/writeFileSync out (t/encode-str {:faults now :had (when had (into #{} (map (juxt :id :kind :attr)) (:faults had))):id id :revn (:revn f) :vern (:vern f) :names @names :broken @broken :rows rows :read t-read :open t-open :seconds (secs a) :memory (mem)}))
    nil)))

(defn main []
  (let [end (fn [m] (if (.-send js/process) (.send js/process (clj->js m) (fn [] (.exit js/process 0))) (do (println (pr-str m)) (.exit js/process 0))))
        go  (fn [task] (-> (p/do (run (js->clj task :keywordize-keys true))) (p/then (fn [_] (end {:ok true}))) (p/catch (fn [e] (end {:failed (or (ex-message e) (str e)) :stack (.-stack e)})))))]
    (if (.-send js/process)
      (do (.on js/process "disconnect" (fn [] (.exit js/process 0))) (.once js/process "message" (fn [task] (js/setInterval #(beat! nil) 5000) (go task))) (page/start!))
      (go (js/JSON.parse (fs/readFileSync (aget (.-argv js/process) 2) "utf8"))))))
