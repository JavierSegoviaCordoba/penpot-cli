;; Flex, grids, groups, masks and booleans.
(ns penpot-oracle.small.boards
  (:require
   [penpot-oracle.small.base :as b]
   [penpot-oracle.small.layers :as layers]
   [penpot-oracle.small.nested :as nested]
   [penpot-oracle.world :as w]))

(defn- board [attrs]
  (-> (w/world :app :kit)
      (w/draw :kit [:frame :card (merge {:name "Card" :x 0 :y 0 :width 200 :height 120} attrs)
                    [:rect :a {:name "A" :x 4 :y 4 :width 40 :height 20}] [:rect :b {:name "B" :x 52 :y 4 :width 40 :height 20}] [:text :c {:name "C" :x 100 :y 4 :width 50 :height 20 :words "Hello"}]])))
(defn- copied [w] (-> w (w/component :kit :Card :card) (w/copy :app :kit :Card :one :x 400 :y 50)))
(defn- flex [] (copied (board nested/flex)))
(defn- grid [] (copied (w/settle (board nested/grid) :kit :card)))
(defn- grouped "A main with a group of two layers. `attrs`: of the group." [type attrs]
  (-> (w/world :app :kit)
      (w/draw :kit [:frame :card {:name "Card" :x 0 :y 0 :width 200 :height 120}
                    [type :group (merge {:name "Group" :x 10 :y 10 :width 80 :height 40} attrs) [:rect :a {:name "A" :x 0 :y 0 :width 50 :height 40}] [:circle :b {:name "B" :x 30 :y 10 :width 50 :height 30}]]])
      (w/settle :kit :group) copied))
(defn- copy-in "A copy inside of a group, or of a boolean, of the page." [type attrs]
  (-> (b/kit) (w/draw :app [type :group (merge {:name "Group" :x 10 :y 10 :width 80 :height 40} attrs) [:rect :a {:name "A" :x 0 :y 0 :width 50 :height 40}]])
      (w/copy :app :kit :Card :one :parent :group :x 20 :y 20) (w/settle :app :group)))

(def union {:bool-type :union})
(def cases
  [["flex-attributes" "gaps, paddings and the direction of a flex" #(-> (flex) (w/put :kit :card {:layout-flex-dir :column :layout-gap {:row-gap 10 :column-gap 8} :layout-padding {:p1 9 :p2 9 :p3 9 :p4 9} :layout-align-items :center}))]
   ["flex-child" "how a layer fills its board" #(-> (flex) (w/put :kit :a {:layout-item-h-sizing :fill :layout-item-margin {:m1 1 :m2 2 :m3 3 :m4 4} :layout-item-margin-type :multiple :layout-item-max-w 90}) (w/put :kit :b {:layout-item-absolute true :layout-item-z-index 2}))]
   ["flex-child-touched" "the copy says how its layer fills" #(-> (flex) (w/put :app [:one "A"] {:layout-item-h-sizing :fix :layout-item-align-self :end}) (w/put :kit :a {:layout-item-h-sizing :fill :layout-item-align-self :center}) (w/put :kit :b {:layout-item-v-sizing :fill}))]
   ["flex-layers" "a flex with one more layer and another order" #(-> (flex) (w/draw :kit :card 1 layers/more) (w/move :kit :card 0 :c))]
   ["flex-is-not-any-more" "a board stops having flex" #(-> (flex) (w/put :kit :card (update-vals nested/flex (constantly nil))))]
   ["grid-attributes" "columns, rows and gaps of a grid" #(-> (grid) (w/put :kit :card {:layout-gap {:row-gap 1 :column-gap 2} :layout-grid-columns [{:type :fixed :value 50} nested/track nested/track]}) (w/settle :kit :card))]
   ["grid-layers" "a grid with one more layer and one less" #(-> (grid) (w/draw :kit :card 1 layers/more) (w/delete :kit :b) (w/settle :kit :card))]
   ["grid-order" "the layers of a grid in another order" #(-> (grid) (w/move :kit :card 0 :c))]
   ["grid-added" "a whole grid is added to the main"
    #(-> (b/with-copies) (w/draw :kit :card nil [:frame :cells (merge nested/grid {:name "Cells" :x 5 :y 5 :width 50 :height 50}) [:rect :x {:name "X" :width 9 :height 9}] [:rect :y {:name "Y" :width 9 :height 9}]]) (w/settle :kit :cells))]
   ["grid-touched" "the copy has its columns" #(-> (grid) (w/put :app :one {:layout-grid-columns [{:type :fixed :value 50} nested/track]}) (w/put :kit :card {:layout-grid-columns [nested/track {:type :auto}] :layout-gap {:row-gap 0 :column-gap 0}}))]
   ["group" "a layer of a group of the main moves, and the group with it" #(-> (grouped :group {}) (w/place :kit :b 30 30))]
   ["group-children" "a group of the main with one layer more and one less" #(-> (grouped :group {}) (w/draw :kit :group nil [:rect :more {:name "More" :x 90 :y 50 :width 10 :height 10}]) (w/delete :kit :a) (w/settle :kit :group))]
   ["group-touched" "a layer of the group was moved in the copy" #(-> (grouped :group {}) (w/place :app [:one "Group" "A"] -5 -5) (w/place :kit :b 30 30))]
   ["mask" "a group that is a mask" #(-> (grouped :group {:masked-group true}) (w/size :kit :a 20 20))]
   ["boolean" "a boolean of the main" #(-> (grouped :bool union) (w/place :kit :b 5 5) (w/put :kit :group {:bool-type :difference}))]
   ["copy-in-a-group" "a copy inside of a group: the group is measured again" #(-> (copy-in :group {}) (w/size :kit :card 260 150))]
   ["copy-in-a-boolean" "a copy inside of a boolean" #(-> (copy-in :bool union) (w/size :kit :card 260 150) (w/place :kit :back 3 3))]
   ["several-in-nested-groups" "copies of the same depth, and of others, in groups inside of groups"
    #(-> (copy-in :group {}) (w/draw :app :group nil [:group :inside {:name "Inside" :x 50 :y 90 :width 9 :height 9} [:rect :z {:name "Z" :width 9 :height 9}]])
         (w/copy :app :kit :Card :two :parent :inside :x 20 :y 20) (w/copy :app :kit :Card :three :parent :inside :x 300 :y 20) (w/settle :app :inside :group) (w/size :kit :card 260 150) (w/draw :kit :card nil layers/more))]])
