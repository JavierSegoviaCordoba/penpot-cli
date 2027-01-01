;; One file broken on purpose for each kind of fault: what is right becomes wrong in one place, and the fault has to be said. [name file-as-it-would-be must].
(ns penpot-checks.broken
  (:require
   [app.common.geom.point :as gpt]
   [app.common.types.path :as path]
   [app.common.uuid :as uuid]
   [penpot-oracle.ids :as ids]
   [penpot-oracle.small.base :as b]
   [penpot-oracle.small.nested :as nested]
   [penpot-oracle.world :as w]))

(defn- raw "Changes a layer with nothing of what Penpot does around it: what a fault of a program leaves." [world key ref f & args]
  (apply update-in world [:files key :data :pages-index (get-in world [:on key]) :objects (w/find-id world key ref)] f args))
(defn- box [s m] (let [{:keys [x y width height] :as r} (merge (select-keys (:selrect s) [:x :y :width :height]) m)]
                   (-> s (merge r) (update :selrect merge r {:x1 x :y1 y :x2 (+ x width) :y2 (+ y height)})
                       (assoc :points [(gpt/point x y) (gpt/point (+ x width) y) (gpt/point (+ x width) (+ y height)) (gpt/point x (+ y height))]))))
(defn- by "Another box, from the one that it has." [s m] (box s (into {} (map (fn [[k v]] [k (+ v (get-in s [:selrect k]))])) m)))
(defn- marked [s & groups] (update s :touched #(into (or % #{}) groups)))
(defn- input [world after & {:as more}]
  (let [id (w/id world :app) files (into {} (map (juxt :id identity)) (vals (:files after))) old (into {} (map (juxt :id :data)) (vals (:files world)))]
    (merge {:file (get files id) :before (get old id) :libs (dissoc files id) :was (dissoc old id) :asked {} :allow #{} :tokens {} :rules {} :declared {}} more)))

(defn- cards "Two copies of the card, and a board of the page with its own things." []
  (-> (b/with-copies)
      (w/draw :app [:frame :mine {:name "Mine" :x 2000 :y 0 :width 300 :height 300} [:rect :photo {:name "Photo" :x 10 :y 10 :width 100 :height 100}] [:text :words {:name "Words" :x 10 :y 150 :width 100 :height 20 :words "Hello Jane Doe" :grow-type :fixed}]])
      (w/put :app :photo {:applied-tokens {:fill "color.brand"} :interactions [{:event-type :click :action-type :prev-screen}]})))
(defn- swapped [] (-> (b/nested {}) (w/swap :app [:one "Badge"] :kit :Star :star2)))
(defn- hidden-place [] (-> (b/nested {}) (w/put :kit :inner {:hidden true}) (w/sync :app :kit) (w/swap :app [:one "Badge"] :kit :Star :star2) (raw :app :star2 assoc :hidden true)))
(defn- stretched "A panel with a photo that goes with its size, in both directions." []
  (-> (w/world :app :kit) (w/draw :kit [:frame :panel {:name "Panel" :x 0 :y 0 :width 200 :height 100} [:rect :photo {:name "Photo" :x 0 :y 0 :width 200 :height 100 :constraints-h :scale :constraints-v :scale}]])
      (w/component :kit :Panel :panel) (w/copy :app :kit :Panel :one :x 500 :y 0)))

(defn- of-the-guard []
  (let [c (cards) n (swapped) h (hidden-place)
        g (fn [name world f must & more] [(str "guard-" name) (apply input world (f world) more) must])]
    [(g "layer-gone" c #(w/delete % :app :photo) {:guard [:layers]})
     (g "words-of-a-copy-gone" (w/words c :app [:one "Title"] "My words") #(update-in % [:files :app :data :pages-index (w/id % :app-first) :objects] dissoc (w/find-id % :app [:one "Title"])) {:guard [:layers] :says "the layer goes away \"My words\""})
     (g "layer-new" c #(w/draw % :app [:rect :new {:name "New" :x 0 :y 0}]) {:guard [:layers] :says "a new layer that nobody asked for"})
     (let [world (w/words c :app [:one "Title"] "My words")]
       [(str "guard-words-go-with-another-component")
        (input world (update-in world [:files :app :data :pages-index (w/id world :app-first) :objects] dissoc (w/find-id world :app [:one "Title"])) :asked {(w/id world :one) #{:components}}) {:guard [:content] :says "its words go with the new component: \"My words\""}])
     (g "words" c #(w/words % :app :words "Hello John Doe") {:guard [:texts]})
     (g "words-of-a-copy" (w/words c :app [:one "Title"] "My words") #(raw % :app [:one "Title"] assoc :content (:content (w/layer % :app [:two "Title"]))) {:guard [:texts]})
     (g "swapped-piece-back" n #(raw % :app :star2 assoc :component-id (w/id % :Badge)) {:guard [:components]})
     (g "name" c #(w/put % :app :photo {:name "Other"}) {:guard [:names]})
     (g "name-of-a-copy" (w/put c :app :one {:name "My card"}) #(raw % :app :one assoc :name "Card") {:guard [:names]})
     (g "hidden" c #(w/put % :app :photo {:hidden true}) {:guard [:hidden] :says "it is hidden"})
     (g "hidden-in-a-copy" (w/put c :app [:one "Title"] {:hidden true}) #(raw % :app [:one "Title"] dissoc :hidden) {:guard [:hidden] :says "it is shown"})
     (g "swapped-piece-shown" h #(raw % :app :star2 dissoc :hidden) {:guard [:hidden] :says "it is shown"})
     (g "token" c #(raw % :app :photo dissoc :applied-tokens) {:guard [:tokens] :says "loses {:fill \"color.brand\"}"})
     (let [world (-> c (w/put :kit :back {:applied-tokens {:r1 "radius.s"}}) (w/sync :app :kit))]
       (g "token-of-a-component" world #(raw % :app [:one "Back"] dissoc :applied-tokens) {:guard [:tokens] :says "its component has it"}))
     (g "link" c #(raw % :app :photo assoc :interactions []) {:guard [:links]})
     (g "order" c #(w/move % :app :mine 0 :words) {:guard [:order]})
     (g "no-size" c #(raw % :app :photo box {:width 0.01}) {:guard [:sizes] :says "is left without size: 0x100"})
     (g "no-size-in-a-copy" c #(raw % :app [:one "Back"] box {:height 0}) {:guard [:sizes :sizes]})
     (g "drawing-out-of-scale" (stretched) #(raw % :app [:one "Photo"] box {:width 120}) {:guard [:sizes :sizes] :says "does not go with the size of its frame: 120x100 at 500,0, it should be 200x100 at 500,0"})
     (g "size-of-its-own" (w/put c :app [:one "Back"] {:opacity 0.9}) #(raw % :app [:one "Back"] box {:width 90}) {:guard [:sizes] :says "a size of its own goes away, and its component did not change: 180x40 -> 90x40"})
     (g "size-that-its-component-changed" c #(-> % (raw :kit :back box {:width 90}) (raw :app [:one "Back"] box {:width 90})) {:guard []})
     (g "out-of-its-board" c #(raw % :app [:one "Back"] by {:x 150}) {:guard [:outside] :says "comes out of Card"})
     (g "the-same-file" c identity {:guard [] :verify []})]))

(defn- of-the-copies []
  (let [c (cards) n (swapped) s (stretched)
        row (-> (w/world :app :kit) (w/draw :kit [:frame :row (merge nested/flex {:name "Row" :x 0 :y 0 :width 200 :height 40}) [:rect :cell {:name "Cell" :x 4 :y 4 :width 30 :height 30}] [:rect :cell2 {:name "Cell 2" :x 42 :y 4 :width 30 :height 30}]])
                (w/component :kit :Row :row) (w/copy :app :kit :Row :one :x 500 :y 0))
        v   (fn [name world f must & more] [(str "copy-" name) (apply input world (f world) more) must])
        put (fn [name world ref m must] (v name world #(raw % :app ref merge m) must))]
    (into
     [(v "layer-of-nothing" c #(raw % :app [:one "Back"] assoc :shape-ref (uuid/next)) {:finds :lost :says "its component has no such layer"})
      (v "layers" c #(-> % (w/delete :app [:two "Back"]) (raw :app :one update :shapes pop)) {:finds :layers :says "2 layers, its component has 3"})
      (v "order" c #(raw % :app :one update :shapes (fn [l] (vec (reverse l)))) {:finds :order})
      (v "width" row #(raw % :app [:one "Cell"] box {:width 60}) {:verify [:width] :says "width is 60, its component says 30"})
      (v "height" c #(raw % :app :one box {:height 60}) {:finds :height})
      (v "drawing" c #(raw % :app [:one "Arrow"] update :content path/move-content (gpt/point 7 -3)) {:verify [:drawing] :says "its drawing is painted 7, -3 away from its box"})
      (v "scale" s #(raw % :app [:one "Photo"] box {:width 120}) {:finds :scale})
      (v "swapped-margin" n #(raw % :app :star2 merge {:layout-item-margin {:m1 7}}) {:verify [:layout-item-margin]})
      (v "swapped-fill" n #(raw % :app :star2 merge {:fills (b/fill "#123123")}) {:verify [:fill]})
      (v "value-of-a-token" c #(raw % :app :photo merge {:applied-tokens {:r1 "radius.s"} :r1 9}) {:verify [:r1] :says "r1 is 9, its token radius.s is 6"} :tokens {"radius.s" {:type :border-radius :resolved-value 6}})
      (v "line-of-a-token" c #(raw % :app :photo merge {:applied-tokens {:stroke-color "color.brand"} :strokes (b/stroke "#000000" 1)}) {:verify [:stroke-color]} :tokens {"color.brand" {:type :color :resolved-value "#336699"}})
      (v "thickness-of-a-token" c #(raw % :app :photo merge {:applied-tokens {:stroke-width "line.s"} :strokes (b/stroke "#000000" 1)}) {:verify [:stroke-width]} :tokens {"line.s" {:type :stroke-width :resolved-value 2}})
      (v "shadow-of-a-token" c #(raw % :app :photo merge {:applied-tokens {:shadow "shadow.card"} :shadow []}) {:verify [:shadow]} :tokens {"shadow.card" {:type :shadow :resolved-value [{:offset-x 0 :offset-y 4 :blur 8 :spread 0 :color "#000000"}]}})
      (v "not-in-its-changes" c #(raw % :app :photo assoc :opacity 0.3) {:odd true})]
     (concat
      (for [[attr m] {:layout {:layout :flex} :layout-gap {:layout-gap {:row-gap 1}} :layout-padding {:layout-padding {:p1 3}} :fill {:fills (b/fill "#123123")} :stroke {:strokes (b/stroke "#123123" 2)} :opacity {:opacity 0.3} :layout-align-items {:layout-align-items :center}
                      :shadow {:shadow [{:id (uuid/next) :style :drop-shadow :offset-x 0 :offset-y 1 :blur 1 :spread 0 :color {:color "#000000" :opacity 1}}]} :blur {:blur {:id (uuid/next) :type :layer-blur :value 2}} :r1 {:r1 5} :height-mode {:layout-item-v-sizing :auto} :token-fill {:applied-tokens {:fill "color.brand"}}}]
        (put (str "attribute-" (name attr)) c :one m {:verify [attr]}))
      (for [[attr m] {:layout-item-margin {:layout-item-margin {:m1 5}} :layout-item-align-self {:layout-item-align-self :end} :layout-item-absolute {:layout-item-absolute true} :layout-item-min-w {:layout-item-min-w 5} :width-mode {:layout-item-h-sizing :fill} :rotation {:rotation 30} :type {:type :circle}}]
        (put (str "piece-" (name attr)) c [:one "Back"] m {:verify [attr]}))
      [(put "text-grow" c [:one "Title"] {:grow-type :auto-width} {:verify [:grow]})
       (v "text-style" c #(w/style % :app [:one "Title"] {:font-size "31"}) {:verify [:text-style] :says "text-style is \"another (font-size)\""})]))))

(defn cases []
  (ids/fixed! "00000000-0000-8000-8000-" 1577836800000)
  (for [[name input must] (concat (of-the-guard) (of-the-copies)) shared? [false true]] {:name (str "broken/" name (when-not shared? "-read-apart")) :input (assoc input :shared? shared?) :must (when shared? must)}))
