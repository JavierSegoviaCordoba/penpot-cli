;; Small invented files whose layers have tokens that are not worked out yet.
(ns penpot-tokens-recorder.cases
  (:require
   [app.common.types.tokens-lib :as ctob]
   [app.common.types.tokens-status :as ctos]
   [app.common.uuid :as uuid]
   [penpot-oracle.small.base :as base]
   [penpot-oracle.world :as w]
   [penpot-tokens-recorder.made :refer [file lib-of rect sides]]
   [penpot-tokens-recorder.moving :as moving]
   [penpot-tokens-recorder.old :as old]))

(def families #{"Inter" "Manrope" "Roboto" "Space Grotesk" "sourcesanspro"})

(defn- radius []
  (file [["small" :border-radius "4"] ["big" :border-radius "{small} * 3"] ["less" :border-radius "-4"] ["lost" :border-radius "{x}"]]
        (rect :all 0 {:r1 "small" :r2 "small" :r3 "small" :r4 "small"})
        (rect :some 100 {:r1 "big" :r3 "small"})
        (rect :same 200 {:r1 "small"} :r1 4)
        (rect :minus 300 {:r2 "less"} :r2 9)
        (rect :lost 400 {:r1 "lost"} :r1 7)
        (rect :gone 500 {:r1 "not.a.token"} :r1 7)
        [:frame :board {:x 0 :y 200 :width 100 :height 100 :applied-tokens {:r1 "big" :r2 "big" :r3 "big" :r4 "big"}}
         [:circle :inside {:x 10 :y 10 :width 20 :height 20 :applied-tokens {:r1 "small"}}]]))

(defn- colours []
  (file [["brand" :color "#336699"] ["clear" :color "rgba({brand}, 0.5)"] ["lost" :color "{x}"]]
        (rect :fill 0 {:fill "brand"})
        (rect :clear 100 {:fill "clear"})
        (rect :none 200 {:fill "brand"} :fills [])
        (rect :two 300 {:fill "brand"} :fills [{:fill-color "#111111" :fill-opacity 1} {:fill-color "#222222" :fill-opacity 0.3}])
        (rect :same 400 {:fill "brand"} :fills (base/fill "#336699"))
        (rect :stroke 500 {:stroke-color "clear"} :strokes (base/stroke "#000000" 2))
        (rect :no-stroke 600 {:stroke-color "brand"})
        (rect :both 700 {:fill "brand" :stroke-color "brand"} :strokes (base/stroke "#000000" 2))
        (rect :lost 800 {:fill "lost"})
        [:text :words {:x 0 :y 100 :width 100 :height 20 :words "John Doe" :grow-type :fixed :applied-tokens {:fill "clear"}}]
        [:text :several {:x 0 :y 200 :width 100 :height 40 :words [["John" {:fills (base/fill "#ff0000")}] ["Doe" {:font-size "20"}]] :grow-type :fixed :applied-tokens {:fill "brand"}}]))

(defn- numbers []
  (file [["half" :opacity "50%"] ["thick" :stroke-width "3"] ["lost" :opacity "{x}"]]
        (rect :opacity 0 {:opacity "half"})
        (rect :same 100 {:opacity "half"} :opacity 0.5)
        (rect :stroke 200 (sides "thick") :strokes (base/stroke "#000000" 1))
        (rect :no-stroke 300 (sides "thick"))
        (rect :side 400 {:stroke-width-top "thick"} :strokes (base/stroke "#000000" 1))
        (rect :two-strokes 500 (sides "thick") :strokes (into (base/stroke "#000000" 1) (base/stroke "#ffffff" 2)))
        (rect :lost 600 {:opacity "lost"} :opacity 0.7)))

(defn- shadows []
  (file [["soft" :shadow [{:offset-x "1" :offset-y "2" :blur "8" :spread "0" :color "#00000040" :inset false}]]
         ["two" :shadow [{:offset-x "0" :offset-y "-1" :blur "4px" :spread "1" :color "red" :inset true} {:offset-x "2" :offset-y "2" :blur "2" :spread "-1" :color "#123456" :inset false}]]]
        (rect :soft 0 {:shadow "soft"})
        (rect :two 100 {:shadow "two"})))

(defn- texts []
  (let [text (fn [label y applied & {:as more}] [:text label (merge {:x 0 :y y :width 200 :height 20 :words "Hello John Doe" :grow-type :fixed :applied-tokens applied} more)])]
    (file [["size" :font-size "20"] ["height" :number "1.5"] ["space" :letter-spacing "0.5"] ["upper" :text-case "uppercase"] ["line" :text-decoration "strike-through"] ["family" :font-family ["Roboto"]]
           ["no.family" :font-family ["Nothing Sans"]] ["weight" :font-weight "700"] ["italic" :font-weight "400 italic"]
           ["title" :typography {:font-family ["Roboto"] :font-size "24" :font-weight "bold" :line-height "1.2" :letter-spacing "1" :text-case "none" :text-decoration "underline"}]
           ["part" :typography {:font-size "{size}" :font-weight "500"}]]
          (text :size 0 {:font-size "size"})
          (text :height 50 {:line-height "height"})
          (text :space 100 {:letter-spacing "space"})
          (text :upper 150 {:text-case "upper"})
          (text :line 200 {:text-decoration "line"})
          (text :family 250 {:font-family "family"})
          (text :no-family 300 {:font-family "no.family"})
          (text :weight 350 {:font-weight "weight"})
          (text :italic 400 {:font-weight "italic"})
          (text :title 450 {:typography "title"})
          (text :part 500 {:typography "part" :font-family "family"})
          (text :all 550 {:font-size "size" :line-height "height" :letter-spacing "space" :text-case "upper" :font-family "family" :font-weight "weight"})
          (text :several 600 {:font-size "size" :fill "x"} :words [["John" {:font-size "11"}] ["Doe" {:font-weight "700"}]]))))

(defn- layouts []
  (let [flex {:layout :flex :layout-flex-dir :row :layout-gap-type :multiple :layout-gap {:row-gap 0 :column-gap 0} :layout-align-items :start :layout-justify-content :start
              :layout-align-content :stretch :layout-wrap-type :nowrap :layout-padding-type :simple :layout-padding {:p1 1 :p2 1 :p3 1 :p4 1}}
        board (fn [label y more & children] (into [:frame label (merge {:x 0 :y y :width 300 :height 100} flex more)] children))]
    (file [["s" :spacing "8"] ["m" :spacing "16"] ["less" :spacing "-4"] ["w" :sizing "40"]]
          (board :padding 0 {:applied-tokens {:p1 "s" :p2 "m" :p3 "s" :p4 "m"}})
          (board :same 200 {:applied-tokens {:p1 "s" :p2 "s" :p3 "s" :p4 "s" :row-gap "s" :column-gap "s"}})
          (board :gap 400 {:applied-tokens {:column-gap "m"}} [:rect :margin {:x 1 :y 1 :width 20 :height 20 :applied-tokens {:m1 "s" :m2 "m"}}])
          (board :minus 600 {:applied-tokens {:p1 "less"}} [:rect :minus-margin {:x 1 :y 1 :width 20 :height 20 :applied-tokens {:m1 "less"}}])
          (board :limits 800 {} [:rect :min {:x 1 :y 1 :width 20 :height 20 :applied-tokens {:layout-item-min-w "w" :layout-item-max-h "m"}}])
          [:frame :no-layout {:x 400 :y 0 :width 100 :height 100 :applied-tokens {:p1 "s" :column-gap "s"}} [:rect :loose {:x 1 :y 1 :width 20 :height 20 :applied-tokens {:m1 "s"}}]])))

(defn- mixed "Several kinds of attributes with the same number in one layer." []
  (file [["n" :dimensions "8"] ["m" :border-radius "8"] ["t" :stroke-width "8"] ["o" :opacity "1"] ["one" :number "1"] ["r" :border-radius "1"]]
        (rect :radius-stroke 0 (merge {:r1 "m"} (sides "t")) :strokes (base/stroke "#000000" 1))
        (rect :stroke-radius 100 (merge (sides "t") {:r1 "m"}) :strokes (base/stroke "#000000" 1))
        [:frame :flex {:x 0 :y 200 :width 300 :height 100 :layout :flex :layout-flex-dir :row :layout-padding-type :simple :layout-padding {:p1 0 :p2 0 :p3 0 :p4 0}}
         [:rect :limit-radius {:x 1 :y 1 :width 20 :height 20 :applied-tokens {:layout-item-min-w "n" :r1 "m"}}]
         [:rect :radius-limit {:x 41 :y 1 :width 20 :height 20 :applied-tokens {:r1 "m" :layout-item-min-w "n"}}]
         [:rect :margin-radius {:x 81 :y 1 :width 20 :height 20 :applied-tokens {:m1 "n" :r1 "m" :r2 "m"}}]
         [:frame :padding-radius {:x 121 :y 1 :width 20 :height 20 :layout :flex :layout-flex-dir :row :layout-padding-type :simple :layout-padding {:p1 0 :p2 0 :p3 0 :p4 0} :applied-tokens {:r1 "m" :p1 "n" :row-gap "n"}}]]
        (rect :one 200 {:opacity "o" :r1 "r"} :opacity 0.5)
        (rect :one-too 300 {:r1 "r" :opacity "o"} :opacity 0.5)))

(defn- grouped []
  (file [["small" :border-radius "4"] ["thick" :stroke-width "3"] ["half" :opacity "0.5"]]
        [:group :group {:x 0 :y 0 :width 100 :height 100 :applied-tokens {:opacity "half"}}
         [:rect :a {:x 0 :y 0 :width 50 :height 50 :applied-tokens {:r1 "small"}}]
         [:rect :b {:x 50 :y 50 :width 50 :height 50 :strokes (base/stroke "#000000" 1) :applied-tokens (sides "thick")}]]))

(defn- sizes []
  (file [["w" :sizing "120"] ["same" :sizing "80"]]
        (rect :width 0 {:width "w"}) (rect :height 200 {:height "w"}) (rect :both 400 {:width "w" :height "w"}) (rect :same 600 {:width "same"})
        (rect :locked 800 {:width "w"} :proportion-lock true :proportion (/ 4 3))
        [:group :outer {:x 1000 :y 0 :width 80 :height 60} [:group :inner {:x 1000 :y 0 :width 80 :height 60} (rect :deep 1000 {:height "w"})]]
        [:text :wide {:x 0 :y 300 :width 80 :height 20 :words "John Doe" :grow-type :auto-width :applied-tokens {:width "w"}}]
        [:text :tall {:x 200 :y 300 :width 80 :height 20 :words "John Doe" :grow-type :auto-height :applied-tokens {:height "w"}}]))

(defn- many "More than eight of everything, which changes the order of the maps and sets." []
  (let [sizes (range 1 13)]
    (apply file (into [["brand" :color "#336699"] ["half" :opacity "0.5"] ["three" :stroke-width "3"] ["all" :dimensions "3"]] (map (fn [n] [(str "n" n) :dimensions (str (* 1.5 n))])) sizes)
           (rect :all-nine 0 (merge {:r1 "all" :r2 "all" :r3 "all" :r4 "all" :m1 "all" :m2 "all"} (sides "all")))
           (rect :no-stroke 100 (merge {:stroke-color "brand" :opacity "half"} {:stroke-width-left "three"}))
           (rect :one-side 200 (merge {:stroke-width-left "three" :stroke-color "brand"}))
           (rect :turned-over 300 {:r1 "n2" :r2 "n3"} :flip-x true)
           (rect :upside-down 400 {:r1 "n2" :r3 "n3"} :flip-y true)
           (rect :both-ways 500 {:r1 "n2" :r3 "n3"} :flip-x true :flip-y true)
           (into (map (fn [n] (rect (keyword (str "r" n)) (* 100 n) {:r1 (str "n" n) :width (str "n" n) :opacity "half"} :y 200)) sizes)
                 (map (fn [n] (rect (keyword (str "s" n)) (* 100 n) {:stroke-width-top "three" :r2 (str "n" n) :fill "brand"} :y 300)) sizes)))))

(defn- rows "Sizes and limits inside of boards that lay out and adapt." []
  (let [flex  {:layout :flex :layout-flex-dir :row :layout-gap-type :multiple :layout-gap {:row-gap 0 :column-gap 10} :layout-align-items :start :layout-justify-content :start
               :layout-align-content :stretch :layout-wrap-type :nowrap :layout-padding-type :simple :layout-padding {:p1 0 :p2 0 :p3 0 :p4 0}}
        board (fn [label y more & children] (into [:frame label (merge {:x 0 :y y :width 300 :height 100} flex more)] children))
        piece (fn [label x applied & {:as more}] [:rect label (merge {:x x :y 0 :width 20 :height 20 :applied-tokens applied} more)])]
    (file [["w" :sizing "40"] ["h" :sizing "30"] ["gap" :spacing "16"] ["brand" :color "#336699"]]
          (board :row 0 {} (piece :b 30 {}) (piece :a 0 {:width "w"}))
          (board :hug 200 {:layout-item-h-sizing :auto :layout-item-v-sizing :auto} (piece :d 30 {:width "w"}) (piece :c 0 {:height "h" :width "w"}))
          (board :column 400 {:layout-flex-dir :column :layout-item-h-sizing :auto :applied-tokens {:row-gap "gap" :width "w"}} (piece :f 0 {:height "h"}) (piece :e 0 {}))
          (board :limits 600 {:layout-item-h-sizing :auto :applied-tokens {:layout-item-min-w "w"}} (piece :h 30 {:layout-item-max-w "w"} :layout-item-h-sizing :fill) (piece :g 0 {}))
          (board :across 800 {:layout-item-v-sizing :auto :applied-tokens {:layout-item-min-h "h"}} (piece :j 30 {} :layout-item-v-sizing :fill) (piece :i 0 {} :layout-item-v-sizing :fill)))))

(defn- grids "The limits of a layer inside of grids that adapt, and the ones of a grid: what fills them, and the cells of the layers without one." []
  (let [cell  (fn [n column] [(uuid/custom 9 n) {:id (uuid/custom 9 n) :row 1 :column column :row-span 1 :column-span 1 :position :auto :align-self :auto :justify-self :auto :shapes []}])
        board (fn [label y n more & children]
                (into [:frame label (merge {:x 0 :y y :width 300 :height 100 :layout :grid :layout-grid-dir :row :layout-gap-type :multiple :layout-gap {:row-gap 0 :column-gap 10} :layout-align-items :start
                                            :layout-justify-items :start :layout-justify-content :stretch :layout-align-content :stretch :layout-padding-type :simple :layout-padding {:p1 0 :p2 0 :p3 0 :p4 0}
                                            :layout-grid-columns [{:type :flex :value 1} {:type :fixed :value 50}] :layout-grid-rows [{:type :flex :value 1}] :layout-grid-cells (into {} [(cell n 1) (cell (inc n) 2)])} more)]
                      children))
        piece (fn [label x applied & {:as more}] [:rect label (merge {:x x :y 0 :width 20 :height 20 :applied-tokens applied} more)])]
    (file [["w" :sizing "40"] ["h" :sizing "30"]]
          (board :child 0 1 {:layout-item-h-sizing :auto} (piece :b 30 {:layout-item-min-w "w"} :layout-item-h-sizing :fill) (piece :a 0 {}))
          (board :parent 200 3 {:layout-item-h-sizing :auto :layout-item-v-sizing :auto :layout-flex-dir :column :applied-tokens {:layout-item-min-h "h"}}
                 (piece :d 30 {} :layout-item-v-sizing :fill) (piece :c 0 {}))
          (board :fixed 400 5 {} (piece :f 30 {:layout-item-max-h "h"} :layout-item-v-sizing :fill) (piece :e 0 {})))))

(defn- styles "A whole text style with parts of it on their own, and names of fonts that are not written the same." []
  (let [text (fn [label y applied & {:as more}] [:text label (merge {:x 0 :y y :width 200 :height 20 :words "Hello John Doe" :grow-type :fixed :applied-tokens applied} more)])]
    (file [["size" :font-size "20.5"] ["family" :font-family ["iNTER" "Roboto"]] ["weight" :font-weight "semi bold italic"] ["upper" :text-case "Uppercase"] ["brand" :color "#336699"]
           ["title" :typography {:font-family ["Roboto"] :font-size "24" :font-weight "300 italic" :line-height "150%" :letter-spacing "1.25" :text-decoration "strike-through"}]
           ["lost" :typography {:font-family ["Nothing Sans"] :font-size "10" :line-height "20px"}]]
          (text :both 0 {:font-size "size" :typography "title"})
          (text :both-too 50 {:typography "title" :font-family "family" :font-weight "weight"})
          (text :family-weight 100 {:font-family "family" :font-weight "weight"})
          (text :lost 150 {:typography "lost" :text-case "upper" :fill "brand"})
          (text :old 200 {:typography "title"} :words [["John" {:typography-ref-id (uuid/custom 1 1) :typography-ref-file (uuid/custom 1 2)}] ["Doe" {:font-id "gfont-inter" :font-family "Inter"}]])
          [:frame :not-a-text {:x 0 :y 300 :width 10 :height 10 :applied-tokens {:typography "title"}}])))

(defn- sets "Sets in groups, one that is off, and later ones that win." []
  (let [world (reduce (fn [world spec] (w/draw world :app spec)) (w/world :app)
                      [(rect :one 0 {:r1 "a" :fill "b"}) (rect :two 100 {:r1 "c" :opacity "d"}) (rect :three 200 {:r1 "d"})])]
    {:file (update (get-in world [:files :app]) :data merge
                   (lib-of [["base/first" true [["a" :border-radius "1"] ["b" :color "#111111"]]]
                            ["brand" true [["a" :border-radius "{c} * 2"] ["c" :border-radius "5"]]]
                            ["base/second" true [["a" :border-radius "3"] ["c" :border-radius "7"]]]
                            ["off" false [["b" :color "#222222"] ["d" :opacity "0.2"]]]]))}))

(defn- background []
  (-> (file [["paper" :color "#fafafa"]] (rect :a 0 {}))
      (update-in [:file :data] (fn [data] (assoc-in data [:pages-index (first (:pages data)) :background-token] "paper")))))

(def all
  [["places" moving/places] ["turns" moving/turns] ["old-texts" old/colours] ["odd-fonts" old/fonts] ["pages" moving/pages] ["guides" moving/guides]
   ["radius" radius] ["colours" colours] ["numbers" numbers] ["shadows" shadows] ["texts" texts] ["layouts" layouts] ["mixed" mixed] ["grouped" grouped] ["sizes" sizes] ["many" many] ["rows" rows] ["grids" grids] ["styles" styles] ["sets" sets] ["background" background]])
