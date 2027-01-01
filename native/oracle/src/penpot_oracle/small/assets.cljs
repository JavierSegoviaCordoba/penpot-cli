;; Colours, typographies and tokens.
(ns penpot-oracle.small.assets
  (:require
   [penpot-oracle.small.base :as b]
   [penpot-oracle.world :as w]))

(defn- with-colours "Fills, lines, shadows and letters that use a colour of the library." []
  (let [w (-> (b/with-copies) (w/asset :kit :color :brand {:name "Brand" :path "" :color "#336699" :opacity 1}) (w/asset :kit :color :other {:name "Other" :path "" :color "#112233" :opacity 0.5})
              (w/draw :app [:rect :box {:name "Box" :x 0 :y 0 :width 50 :height 50}]) (w/draw :app [:text :words {:name "Words" :x 0 :y 100 :width 90 :height 20 :words "Hello"}]))
        id (w/id w :brand) file (w/id w :kit)
        brand (merge (first (b/fill "#336699")) {:fill-color-ref-id id :fill-color-ref-file file})]
    (-> w
        (w/put :app :box {:fills [brand (first (b/fill "#eeeeee"))]
                          :strokes [(merge (first (b/stroke "#336699" 1)) {:stroke-color-ref-id id :stroke-color-ref-file file})]
                          :shadow [{:id (w/id w :one) :style :drop-shadow :offset-x 1 :offset-y 1 :blur 1 :spread 0 :hidden false :color {:color "#336699" :opacity 1 :ref-id id :ref-file file}}]})
        (w/put :app [:one "Back"] {:fills [brand]})
        (w/style :app :words {:fills [brand]}))))

(def letters {:name "Body" :path "" :font-id "sourcesanspro" :font-family "sourcesanspro" :font-variant-id "regular" :font-size "14" :font-weight "400" :font-style "normal" :line-height "1.2" :letter-spacing "0" :text-transform "none"})
(defn- with-letters []
  (let [w   (-> (b/with-copies) (w/asset :kit :typography :body letters) (w/draw :app [:text :words {:name "Words" :x 0 :y 100 :width 90 :height 20 :words "Hello"}]))
        ref {:typography-ref-id (w/id w :body) :typography-ref-file (w/id w :kit)}]
    (-> w (w/style :app :words ref) (w/style :app [:one "Title"] ref) (w/style :kit :title ref))))

(def cases
  [["colour" "a colour of the library changes: fills, lines, shadows and letters, and a copy" #(-> (with-colours) (w/asset :kit :color :brand {:color "#ff0000" :opacity 0.5}))]
   ["colour-deleted" "a colour of the library is not there any more" #(-> (with-colours) (w/forget-asset :kit :color :brand))]
   ["colour-to-gradient" "a colour is a gradient now" #(-> (with-colours) (w/asset :kit :color :brand {:color nil :gradient {:type :linear :start-x 0 :start-y 0 :end-x 1 :end-y 1 :width 1 :stops [{:color "#ff0000" :opacity 1 :offset 0} {:color "#0000ff" :opacity 1 :offset 1}]}}))]
   ["colour-and-component" "a colour and the component of the same layer" #(-> (with-colours) (w/asset :kit :color :brand {:color "#ff0000"}) (w/put :kit :back {:fills (b/fill "#00ff00") :opacity 0.5}))]
   ["typography" "a typography of the library changes" #(-> (with-letters) (w/asset :kit :typography :body {:font-size "18" :font-weight "700"}))]
   ["typography-deleted" "a typography is not there any more" #(-> (with-letters) (w/forget-asset :kit :typography :body))]
   ["only-colours" "only the colours are asked for" {:asset-type :colors} #(-> (with-colours) (w/asset :kit :color :brand {:color "#ff0000"}) (w/put :kit :back {:opacity 0.5}))]
   ["only-one-component" "only one component is asked for" {:asset-type :components :asset :Card}
    #(-> (b/with-copies) (w/draw :kit b/badge) (w/component :kit :Badge :badge) (w/copy :app :kit :Badge :three :x 7 :y 7) (w/put :kit :dot {:opacity 0.5}) (w/put :kit :back {:opacity 0.5}))]
   ["tokens" "the tokens of a main change: one more, another and one less"
    #(-> (b/kit) (w/put :kit :back {:applied-tokens {:r1 "round.small" :r2 "round.small" :fill "colour.brand"}}) (w/copy :app :kit :Card :one :x 9 :y 9)
         (w/put :kit :back {:applied-tokens {:r1 "round.large" :opacity "faint"} :r1 9 :opacity 0.5}))]
   ["tokens-touched" "the copy has tokens of its own"
    #(-> (b/kit) (w/put :kit :back {:applied-tokens {:fill "colour.brand" :r1 "round.small"}}) (w/copy :app :kit :Card :one :x 9 :y 9)
         (w/put :app [:one "Back"] {:applied-tokens {:fill "colour.mine" :r1 "round.small"} :fills (b/fill "#010203")}) (w/put :kit :back {:applied-tokens {:fill "colour.other" :r1 "round.large"}}))]
   ["own-file" "a file takes the components of itself" {:library :app}
    #(-> (w/world :app) (w/draw :app b/card) (w/component :app :Card :card) (w/copy :app :app :Card :one :x 500 :y 0) (w/put :app :back {:opacity 0.5}) (w/draw :app :card 0 [:rect :more {:name "More" :x 1 :y 1 :width 5 :height 5}]))]])
