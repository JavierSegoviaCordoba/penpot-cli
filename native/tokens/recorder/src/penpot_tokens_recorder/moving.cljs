;; Layers that take their place or their turn from a token, and what goes with them. Files with several pages.
(ns penpot-tokens-recorder.moving
  (:require
   [app.common.uuid :as uuid]
   [penpot-oracle.world :as w]
   [penpot-tokens-recorder.made :refer [draw file file-of rect]]))

(def ^:private flex
  {:layout :flex :layout-flex-dir :row :layout-gap-type :multiple :layout-gap {:row-gap 0 :column-gap 10} :layout-align-items :start :layout-justify-content :start
   :layout-align-content :stretch :layout-wrap-type :nowrap :layout-padding-type :simple :layout-padding {:p1 0 :p2 0 :p3 0 :p4 0}})

(defn- board [label x y more & children] (into [:frame label (merge {:x x :y y :width 200 :height 120} more)] children))

(defn- a-path [label x y applied]
  [:path label {:x x :y y :applied-tokens applied
                :content [{:command :move-to :params {:x 0 :y 0}} {:command :line-to :params {:x 50 :y 10}} {:command :curve-to :params {:c1x 50 :c1y 30 :c2x 20 :c2y 40 :x 0 :y 40}} {:command :close-path :params {}}]}])

(defn places []
  (let [inside (fn [label applied & {:as more}] [:rect label (merge {:x 20 :y 30 :width 40 :height 20 :applied-tokens applied} more)])
        world (-> (w/world :app)
                  (draw (rect :x 0 {:x "x"}) (rect :y 200 {:y "y"}) (rect :both 400 {:x "x" :y "x"}) (rect :two 600 {:x "x" :y "y"}) (rect :same 15 {:x "x"}) (rect :less 800 {:x "less"})
                        (rect :one-and-corner 1000 {:x "x" :r1 "x"}) (rect :blocked 1200 {:x "x"} :blocked true) (rect :lost 1400 {:x "lost"})
                        (rect :sized 1600 {:x "x" :width "y"})
                        (board :board 300 400 {:applied-tokens {:x "x"}} (inside :in-board {:x "y"}) (inside :stays {}))
                        (board :right 700 400 {} (inside :to-the-right {:x "x" :y "y"} :constraints-h :right :constraints-v :scale))
                        (board :row 0 700 flex (inside :first {:x "x"}) (inside :second {}) (inside :loose {:x "x"} :layout-item-absolute true))
                        (board :hug 300 700 (merge flex {:layout-item-h-sizing :auto :layout-item-v-sizing :auto :applied-tokens {:y "y"}}) (inside :third {:y "y"}) (inside :fourth {}))
                        [:group :group {:x 700 :y 700 :width 100 :height 100} [:rect :in-group {:x 0 :y 0 :width 30 :height 30 :applied-tokens {:x "x"}}] [:rect :beside {:x 50 :y 50 :width 30 :height 30}]]
                        [:group :moved-group {:x 900 :y 700 :width 100 :height 100 :applied-tokens {:x "x" :y "x"}} [:rect :goes-along {:x 0 :y 0 :width 30 :height 30}] [:circle :goes-too {:x 50 :y 50 :width 30 :height 30}]]
                        [:text :words {:x 0 :y 1000 :width 80 :height 20 :words "John Doe" :applied-tokens {:x "x"}}]
                        (a-path :path 300 1000 {:x "y" :y "x"})
                        (rect :turned 500 {:x "x"} :y 1000))
                  (w/turn :app :turned 30))]
    (file-of world [["x" :dimensions "15"] ["y" :dimensions "42.5"] ["less" :dimensions "-7.25"] ["lost" :dimensions "{nothing}"]])))

(defn turns []
  (let [inside (fn [label x applied & {:as more}] [:rect label (merge {:x x :y 30 :width 40 :height 20 :applied-tokens applied} more)])
        world (-> (w/world :app)
                  (draw (rect :quarter 0 {:rotation "quarter"}) (rect :some 200 {:rotation "some"}) (rect :less 400 {:rotation "less"}) (rect :whole 600 {:rotation "whole"}) (rect :none 800 {:rotation "none"})
                        (rect :blocked 1000 {:rotation "some"} :blocked true) (rect :lost 1200 {:rotation "lost"}) (rect :flipped 1400 {:rotation "some"} :flip-x true) (rect :fraction 1600 {:rotation "fraction"})
                        (rect :from-thirty 0 {:rotation "some"} :y 200) (rect :already 200 {:rotation "some"} :y 200) (rect :back 400 {:rotation "none"} :y 200)
                        (rect :placed-too 600 {:rotation "some" :x "x"} :y 200) (rect :sized-too 800 {:rotation "quarter" :width "x"} :y 200)
                        [:circle :circle {:x 1000 :y 200 :width 60 :height 30 :applied-tokens {:rotation "some"}}]
                        (a-path :path 1200 200 {:rotation "some"})
                        [:text :words {:x 1400 :y 200 :width 80 :height 20 :words "John Doe" :applied-tokens {:rotation "some"}}]
                        (board :board 0 500 {:applied-tokens {:rotation "some"}} (inside :goes-along 20 {}) (inside :turns-too 100 {:rotation "less"}) [:text :words-too {:x 10 :y 80 :width 80 :height 20 :words "John Doe"}])
                        (board :right 300 500 {} (inside :in-board 100 {:rotation "some"} :constraints-h :right :constraints-v :bottom))
                        [:group :group {:x 600 :y 500 :width 100 :height 100} [:rect :in-group {:x 0 :y 0 :width 30 :height 30 :applied-tokens {:rotation "some"}}] [:rect :beside {:x 50 :y 50 :width 30 :height 30}]]
                        [:group :turned-group {:x 800 :y 500 :width 100 :height 100 :applied-tokens {:rotation "some"}} [:rect :with-it {:x 0 :y 0 :width 30 :height 30}] [:circle :with-it-too {:x 50 :y 50 :width 30 :height 30}]]
                        (board :row 0 800 flex (inside :first 0 {:rotation "quarter"}) (inside :second 50 {}))
                        (board :hug 300 800 (merge flex {:layout-item-h-sizing :auto :layout-item-v-sizing :auto}) (inside :third 0 {:rotation "some"}) (inside :fourth 50 {}))
                        (board :turned-row 600 800 (merge flex {:applied-tokens {:rotation "some"}}) (inside :fifth 0 {}) (inside :sixth 50 {})))
                  (w/turn :app :from-thirty 30) (w/turn :app :already 45) (w/turn :app :back 77))]
    (file-of world [["quarter" :rotation "90"] ["some" :rotation "45"] ["less" :rotation "-30"] ["whole" :rotation "360"] ["none" :rotation "0"] ["fraction" :rotation "12.345"] ["lost" :rotation "{nothing}"] ["x" :dimensions "35"]])))

(defn pages "The second page is not the open one: a margin there is not written, and the rest is." []
  (let [drawn (fn [world n] (draw world
                                  (board (keyword (str "row" n)) 0 0 (merge flex {:applied-tokens {:p1 "s"}}) [:rect (keyword (str "margin" n)) {:x 0 :y 0 :width 20 :height 20 :applied-tokens {:m1 "s" :r1 "s"}}])
                                  (rect (keyword (str "place" n)) 400 {:x "s" :rotation "turn" :height "s"})
                                  [:text (keyword (str "words" n)) {:x 0 :y 300 :width 80 :height 20 :words "John Doe" :applied-tokens {:x "s"}}]))]
    (file-of (-> (w/world :app) (drawn 1) (w/add-page :app :second) (drawn 2)) [["s" :dimensions "8"] ["turn" :rotation "20"]])))

(defn guides "Guides of boards that move, in the page that is open and in another one." []
  (let [n (atom 0)
        guide (fn [world axis position board] (let [id (uuid/custom 9 (swap! n inc)) page (get-in world [:on :app])]
                                                (assoc-in world [:files :app :data :pages-index page :guides id] (cond-> {:id id :axis axis :position position} board (assoc :frame-id (w/id world board))))))
        drawn (fn [world n] (let [named #(keyword (str (name %) n))]
                              (-> (draw world (board (named :moved) 100 0 {:applied-tokens {:x "x" :y "y"}}) (board (named :stays) 400 0 {}) (board (named :turned) 700 0 {:applied-tokens {:rotation "turn"}})
                                        (board (named :outer) 100 300 {:applied-tokens {:x "x"}} (board (named :inner) 20 20 {:applied-tokens {:x "y"}})))
                                  (guide :x 110 (named :moved)) (guide :y 20 (named :moved)) (guide :x 410 (named :stays)) (guide :x 500 nil) (guide :x 710 (named :turned)) (guide :x 130 (named :inner)))))]
    (file-of (-> (w/world :app) (drawn 1) (w/add-page :app :second) (drawn 2)) [["x" :dimensions "15"] ["y" :dimensions "42.5"] ["turn" :rotation "20"]])))
