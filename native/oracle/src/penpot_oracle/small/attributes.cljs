;; An attribute of a main changes, or of a copy.
(ns penpot-oracle.small.attributes
  (:require
   [app.common.types.shape.layout]
   [app.common.uuid :as uuid]
   [penpot-oracle.small.base :as b]
   [penpot-oracle.world :as w]))

(def shadow [{:id (uuid/custom 77) :style :drop-shadow :offset-x 2 :offset-y 4 :blur 6 :spread 0 :hidden false :color {:color "#000000" :opacity 0.3}}])

(def cases
  [["nothing-changed" "the library is as the copies have it" #(b/with-copies)]
   ["fill" "a colour of a layer of the main" #(-> (b/with-copies) (w/put :kit :back {:fills (b/fill "#884422" 0.5)}))]
   ["fill-of-the-root" "a colour of the board of the main" #(-> (b/with-copies) (w/put :kit :card {:fills (b/fill "#fafafa")}))]
   ["fills-several" "two colours, a gradient and none" #(-> (b/with-copies)
                                                            (w/put :kit :back {:fills [{:fill-opacity 1 :fill-color-gradient {:type :linear :start-x 0.5 :start-y 0 :end-x 0.5 :end-y 1 :width 1
                                                                                                                               :stops [{:color "#ff0000" :opacity 1 :offset 0} {:color "#0000ff" :opacity 0.25 :offset 1}]}}
                                                                                       {:fill-color "#abcdef" :fill-opacity 1}]})
                                                            (w/put :kit :card {:fills []}))]
   ["strokes-shadow-blur" "lines, shadows and a blur are put, and lines changed" #(-> (b/with-copies)
                                                                                      (w/put :kit :back {:strokes (b/stroke "#00ff00" 2) :shadow shadow :blur {:id (uuid/custom 78) :type :layer-blur :value 4 :hidden false}})
                                                                                      (w/put :kit :arrow {:strokes (b/stroke "#0000ff" 1.5)}))]
   ["attribute-taken-away" "an attribute that the main does not have any more" #(-> (b/kit) (w/put :kit :back {:shadow shadow :r1 4 :r2 4 :r3 4 :r4 4 :opacity 0.5 :blend-mode :multiply})
                                                                                    (w/copy :app :kit :Card :one :x 50 :y 60) (w/put :kit :back {:shadow nil :r1 0 :opacity nil :blend-mode nil}))]
   ["name-hidden-blocked" "the name, whether it is seen and whether it is locked" #(-> (b/with-copies) (w/put :kit :back {:name "Cover" :hidden true}) (w/put :kit :title {:blocked true}) (w/rename :kit :Card :card "Big card"))]
   ["export-and-grids" "exports, ruler grids and what scrolls" #(-> (b/with-copies) (w/put :kit :card {:exports [{:type :png :scale 2 :suffix "@2x"}] :show-content true :hide-fill-on-export true}) (w/put :kit :back {:constraints-h :leftright :constraints-v :bottom :fixed-scroll true}))]
   ["moved-inside" "a layer goes to another place of the main" #(-> (b/with-copies) (w/place :kit :back 5 30))]
   ["moved-main" "the whole main goes to another place: the copies do not" #(-> (b/with-copies) (w/place :kit :card 700 -45.5))]
   ["resized-main" "another size of the main; what it has follows by its constraints" #(-> (b/with-copies) (w/put :kit :back {:constraints-h :leftright :constraints-v :scale}) (w/size :kit :card 260 150))]
   ["resized-by-fractions" "sizes and places that are not whole" #(-> (b/with-copies) (w/size :kit :back 133.333333 17.1) (w/place :kit :title 0.1 0.7))]
   ["rotated-layer" "a layer of the main is turned" #(-> (b/with-copies) (w/turn :kit :back 30))]
   ["rotated-copy" "the copy was turned, and the main changes inside" #(-> (b/with-copies) (w/turn :app :one 45) (w/place :kit :back 5 5) (w/put :kit :title {:opacity 0.5}))]
   ["rotated-main" "the whole main is turned" #(-> (b/with-copies) (w/turn :kit :card 90))]
   ["path" "the lines of a path" #(-> (b/with-copies) (w/size :kit :arrow 32 20) (w/put :kit :arrow {:fills (b/fill "#ff8800")}))]
   ["plugin-data" "what a plugin keeps in the main does not go to the copies, and the one of the copies stays"
    #(-> (b/with-copies) (w/put :app [:one "Back"] {:plugin-data {:example {"note" "of the copy"}}}) (w/put :kit :back {:plugin-data {:example {"note" "of the main"}} :opacity 0.9}))]
   ["interactions" "a click of the main does not go to the copies"
    #(-> (b/with-copies) (w/put :kit :back {:interactions [{:event-type :click :action-type :open-url :url "https://example.com"}] :opacity 0.9}))]])
