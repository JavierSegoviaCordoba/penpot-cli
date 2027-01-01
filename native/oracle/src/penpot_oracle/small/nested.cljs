;; Components inside of others, pieces that were swapped for another component, and variants.
(ns penpot-oracle.small.nested
  (:require
   [penpot-oracle.small.base :as b]
   [penpot-oracle.small.layers :as layers]
   [penpot-oracle.world :as w]))

(def flex {:layout :flex :layout-flex-dir :row :layout-gap {:row-gap 4 :column-gap 8} :layout-gap-type :multiple :layout-wrap-type :nowrap :layout-padding {:p1 4 :p2 4 :p3 4 :p4 4}
           :layout-padding-type :simple :layout-justify-content :start :layout-align-items :start :layout-align-content :stretch})
(def track {:type :flex :value 1})
(def grid {:layout :grid :layout-grid-dir :row :layout-gap {:row-gap 4 :column-gap 8} :layout-gap-type :multiple :layout-padding {:p1 4 :p2 4 :p3 4 :p4 4} :layout-padding-type :simple
           :layout-align-items :start :layout-justify-items :start :layout-align-content :stretch :layout-justify-content :stretch :layout-grid-columns [track track] :layout-grid-rows [track track] :layout-grid-cells {}})

(defn- swapped "The badge of the copy is a star now." [attrs] (-> (b/nested attrs) (w/swap :app [:one "Badge"] :kit :Star :mine)))
(defn- swapped-and [attrs f] #(f (swapped attrs)))
(defn- moves [w] (-> w (w/place :kit :inner -30 11) (w/put :kit :centre {:opacity 0.5})))
(defn- resizes [w] (w/size w :kit :panel 420 180))
(defn- cells [w] (w/settle w :kit :panel))

(defn- three-levels "A page with a panel, that has a badge." []
  (-> (b/nested {})
      (w/draw :kit [:frame :sheet {:name "Sheet" :x 0 :y 600 :width 500 :height 400}])
      (w/copy :kit :kit :Panel :middle :parent :sheet :x 20 :y 20)
      (w/component :kit :Sheet :sheet)
      (w/copy :app :kit :Sheet :big :x 0 :y 1000)))

(defn- variants "A button with two variants, and a copy of each one." []
  (-> (w/world :app :kit)
      (w/draw :kit [:frame :button {:name "Button" :x 0 :y 0 :width 300 :height 200 :is-variant-container true}
                    [:frame :small {:name "Button" :x 10 :y 10 :width 80 :height 30 :fills (b/fill "#dddddd")} [:text :small-text {:name "Label" :x 5 :y 5 :width 50 :height 16 :words "Save"}]]
                    [:frame :large {:name "Button" :x 10 :y 80 :width 160 :height 50 :fills (b/fill "#bbbbbb")} [:text :large-text {:name "Label" :x 9 :y 9 :width 90 :height 24 :words "Save"}]]])
      (w/variant :kit :button :Small :small "Small") (w/variant :kit :button :Large :large "Large")
      (w/copy :app :kit :Small :a :x 500 :y 0) (w/copy :app :kit :Large :b :x 500 :y 200)))

(def cases
  [["nested-inner-changes" "only the component inside changes: the panel keeps what its own copy says" #(-> (b/nested {}) (w/put :kit :dot {:fills (b/fill "#0000ff")}))]
   ["nested-near-changes" "the copy inside of the main of the panel changes" #(-> (b/nested {}) (w/put :kit [:inner "Dot"] {:fills (b/fill "#0000ff")}))]
   ["nested-three-levels" "a badge in a panel in a sheet, and something changes in each" #(-> (three-levels) (w/put :kit :dot {:opacity 0.3}) (w/put :kit :bar {:opacity 0.4}) (w/put :kit :sheet {:opacity 0.5}) (w/put :kit [:middle "Badge" "Dot"] {:opacity 0.6}))]
   ["nested-layer-added" "the component inside has one more layer, and the copy in the panel has it too"
    #(-> (three-levels) (w/draw :kit :badge nil layers/more) (w/sync :kit :kit) (w/put :app [:big "Panel" "Bar"] {:opacity 0.2}))]
   ["nested-added" "the main has one more component inside" #(-> (b/nested {}) (w/copy :kit :kit :Star :extra :parent :panel :x 50 :y 50))]
   ["nested-removed" "the main does not have the component inside any more" #(-> (b/nested {}) (w/delete :kit :inner))]
   ["nested-detached-in-the-main" "the piece of the main is not a copy any more" #(-> (b/nested {}) (w/detach :kit :inner))]
   ["swapped-in-the-main" "the main has another component in the place of the badge" #(-> (b/nested {}) (w/swap :kit :inner :kit :Star :inner2))]
   ["swapped-in-the-main-and-touched" "the same, and the badge of the copy was touched" #(-> (b/nested {}) (w/put :app [:one "Badge" "Dot"] {:fills (b/fill "#123123")}) (w/swap :kit :inner :kit :Star :inner2))]
   ["swapped-nothing-changes" "a swapped piece, and nothing else" (swapped-and {} identity)]
   ["swapped-place-moves" "the place of a swapped piece moves, and its component changes" (swapped-and {} moves)]
   ["swapped-parent-resizes" "the board of a swapped piece has another size" (swapped-and {} resizes)]
   ["swapped-parent-resizes-flex" "the same, and the board has flex" (swapped-and flex resizes)]
   ["swapped-parent-resizes-grid" "the same, and the board has a grid" #(-> (b/nested grid) cells (w/swap :app [:one "Badge"] :kit :Star :mine) (w/size :kit :panel 420 180))]
   ["swapped-moved-by-hand" "the swapped piece was also moved by hand" (swapped-and {} #(-> % (w/place :app :mine 6 7) moves resizes))]
   ["swapped-parent-resized-by-hand" "the board where it is was resized by hand" (swapped-and {} #(-> % (w/size :app :one 350 120) moves resizes))]
   ["swapped-with-constraints" "the swapped piece follows the right and the bottom side" #(-> (b/nested {}) (w/put :kit :inner {:constraints-h :right :constraints-v :bottom}) (w/swap :app [:one "Badge"] :kit :Star :mine) resizes)]
   ["swapped-and-reordered" "the order changes around a swapped piece" (swapped-and {} #(-> % (w/move :kit :panel 0 :inner) (w/draw :kit :panel 1 layers/more)))]
   ["swapped-and-place-removed" "the main does not have that place any more" (swapped-and {} #(w/delete % :kit :inner))]
   ["swapped-touched" "the swapped piece was touched, and its component changes" (swapped-and {} #(-> % (w/put :app [:mine "Centre"] {:fills (b/fill "#101010")}) (w/put :kit :centre {:fills (b/fill "#202020") :opacity 0.7})))]
   ["swapped-both" "swapped in the copy and then in the main" (swapped-and {} #(w/swap % :kit :inner :kit :Star :inner2))]
   ["swapped-in-three-levels" "a swap deep inside" #(-> (three-levels) (w/swap :app [:big "Panel" "Badge"] :kit :Star :mine) (w/place :kit [:middle "Badge"] 5 5) (w/put :kit :centre {:opacity 0.5}))]
   ["variants" "each copy follows its variant" #(-> (variants) (w/words :kit :small-text "Send") (w/put :kit :large {:fills (b/fill "#999999")}))]
   ["variant-changed" "the copy goes from a variant to another with its own words, and then the main changes" #(-> (variants) (w/words :app [:a "Label"] "My words") (w/swap :app :a :kit :Large :c :keep? true) (w/style :kit :large-text {:font-size "22"}) (w/size :kit :large 200 60))]
   ["two-libraries" "the component inside is of another library, and the one of the panel is updated"
    #(-> (w/world :app :kit :icons) (w/draw :icons b/badge) (w/component :icons :Badge :badge)
         (w/draw :kit [:frame :panel {:name "Panel" :x 0 :y 0 :width 300 :height 100}]) (w/copy :kit :icons :Badge :inner :parent :panel :x 9 :y 9) (w/component :kit :Panel :panel)
         (w/copy :app :kit :Panel :one :x 5 :y 5) (w/copy :app :icons :Badge :two :x 800 :y 5) (w/put :icons :dot {:opacity 0.1}) (w/put :kit [:inner "Dot"] {:opacity 0.2}))]])
