;; Layers are added to a main, taken away or put in another order; and mains that are not there any more.
(ns penpot-oracle.small.layers
  (:require
   [penpot-oracle.small.base :as b]
   [penpot-oracle.world :as w]))

(def more [:rect :more {:name "More" :x 20 :y 95 :width 30 :height 10 :fills (b/fill "#ffcc00")}])
(def tree [:frame :box {:name "Box" :x 20 :y 80 :width 60 :height 30}
           [:rect :box-a {:name "A" :x 2 :y 2 :width 10 :height 10}]
           [:frame :box-b {:name "B" :x 20 :y 2 :width 30 :height 20} [:text :box-c {:name "C" :x 1 :y 1 :width 20 :height 12 :words "example.com"}]]])

(def cases
  [["added-last" "a layer is added over the others" #(-> (b/with-copies) (w/draw :kit :card nil more))]
   ["added-first" "a layer is added under the others" #(-> (b/with-copies) (w/draw :kit :card 0 more))]
   ["added-tree" "a board with layers inside is added in the middle" #(-> (b/with-copies) (w/draw :kit :card 1 tree))]
   ["added-two" "two layers are added in different places" #(-> (b/with-copies) (w/draw :kit :card 0 more) (w/draw :kit :card 3 tree))]
   ["removed" "a layer is taken away" #(-> (b/with-copies) (w/delete :kit :back))]
   ["removed-tree" "a board with layers inside is taken away" #(-> (b/kit) (w/draw :kit :card 1 tree) (w/copy :app :kit :Card :one :x 9 :y 9) (w/delete :kit :box))]
   ["removed-all" "the main stays empty" #(-> (b/with-copies) (w/delete :kit :back :title :arrow))]
   ["reordered" "the first layer goes to the end" #(-> (b/with-copies) (w/move :kit :card 3 :back))]
   ["reordered-several" "the order is the opposite one" #(-> (b/with-copies) (w/move :kit :card 0 :title) (w/move :kit :card 0 :arrow))]
   ["added-removed-reordered" "all at once" #(-> (b/with-copies) (w/draw :kit :card 1 tree) (w/delete :kit :title) (w/move :kit :card 0 :arrow))]
   ["into-a-board" "a layer goes inside of another board of the main" #(-> (b/kit) (w/draw :kit :card nil tree) (w/copy :app :kit :Card :one :x 9 :y 9) (w/move :kit :box 1 :back))]
   ["out-of-a-board" "a layer comes out of a board of the main" #(-> (b/kit) (w/draw :kit :card nil tree) (w/copy :app :kit :Card :one :x 9 :y 9) (w/move :kit :card 0 :box-a))]
   ["many-layers" "over 8 and 32 layers, where a map changes its order"
    #(let [dots (fn [w] (reduce (fn [w n] (w/draw w :kit :card nil [:rect (keyword (str "dot" n)) {:name (str "Dot " n) :x n :y n :width 5 :height 5}])) w (range 40)))]
       (-> (b/kit) dots (w/copy :app :kit :Card :one :x 9 :y 9) (w/copy :app :kit :Card :two :x 900 :y 9) (w/delete :kit :dot3 :dot20) (w/move :kit :card 30 :dot7) (w/put :kit :dot30 {:opacity 0.1})))]
   ["deleted-component" "the component is deleted: its copies still follow the one that was kept" #(-> (b/with-copies) (w/put :kit :back {:opacity 0.5}) (w/delete :kit :card))]
   ["detached-copy" "a copy that is not one any more" #(-> (b/with-copies) (w/detach :app :one) (w/put :kit :back {:opacity 0.5}))]
   ["several-pages" "copies in three pages" #(-> (b/with-copies) (w/add-page :app :second) (w/copy :app :kit :Card :three :x 1 :y 2) (w/add-page :app :third) (w/copy :app :kit :Card :four :x 3 :y 4)
                                                 (w/put :kit :back {:opacity 0.5}) (w/draw :kit :card 1 more))]
   ["main-in-another-page" "the mains are in two pages of the library" #(-> (b/with-copies) (w/add-page :kit :second) (w/draw :kit b/badge) (w/component :kit :Badge :badge) (w/copy :app :kit :Badge :three :x 7 :y 7)
                                                                            (w/put :kit :dot {:opacity 0.5}) (w/on-page :kit :kit-first) (w/put :kit :back {:opacity 0.5}))]])
