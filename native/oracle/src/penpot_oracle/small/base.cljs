;; The designs that the small cases begin with. :kit is the library and :app the file that takes its update.
(ns penpot-oracle.small.base
  (:require
   [penpot-oracle.world :as w]))

(defn fill ([color] (fill color 1)) ([color opacity] [{:fill-color color :fill-opacity opacity}]))
(defn stroke [color width] [{:stroke-color color :stroke-opacity 1 :stroke-width width :stroke-style :solid :stroke-alignment :inner}])

(def line "The lines of a small arrow."
  [{:command :move-to :params {:x 0 :y 0}} {:command :line-to :params {:x 16 :y 8}}
   {:command :curve-to :params {:x 0 :y 16 :c1x 12 :c1y 10 :c2x 4 :c2y 14}} {:command :close-path :params {}}])

(def card
  [:frame :card {:name "Card" :x 0 :y 0 :width 200 :height 120 :fills (fill "#ffffff")}
   [:rect :back {:name "Back" :x 10 :y 10 :width 180 :height 40 :fills (fill "#336699")}]
   [:text :title {:name "Title" :x 10 :y 60 :width 120 :height 20 :words "Hello John Doe" :grow-type :fixed}]
   [:path :arrow {:name "Arrow" :x 170 :y 90 :content line :fills (fill "#111111")}]])

(defn kit "A library with a card, and an empty file." []
  (-> (w/world :app :kit) (w/draw :kit card) (w/component :kit :Card :card)))

(defn with-copies "Two copies of the card: one in the page and one in a board." []
  (-> (kit)
      (w/copy :app :kit :Card :one :x 500 :y 300)
      (w/draw :app [:frame :screen {:name "Screen" :x 1000 :y 0 :width 400 :height 800}])
      (w/copy :app :kit :Card :two :parent :screen :x 20 :y 40)))

(def badge
  [:frame :badge {:name "Badge" :x 400 :y 0 :width 40 :height 24 :fills (fill "#cc0000")}
   [:rect :dot {:name "Dot" :x 8 :y 8 :width 8 :height 8 :fills (fill "#ffffff")}]])
(def star
  [:frame :star {:name "Star" :x 500 :y 0 :width 48 :height 32 :fills (fill "#00aa55")}
   [:circle :centre {:name "Centre" :x 12 :y 8 :width 16 :height 16 :fills (fill "#ffee00")}]])

(defn nested
  "A panel that has a badge inside, and a copy of the panel. `attrs`: of the board of the panel." [attrs]
  (-> (w/world :app :kit)
      (w/draw :kit badge) (w/component :kit :Badge :badge)
      (w/draw :kit star) (w/component :kit :Star :star)
      (w/draw :kit [:frame :panel (merge {:name "Panel" :x 0 :y 300 :width 300 :height 100 :fills (fill "#eeeeee")} attrs)
                    [:rect :bar {:name "Bar" :x 10 :y 10 :width 200 :height 10 :fills (fill "#222222")}]])
      (w/copy :kit :kit :Badge :inner :parent :panel :x 240 :y 40)
      (w/component :kit :Panel :panel)
      (w/copy :app :kit :Panel :one :x 500 :y 300)))
