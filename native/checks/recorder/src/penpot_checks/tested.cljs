;; The tests of the program about these checks (test/unit), each thing that they look at as a case: [name input must].
(ns penpot-checks.tested
  (:require
   [app.common.test-helpers.compositions :as tho]
   [app.common.test-helpers.files :as thf]
   [app.common.test-helpers.ids-map :as thi]
   [app.common.types.shape :as cts]
   [app.common.uuid :as uuid]
   [penpot-cli.example :refer [after file id layer page-id set-of]]))

(defn- of [f data & {:as more}] (merge {:file (assoc f :data data) :before (:data f) :libs {} :was {} :asked {} :allow #{} :tokens {} :rules {} :declared {}} more))
(defn- gone [f label] {:type :del-obj :id (id label) :page-id (page-id f)})

(defn- asked-for []
  (let [f (file)]
    [["hidden" (of f (after f (set-of f :one {:hidden true}))) {:guard [:hidden]}]
     ["name" (of f (after f (set-of f :one {:name "Other"}))) {:guard [:names]}]
     ["layer" (of f (after f (gone f :one))) {:guard [:layers]}]
     ["hidden-asked" (of f (after f (set-of f :one {:hidden true})) :asked {(id :one) #{:hidden}}) {:guard []}]
     ["nothing-lost" (of f (after f (set-of f :one {:opacity 0.5}))) {:guard []}]]))

(defn- narrow []
  (let [f (file) f (assoc f :data (after f (set-of f :first {:name "Old banner"}))) data (after f (gone f :first))]
    [["narrow-right" (of f data :allow #{(keyword "layers:Old banner")}) {:guard [:layers :layers]}]
     ["narrow-wrong" (of f data :allow #{(keyword "layers:New banner")}) {:guard [:layers :layers]}]]))

(defn- hidden-piece []
  (thi/reset-idmap!)
  (let [f     (-> (thf/sample-file :file) (tho/add-nested-component-with-copy :icon :icon-main :icon-child :chip :chip-main :place :copy))
        f     (assoc f :data (after f (set-of f :place {:hidden true})))
        piece (first (:shapes (layer (:data f) f :copy)))]
    [(update-in f [:data :pages-index (page-id f) :objects piece] assoc :hidden true :shape-ref (id :icon-main) :touched #{(keyword (str "swap-slot-" (id :place)))}) piece]))

(defn- swapped []
  (let [[f piece] (hidden-piece) at (fn [label] [:pages-index (page-id f) :objects label])
        shown  (update-in (:data f) (at piece) dissoc :hidden) with-place (after (assoc f :data shown) (set-of f :place {:hidden false}))
        copy   (fn [m] (of f (update-in (:data f) (at (id :copy)) merge m)))
        tokens (fn [data m] (update-in data (at piece) assoc :applied-tokens m))]
    [["piece-shown" (of f shown) {:guard [:hidden] :places 1}]
     ["piece-shown-asked" (of f shown :asked {piece #{:hidden}}) {:guard [] :places 1}]
     ["piece-shown-with-its-place" (of f with-place :asked {(id :place) #{:hidden}}) {:guard []}]
     ["copy-hidden-by-hand" (copy {:hidden true :touched #{:visibility-group}}) {:guard [:hidden]}]
     ["copy-hidden" (copy {:hidden true}) {:guard []}]
     ["copy-named-by-hand" (copy {:name "Other" :touched #{:name-group}}) {:guard [:names]}]
     ["copy-named" (copy {:name "Other"}) {:guard []}]
     ["in-its-place" (of f (:data f)) {:guard [] :places 0}]
     ["place-token" (assoc (of f (tokens (:data f) {})) :before (tokens (:data f) {:m1 "space.xs" :fill "color.text"})) {:places 1}]]))

(defn- shadow [value] [{:id (uuid/next) :style :drop-shadow :offset-x 0 :offset-y 4 :blur 8 :spread 0 :hidden false :color {:color value :opacity 1}}])
(defn- verified []
  (let [f (file) both (fn [a b] (of f (after f (set-of f :main {:shadow (shadow a)}) (set-of f :copy {:shadow (shadow b)}))))
        red (after f (set-of f :one {:fills [{:fill-color "#ff0000" :fill-opacity 1}] :applied-tokens {:fill "color.brand"}})) brand (fn [value] (of f red :tokens {"color.brand" {:type :color :resolved-value value}}))
        words {:type "root" :children [{:type "paragraph-set" :children [{:type "paragraph" :children [{:text "Pay now" :font-id "gfont-a" :font-family "A" :font-size "14"}]}]}]}
        month (after f (set-of f :main {:applied-tokens {:r1 "month.may"}}) (set-of f :copy {:applied-tokens {:r1 "month.june"}}))]
    [["shadow-same" (both "#000000" "#000000") {:verify []}]
     ["shadow-other-colour" (both "#000000" "#ff0000") {:verify [:shadow]}]
     ["colour-of-its-token" (brand "#ff0000") {:verify []}]
     ["colour-not-of-its-token" (brand "#2255cc") {:verify [:fill]}]
     ["letters-without-fonts" (of f (after f (set-of f :one {:type :text :content words :applied-tokens {:typography "text.body"}})) :tokens {"text.body" {:type :typography :resolved-value {:font-family ["A"] :font-size 16}}}) {:verify []}]
     ["family-none" (of f month) {:verify [:token-r1]}]
     ["family" (of f month :rules {:families ["(may|june)$"]}) {:verify []}]]))

(defn- box [x y width height] {:x x :y y :width width :height height})
(defn- piece-of-a-frame
  "A component of 200 with a drawing at 20 of its corner, and a copy of 220 of it, whose board and piece move as said. As the test of own_places."
  [constraint from to more]
  (thi/reset-idmap!)
  (let [both {:constraints-h constraint :constraints-v constraint}
        f    (-> (thf/sample-file :file) (tho/add-simple-component-with-copy :component :main :main-child :copy))
        at   (fn [data id m] (update-in data [:pages-index (page-id f) :objects id] #(cts/setup-shape (-> (merge % m) (dissoc :selrect :points)))))
        kid  (first (:shapes (layer (:data f) f :copy)))
        main (-> (:data f) (at (id :main) (box 1000 0 200 200)) (at (id :main-child) (merge both (box 1020 20 160 160))))
        put  (fn [[top y]] (-> main (at (id :copy) (box 0 top 220 220)) (at kid (merge both more (box 30 y 160 160)))))]
    (assoc (of f (put to)) :before (put from))))
(defn- places []
  (let [touched {:touched #{:geometry-group}}]
    (for [[name constraint from to more n] [["centre" :center [200 230] [140 100] {} 1] ["first-corner" :left [200 220] [140 100] {} 1] ["last-corner" :right [200 240] [140 100] {} 1]
                                            ["went-with-it" :center [200 230] [140 170] {} 0] ["nothing-moved" :center [200 230] [200 230] {} 0] ["scale" :scale [200 230] [140 100] {} 0]
                                            ["own-kept" :center [200 251] [140 251] touched 1]]]
      [(str "place-" name) (piece-of-a-frame constraint from to more) {:moved n}])))

(defn cases [] (for [[name input must] (concat (asked-for) (narrow) (swapped) (verified) (places)) shared? [false true]]
                 {:name (str "tested/" name (when shared? "-shared")) :input (assoc input :shared? shared?) :must (when-not shared? must)}))
