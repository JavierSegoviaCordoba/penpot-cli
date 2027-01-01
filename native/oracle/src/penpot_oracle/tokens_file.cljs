;; An invented file whose tokens have other values than its layers, to see what the page does when it puts the values again. In the page that opens first and in
;; another one: a board that its token of place moves, a board that the gap of its parent moves, each with guides on it, and a background that is of a token.
(ns penpot-oracle.tokens-file
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [app.common.files.changes :as ch]
   [app.common.files.tokens :as cfo]
   [app.common.transit :as t]
   [app.common.types.tokens-lib :as ctob]
   [app.common.types.tokens-status :as ctos]
   [app.common.uuid :as uuid]
   [penpot-oracle.ids :as ids]
   [penpot-oracle.world :as w]))

(def ^:private now 1577836800000)
(def ^:private column {:layout :flex :layout-flex-dir :column :layout-wrap-type :nowrap :layout-gap-type :multiple :layout-gap {:row-gap 10 :column-gap 10} :layout-padding-type :simple
                       :layout-padding {:p1 20 :p2 20 :p3 20 :p4 20} :layout-justify-content :start :layout-align-items :start :layout-align-content :stretch
                       :layout-item-h-sizing :fix :layout-item-v-sizing :fix})

(defn- with-tokens [data]
  (let [tokens [["place.x" :dimensions "640"] ["gap.md" :spacing "34"] ["color.page" :color "#ddeeff"] ["color.card" :color "#336699"]]
        set'   (ctob/make-token-set :name "base" :tokens (for [[n type value] tokens] [n (ctob/make-token :name n :type type :value value)]))]
    (-> (cfo/ensure-tokens-lib data)
        (cfo/update-tokens-lib ctob/add-set set')
        (cfo/update-tokens-status ctos/set-tokens-status #{} #{(ctob/get-id set')}))))

(defn- draw-page [world label]
  (let [named (fn [s] (keyword (str (name label) "-" s)))
        world (-> world
                  (w/draw :a [:frame (named "column") (merge column {:x 100 :y 100 :width 300 :height 400 :applied-tokens {:row-gap "gap.md"}})
                              [:frame (named "first") {:x 20 :y 20 :width 120 :height 50}]
                              [:frame (named "second") {:x 20 :y 80 :width 120 :height 50 :applied-tokens {:fill "color.card"}}
                               [:rect (named "inside") {:x 10 :y 10 :width 20 :height 20}]]])
                  (w/draw :a [:frame (named "placed") {:x 500 :y 100 :width 200 :height 150 :applied-tokens {:x "place.x"}}
                              [:rect (named "child") {:x 10 :y 10 :width 40 :height 40}]]))
        page  (get-in world [:on :a])
        guide (fn [axis position board] (let [id (uuid/next)] {:type :set-guide :page-id page :id id :params (cond-> {:id id :axis axis :position position} board (assoc :frame-id (w/id world (named board))))}))]
    (update-in world [:files :a :data] ch/process-changes
               [(guide :x 520 "placed") (guide :y 130 "placed") (guide :y 190 "second") (guide :x 130 "second") (guide :y 110 "column") (guide :x 510 nil)
                {:type :mod-page :id page :background "#ffffff" :background-token "color.page"}] true)))

(defn write! [folder]
  (ids/fixed! "00000000-0000-8000-8000-" now)
  (let [world (-> (w/world :a) (draw-page :open) (w/add-page :a :other) (draw-page :other))
        file  (update (get-in world [:files :a]) :data with-tokens)]
    (when-let [l (seq (w/problems file {(:id file) file}))] (println "Penpot finds wrong:" (pr-str l)))
    (fs/mkdirSync folder #js {:recursive true})
    (fs/writeFileSync (path/join folder "file.transit") (t/encode-str file))
    (fs/writeFileSync (path/join folder "task.json") (str (js/JSON.stringify #js {:file (str (:id file))}) "\n"))
    true))
