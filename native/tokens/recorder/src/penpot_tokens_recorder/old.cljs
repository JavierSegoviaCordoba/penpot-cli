;; Texts as old files have them, and names of fonts with signs around.
(ns penpot-tokens-recorder.old
  (:require
   [app.common.types.text :as txt]
   [penpot-oracle.small.base :as base]
   [penpot-oracle.world :as w]
   [penpot-tokens-recorder.made :refer [draw file file-of]]))

(defn- text [label y applied] [:text label {:x 0 :y y :width 200 :height 20 :words "Hello John Doe" :grow-type :fixed :applied-tokens applied}])

(defn colours []
  (let [old   {:fill-color "#aa0000" :fill-opacity 0.5}
        image {:fill-image {:id #uuid "00000000-0000-0009-0000-000000000009" :width 10 :height 10 :mtype "image/png" :name "example"}}
        edit  (fn [world label f] (w/edit world :app label update :content (fn [content] (txt/transform-nodes (some-fn txt/is-text-node? txt/is-paragraph-node?) f content))))
        labels [:only-old :old-and-new :nothing :linked :image :empty :not-coloured]
        world (apply draw (w/world :app) (map-indexed (fn [n label] (text label (* 50 n) (if (= :not-coloured label) {:font-size "size"} {:fill "brand"}))) labels))]
    (file-of (-> world
                 (edit :only-old #(-> % (dissoc :fills) (merge old)))
                 (edit :old-and-new #(-> % (assoc :fills (into (base/fill "#00aa00") (base/fill "#0000aa"))) (merge old)))
                 (edit :nothing #(dissoc % :fills))
                 (edit :linked #(-> % (dissoc :fills) (merge old {:fill-color-ref-id (w/id world :app) :fill-color-ref-file (w/id world :app)})))
                 (edit :image #(-> % (assoc :fills (base/fill "#00aa00")) (merge image)))
                 (edit :empty #(-> % (assoc :fills []) (merge old)))
                 (edit :not-coloured #(-> % (dissoc :fills) (merge old))))
             [["brand" :color "#336699"] ["size" :font-size "20"]])))

(defn fonts []
  (let [names ["\"Roboto\"" "'roboto'" "\"Nothing Sans\"" "[Roboto]" "/Roboto/" "\\Roboto\\" "\"'Roboto" "Ro'boto" "\"\"" "(Roboto)" " \"Roboto\" " "^Roboto$"]
        token (fn [n] (str "family" n))]
    (apply file (into [["whole" :typography {:font-family ["\"Roboto\"" "Inter"] :font-size "24"}]] (map-indexed (fn [n name] [(token n) :font-family [name]])) names)
           (text :whole 1000 {:typography "whole"})
           (map-indexed (fn [n _] (text (keyword (token n)) (* 50 n) {:font-family (token n)})) names))))
