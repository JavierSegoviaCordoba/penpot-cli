;; Invented files, drawn and changed with Penpot's own code, so that what a person would leave in them (ids, links, touched groups) is right.
;; A world is {:files {key file} :names {label id}}. A layer is named by its label, or by a path: [label "Child" "Grandchild"].
;; `make-component` is adapted from common/src/app/common/test_helpers/components.cljc (MPL 2.0, Copyright (c) KALEIDOS SUBSIDIARY SL).
(ns penpot-oracle.world
  (:require
   [app.common.data :as d]
   [app.common.features :as ffeat]
   [app.common.files.changes :as ch]
   [app.common.files.changes-builder :as pcb]
   [app.common.files.helpers :as cfh]
   [app.common.files.validate :as validate]
   [app.common.geom.point :as gpt]
   [app.common.geom.shapes :as gsh]
   [app.common.logic.libraries :as cll]
   [app.common.logic.shapes :as cls]
   [app.common.logic.variants :as clv]
   [app.common.schema :as sm]
   [app.common.types.component :as ctk]
   [app.common.types.components-list :as ctkl]
   [app.common.types.container :as ctn]
   [app.common.types.file :as ctf]
   [app.common.types.modifiers :as ctm]
   [app.common.types.page :as ctp]
   [app.common.types.pages-list :as ctpl]
   [app.common.types.shape :as cts]
   [app.common.types.shape-tree :as ctst]
   [app.common.types.shape.layout :as ctl]
   [app.common.types.text :as txt]
   [app.common.uuid :as uuid]))

(defn- no [& why] (throw (ex-info (apply str why) {})))

(defn id [w label] (or (get-in w [:names label]) (no "nothing is called " label)))
(defn- call "Gives a label to an id." [w label id] (cond-> w label (assoc-in [:names label] id)))

(defn add-file [w key]
  (let [file (ctf/make-file {:name (str "Example " (name key)) :features ffeat/default-features :is-shared true})]
    (-> w (assoc-in [:files key] file) (assoc-in [:on key] (first (:pages (:data file)))) (call key (:id file)) (call (keyword (str (name key) "-first")) (first (:pages (:data file)))))))
(defn world [& keys] (reduce add-file {} keys))

(defn page [w key] (ctpl/get-page (get-in w [:files key :data]) (get-in w [:on key])))
(defn add-page "A new page, where the next things are drawn." [w key label]
  (let [p (ctp/make-empty-page {:id (uuid/next) :name (name label)})]
    (-> w (update-in [:files key :data] ctpl/add-page p) (assoc-in [:on key] (:id p)) (call label (:id p)))))
(defn on-page [w key label] (assoc-in w [:on key] (id w label)))

(defn- libraries [w] (into {} (map (juxt :id identity)) (vals (:files w))))

(defn find-id "The id of a layer of the page that is open." [w key ref]
  (let [objects (:objects (page w key))]
    (if (vector? ref)
      (reduce (fn [parent step] (or (if (number? step) (get-in objects [parent :shapes step]) (some #(when (= step (:name (objects %))) %) (:shapes (objects parent))))
                                    (no "no layer " ref))) (id w (first ref)) (rest ref))
      (if (uuid? ref) ref (id w ref)))))
(defn layer [w key ref] (get-in (page w key) [:objects (find-id w key ref)]))

(defn change "Applies the changes that `f` adds to the ones of the page, as a commit does." [w key f]
  (let [p (page w key) file (get-in w [:files key])
        changes (f (-> (pcb/empty-changes nil) (pcb/with-page p) (pcb/with-objects (:objects p)) (pcb/with-library-data (:data file))))]
    (update-in w [:files key :data] ch/process-changes (:redo-changes changes) true)))

;; --- drawing

(defn- content-of "The content of a text: a string, or one [string styles] for each paragraph." [words styles]
  (if (string? words)
    (txt/change-text nil words styles)
    (let [parts (map (fn [[words styles]] (txt/change-text nil words styles)) words)]
      (assoc-in (first parts) [:children 0 :children] (into [] (mapcat #(get-in % [:children 0 :children])) parts)))))

(defn- shape-of [type attrs parent]
  (let [attrs (-> attrs (dissoc :words :styles) (update :x (fnil + 0) (:x parent 0)) (update :y (fnil + 0) (:y parent 0)))]
    (cts/setup-shape (cond-> (merge {:type type :width 100 :height 60 :id (uuid/next)} attrs)
                       (= :text type) (assoc :content (content-of (:words attrs "") nil))
                       (:content attrs) (-> (update :content (fn [l] (mapv #(update % :params (fn [p] (reduce-kv (fn [p k v] (assoc p k (+ v (if (#{:x :c1x :c2x} k) (:x attrs) (:y attrs))))) {} p))) l)))
                                            (dissoc :x :y :width :height))))))

(defn draw
  "Draws a tree: [type label {attributes} & children]. The place of a layer is from its parent. `:words` and `:styles`: of a text. In `parent` and at `index`, if any."
  ([w key spec] (draw w key nil nil spec))
  ([w key parent index [type label attrs & children]]
   (let [parent-id (if parent (find-id w key parent) uuid/zero) p (layer w key parent-id)
         shape (shape-of type attrs (when parent p))
         shape (cond-> shape (= :text type) (assoc :content (content-of (:words attrs "") (:styles attrs))))
         shape (assoc shape :name (:name attrs (name label)) :parent-id parent-id :frame-id (if (cfh/frame-shape? p) parent-id (:frame-id p)))
         w     (-> (change w key #(pcb/add-object % shape {:index index}))
                   (call label (:id shape)))]
     (reduce (fn [w child] (draw w key label nil child)) w children))))

(defn settle "Groups and booleans take the size of what they have, and a grid puts its layers in cells. To be called after drawing." [w key & refs]
  (change w key (fn [c] (reduce (fn [c ref]
                                  (let [id (find-id w key ref)]
                                    (if (ctl/grid-layout? (layer w key ref))
                                      (pcb/update-shapes c [id] (fn [s objects] (ctl/assign-cells s objects)) {:with-objects? true})
                                      (pcb/resize-parents c (take 1 (:shapes (layer w key ref))))))) c refs))))

(defn component "Makes a component of a board." [w key label ref & {:as more}]
  (let [root (layer w key ref) p (page w key) file-id (get-in w [:files key :id])
        [_ shapes] (ctn/convert-shape-in-component root (:objects p) file-id) id (:component-id (first shapes))]
    (-> w
        (update-in [:files key :data] (fn [d] (-> (reduce (fn [d s] (ctpl/update-page d (:id p) #(assoc-in % [:objects (:id s)] s))) d shapes)
                                                  (ctkl/add-component (merge {:id id :name (:name root) :path "" :main-instance-id (:id root) :main-instance-page (:id p)} more))
                                                  (ctkl/update-component id #(merge % more)))))
        (call label id))))

(defn variant "Makes a component of a board that is inside of a container of variants." [w key container label ref value]
  (let [container-id (id w container)]
    (-> (component w key label ref :variant-id container-id :variant-properties [{:name "Size" :value value}])
        (change key #(pcb/update-shapes % [(find-id w key ref)] (fn [s] (assoc s :variant-id container-id :variant-name value)))))))

(defn copy "A copy of the component `of`, of the file `from`. Inside of a main it is one more piece of it." [w key from of label & {:keys [parent x y] :or {x 0 y 0}}]
  (let [p (page w key) parent-id (if parent (find-id w key parent) uuid/zero) at (get-in p [:objects parent-id]) new (volatile! nil)
        frame-id (if (cfh/frame-shape? at) parent-id (:frame-id at))]
    (-> (change w key (fn [c]
                        (let [[shape c] (cll/generate-instantiate-component c (:objects p) (id w from) (id w of) (gpt/point (+ x (if parent (:x at) 0)) (+ y (if parent (:y at) 0)))
                                                                            p (libraries w) nil (when parent parent-id) frame-id {})]
                          (vreset! new (:id shape)) c)))
        (call label @new))))

;; --- changing, as a person does: in a copy it is a touch

(defn edit [w key ref f & args]
  (let [id (find-id w key ref)] (change w key #(-> % (pcb/update-shapes [id] (fn [s] (apply f s args))) (pcb/resize-parents [id])))))
(defn put "Sets attributes; nil takes one away." [w key ref attrs]
  (edit w key ref (fn [s] (reduce-kv (fn [s k v] (if (nil? v) (dissoc s k) (assoc s k v))) s attrs))))

(defn rename "Another name for a component and for its main." [w key label ref name]
  (-> (put w key ref {:name name}) (update-in [:files key :data] ctkl/update-component (id w label) #(assoc % :name name))))

(defn place "Moves a layer with all that it has, to x and y from where it is." [w key ref x y]
  (let [id (find-id w key ref) ids (cfh/get-children-ids-with-self (:objects (page w key)) id)]
    (change w key #(-> % (pcb/update-shapes ids (fn [s] (gsh/move s (gpt/point x y)))) (pcb/resize-parents [id])))))

(defn size "Gives another size to a layer; what it has follows by its constraints." [w key ref width height]
  (let [id (find-id w key ref) before (layer w key ref) after (gsh/transform-shape before (ctm/change-size before width height)) objects (:objects (page w key))]
    (reduce (fn [w child] (change w key (fn [c] (cll/generate-follow-parent c (ctn/make-container (page w key) :page) child before after nil))))
            (change w key #(pcb/update-shapes % [id] (fn [_] after)))
            (map objects (:shapes before)))))

(defn turn "Turns a layer with all that it has, in degrees, around its centre." [w key ref angle]
  (let [objects (:objects (page w key)) top (layer w key ref) centre (gsh/shape->center top)]
    (change w key #(pcb/update-shapes % (cfh/get-children-ids-with-self objects (:id top)) (fn [s] (gsh/transform-shape s (ctm/rotation-modifiers s centre angle)))))))

(defn words "Other words in a text, with the styles that it has, or other styles." [w key ref text & {:as styles}]
  (edit w key ref update :content (fn [c] (txt/change-text c text styles))))
(defn style "Other styles in a text, with the words that it has." [w key ref styles]
  (edit w key ref update :content (fn [c] (txt/transform-nodes txt/is-content-node? #(merge % styles) c))))

(defn delete [w key & refs]
  (let [ids (into #{} (map #(find-id w key %)) refs)] (change w key #(second (cls/generate-delete-shapes % ids {})))))
(defn move "Puts layers in another parent, or in another place of it." [w key parent index & refs]
  (let [ids (into #{} (map #(find-id w key %)) refs)] (change w key #(cls/generate-relocate % (find-id w key parent) index ids))))
(defn detach [w key ref]
  (let [id (find-id w key ref) p (page w key)] (change w key #(cll/generate-detach-instance % (ctn/make-container p :page) (libraries w) id))))

(defn swap
  "Another component in the place of a copy. `keep?`: what was touched stays, as when a variant is changed."
  [w key ref from of label & {:keys [keep?]}]
  (let [p (page w key) objects (:objects p) old (layer w key ref) file (get-in w [:files key]) new (volatile! nil)
        index (cfh/get-position-on-parent objects (:id old)) before (when keep? (cfh/get-children-with-self objects (:id old)))]
    (-> (change w key (fn [c]
                        (let [[shape _ c] (cll/generate-component-swap c objects old (get-in w [:files from :data]) p (libraries w) (id w of) index nil (select-keys old ctk/swap-keep-attrs) (true? keep?))]
                          (vreset! new (:id shape))
                          (if keep? (first (clv/generate-keep-touched c shape old before p (libraries w) (:data file))) c))))
        (call label @new))))

(defn sync "A file takes a library, as an update does." [w key from]
  (let [file-id (id w key) changes (cll/generate-sync-file-changes (pcb/empty-changes nil) nil nil file-id nil (id w from) (libraries w) file-id)]
    (update-in w [:files key :data] ch/process-changes (:redo-changes changes) true)))

(defn asset "A colour or a typography of a library. `kind`: :color or :typography." [w key kind label attrs]
  (let [id (get-in w [:names label] (uuid/next)) there? (contains? (:names w) label)
        kind-key (case kind :color :colors :typography :typographies)
        value (d/without-nils (merge (get-in w [:files key :data kind-key id]) {:id id} attrs))]
    (-> (update-in w [:files key :data] ch/process-changes
                   (cond->> [{:type (keyword (str "add-" (name kind))) kind value}] there? (into [{:type (keyword (str "del-" (name kind))) :id id}])) true)
        (call label id))))
(defn forget-asset [w key kind label] (update-in w [:files key :data] ch/process-changes [{:type (keyword (str "del-" (name kind))) :id (id w label)}] true))

(defn problems "What Penpot finds wrong in a file, with these others: [code]." [file files]
  (if (sm/validate ctf/schema:data (:data file)) (mapv :code (validate/validate-file file (dissoc files (:id file)))) [:not-a-valid-file]))
