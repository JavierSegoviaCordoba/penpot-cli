;; What can be wrong in one layer: each one gives the layer as it would be if something broke it.
(ns penpot-checks.breaks
  (:require
   [app.common.types.fills :as fills]
   [app.common.types.path :as path]
   [app.common.geom.point :as gpt]
   [app.common.uuid :as uuid]
   [penpot-checks.random :refer [chance? pick]]))

(def tokens
  "The tokens of every random case, with their values."
  {"color.brand" {:type :color :resolved-value "#336699"} "color.text" {:type :color :resolved-value "#111"} "color.veil" {:type :color :resolved-value "rgba(17, 17, 17, 0.5)"} "color.sea" {:type :color :resolved-value "hsl(210, 50%, 40%)"}
   "color.none" {:type :color :resolved-value "#12"} "space.s" {:type :spacing :resolved-value 4} "space.m" {:type :spacing :resolved-value 8} "size.m" {:type :sizing :resolved-value 40} "radius.s" {:type :border-radius :resolved-value 6}
   "line.s" {:type :stroke-width :resolved-value 2} "month.may" {:type :color :resolved-value "#00aa55"} "month.june" {:type :color :resolved-value "#cc0000"} "text.body" {:type :typography :resolved-value {:font-family ["A"] :font-size 16}}
   "shadow.card" {:type :shadow :resolved-value [{:offset-x 0 :offset-y 4 :blur 8 :spread 0 :color "#000000" :inset false}]}})

(def attributes-of-tokens [:fill :stroke-color :stroke-width :shadow :r1 :r2 :r3 :r4 :p1 :p2 :p3 :p4 :m1 :m2 :m3 :m4 :row-gap :column-gap :width :height :opacity :typography :font-size :layout-item-min-w :layout-item-max-h])
(def groups [:name-group :visibility-group :geometry-group :text-content-text :text-content-structure :text-content-attribute :shapes-group :fill-group :layout-gap])
(def colours ["#336699" "#111111" "#FF0000" "#00aa55"])

(defn- number [r] (pick r [0 0.3 0.6 0.61 1 1.5 2 4 4.004 8 12.345 24 40 100 -3 33.333333]))
(defn- box [r s f] (if (:selrect s) (let [b (f (:selrect s))] (-> s (assoc :selrect b :x (:x b) :y (:y b) :width (:width b) :height (:height b)) (cond-> (chance? r 0.5) (assoc :points [(gpt/point (:x b) (:y b)) (gpt/point (+ (:x b) (:width b)) (:y b)) (gpt/point (+ (:x b) (:width b)) (+ (:y b) (:height b))) (gpt/point (:x b) (+ (:y b) (:height b)))])))) s))
(defn- sized [r s] (box r s (fn [b] (let [w (if (chance? r 0.6) (max 0.01 (+ (:width b) (number r))) (:width b)) h (if (chance? r 0.6) (pick r [0.01 1 (:height b) (* 2 (:height b)) (+ 1.3 (:height b))]) (:height b))]
                                      (assoc b :width w :height h :x2 (+ (:x b) w) :y2 (+ (:y b) h))))))
(defn- moved [r s] (let [x (* (number r) (pick r [1 -1 30])) y (number r)] (box r s (fn [b] (assoc b :x (+ (:x b) x) :y (+ (:y b) y) :x1 (+ (:x b) x) :y1 (+ (:y b) y) :x2 (+ (:x b) x (:width b)) :y2 (+ (:y b) y (:height b)))))))
(defn- touch [r s] (update s :touched #(into (or % #{}) (repeatedly (pick r [1 1 2]) (fn [] (pick r groups))))))
;; The program of today cannot read a shadow in a token of another type.
(defn- token [r s] (let [attr (pick r attributes-of-tokens)] (update s :applied-tokens #(assoc (or % {}) attr (if (= :shadow attr) "shadow.card" (pick r (vec (keys tokens))))))))
(defn- token-off [r s] (if (seq (:applied-tokens s)) (update s :applied-tokens dissoc (pick r (vec (keys (:applied-tokens s))))) s))
(defn- in-nodes [f content] (if (map? content) (let [c (f content)] (if (:children c) (update c :children #(mapv (partial in-nodes f) %)) c)) content))
(defn- words [r s] (if (= :text (:type s)) (update s :content #(in-nodes (fn [n] (if (:text n) (assoc n :text (pick r ["Hello Jane Doe" "" "Write to john@example.com \"today\"\\" "€ 12\n30" "A text that is longer than the seventy letters that a fault has room for, so it is cut"])) n)) %)) s))
(defn- letters [r s] (if (= :text (:type s))
                       (let [[k v] (pick r [[:font-size "22"] [:font-size 14] [:line-height "1.20001"] [:line-height 2] [:text-align "right"] [:font-weight "700"] [:fills [{:fill-color "#336699" :fill-opacity 1}]] [:text-decoration ""] [:key "abc"] [:letter-spacing nil]]) kind (pick r ["paragraph" nil "root"])]
                         (update s :content #(in-nodes (fn [n] (if (= kind (:type n)) (assoc n k v) n)) %))) s))
(defn- more-words [s] (if (= :text (:type s)) (update-in s [:content :children 0 :children] (fn [l] (conj (vec l) (first l)))) s))
(defn- drawing [r s] (if (and (= :path (:type s)) (:content s)) (update s :content #(path/move-content % (gpt/point (number r) (number r)))) s))
(defn- painted [r s] (let [c (pick r colours) plain (pick r [[] [{:fill-color c :fill-opacity 1}] [{:fill-color c :fill-opacity 0.5} {:fill-color "#ffffff" :fill-opacity 1}] [{:fill-opacity 1 :fill-color-gradient {:type :linear :start-x 0 :start-y 0 :end-x 1 :end-y 1 :width 1 :stops [{:color c :offset 0 :opacity 1} {:color "#000000" :offset 1 :opacity 0.25}]}}]])]
                       (assoc s :fills (if (chance? r 0.7) (fills/from-plain plain) plain))))
(defn- lined [r s] (assoc s :strokes (pick r [[] nil [{:stroke-color "#336699" :stroke-opacity 1 :stroke-width (number r) :stroke-style :solid :stroke-alignment :inner}] [{:stroke-color "#000000" :stroke-width 2} {:stroke-color "#111111" :stroke-width 1}]])))
(defn- shaded [r s] (assoc s :shadow (pick r [[] nil [{:id (uuid/next) :style :drop-shadow :offset-x 0 :offset-y 4 :blur 8 :spread 0 :hidden false :color {:color (pick r colours) :opacity 1}}]
                                               [{:id (uuid/next) :style :inner-shadow :offset-x 1 :offset-y 4 :blur 8 :spread 0 :hidden true :color {:color "#000000" :opacity 0.2}}]])))
(defn- of-layout [r s]
  (let [[k v] (pick r [[:layout :flex] [:layout :grid] [:layout nil] [:layout-flex-dir :row] [:layout-flex-dir :column] [:layout-align-items :center] [:layout-gap {:row-gap 4 :column-gap 8}] [:layout-gap {:row-gap 4 :column-gap 0}] [:layout-gap nil]
                       [:layout-padding {:p1 4 :p2 4 :p3 4 :p4 4}] [:layout-padding {:p1 8 :p2 4.001 :p3 4 :p4 0}] [:layout-wrap-type :wrap] [:layout-grid-rows [{:type :flex :value 1}]]
                       [:layout-item-h-sizing :fill] [:layout-item-h-sizing :auto] [:layout-item-h-sizing :fix] [:layout-item-h-sizing nil] [:layout-item-v-sizing :fill] [:layout-item-v-sizing :auto] [:layout-item-v-sizing nil]
                       [:layout-item-absolute true] [:layout-item-absolute false] [:layout-item-margin {:m1 4 :m2 0 :m3 0 :m4 0}] [:layout-item-margin {:m1 0 :m2 0 :m3 0 :m4 0}] [:layout-item-align-self :center] [:layout-item-min-w 20] [:layout-item-max-h 90]])]
    (if (nil? v) (dissoc s k) (assoc s k v))))
(defn- plain-thing [r s]
  (let [[k v] (pick r [[:opacity 0.5] [:opacity nil] [:opacity 1] [:rotation 0] [:rotation 45] [:r1 6] [:r1 0] [:r2 6.004] [:blur {:id (uuid/next) :type :layer-blur :value 4 :hidden false}] [:grow-type :auto-width] [:grow-type :auto-height]
                       [:constraints-h :scale] [:constraints-h :leftright] [:constraints-h :right] [:constraints-h :center] [:constraints-v :scale] [:constraints-v :topbottom] [:constraints-v :bottom]
                       [:type :rect] [:interactions [{:event-type :click :action-type :prev-screen}]] [:interactions []] [:component-root nil] [:name "Price @own: width, color"] [:name "Badge"]])]
    (if (nil? v) (dissoc s k) (assoc s k v))))

(def ^:private of-a-layer
  [sized sized moved touch touch token token token-off words letters drawing painted lined shaded of-layout of-layout of-layout plain-thing plain-thing plain-thing
   (fn [_ s] (more-words s)) (fn [_ s] (update s :hidden not)) (fn [r s] (assoc s :name (pick r ["Other" "Title" "Back" "Price"])))])

(defn layer "The layer with one thing of it changed. `ids`: the ones of other layers, to follow them or to be in their place." [r s ids]
  (if (chance? r 0.08)
    (pick r [(assoc s :shape-ref (pick r ids)) (update s :touched #(conj (or % #{}) (keyword (str "swap-slot-" (pick r ids))))) (dissoc s :shape-ref)])
    ((pick r of-a-layer) r s)))
