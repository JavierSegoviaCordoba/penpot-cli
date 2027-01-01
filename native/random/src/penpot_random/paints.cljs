;; Fills, strokes, shadows and grids, as lists and as the bytes of Penpot, and the colours of a library.
(ns penpot-random.paints
  (:require
   [app.common.types.fills :as fills]
   [penpot-random.choose :refer [assets below chance libraries library maybe mixed one-of times]]))

(defn hex [] (one-of ["#000000" "#ffffff" "#0A141E" "#abc" "#336699" "#33669a" "#FF0000"]))
(defn opacity [] (one-of [0 1 0.5 0.501 0.3 0.007 0.999 0.25 (/ (below 1000) 1000)]))

(defn gradient []
  {:type (one-of [:linear :radial]) :start-x (/ (below 100) 7) :start-y 0 :end-x 0.5 :end-y (one-of [1 0.1 -2.25]) :width (one-of [1 0.3])
   :stops (times 1 3 (fn [] (maybe {:color (hex) :offset (/ (below 100) 99)} 70 #(assoc % :opacity (opacity)))))})
(defn image []
  (-> {:width (below 500) :height (below 500) :mtype (one-of ["image/png" "image/jpeg" "image/webp" "image/tiff"]) :id (one-of assets)}
      (maybe 50 #(assoc % :keep-aspect-ratio (one-of [true false])))
      (maybe 30 #(assoc % :name "John Doe"))
      (maybe 30 #(assoc % :transform {:x 0.1 :y (below 9) :width 0.7 :height 1}))))

(defn link [m file-key id-key]
  (cond-> m (chance 75) (assoc file-key (one-of libraries)) (chance 80) (assoc id-key (one-of assets))
          (chance 4) (assoc file-key nil) (chance 4) (assoc id-key nil)))

(defn paint [m color alpha grad img]
  (case (below 5)
    (0 1 2) (cond-> (assoc m color (hex)) (chance 85) (assoc alpha (opacity)))
    3 (assoc m alpha (opacity) grad (gradient))
    4 (assoc m alpha (opacity) img (image))))

(defn fill [] (link (paint {} :fill-color :fill-opacity :fill-color-gradient :fill-image) :fill-color-ref-file :fill-color-ref-id))
(defn plain-fills [] (times 0 3 #(mixed (fill))))
(defn any-fills []
  (case (below 10)
    (0 1 2 3 4) (plain-fills)
    (5 6 7 8) (fills/from-plain (times 0 3 fill))
    9 (one-of [nil [] '() (apply list (plain-fills))])))
(defn stroke []
  (mixed (link (-> (paint {} :stroke-color :stroke-opacity :stroke-color-gradient :stroke-image)
                   (assoc :stroke-width (below 5) :stroke-style :solid) (maybe 30 #(assoc % :stroke-alignment :inner :stroke-dash nil)))
               :stroke-color-ref-file :stroke-color-ref-id)))
(defn any-strokes [] (if (chance 5) (one-of [nil '() (list (stroke))]) (times 0 3 stroke)))
(defn shadow []
  (mixed (cond-> {:id (one-of assets) :style :drop-shadow :blur (below 9) :hidden false}
           (chance 92) (assoc :color (link (paint {} :color :opacity :gradient :image) :ref-file :ref-id)))))
(defn grid []
  (cond-> {:type (one-of [:square :column]) :display true}
    (chance 92) (assoc :params (cond-> {:size (below 20)}
                                 (chance 92) (assoc :color (-> (paint {} :color :opacity :gradient :image) (link :file-id :id) (maybe 20 #(link % :ref-file :ref-id))))))))

(defn library-color [id]
  (let [c (-> (paint {:id id :name "Main"} :color :opacity :gradient :image)
              (maybe 30 #(assoc % :path "Brand / John")) (maybe 15 #(assoc % :opacity nil)) (maybe 4 #(dissoc % :color :gradient :image)))]
    (mixed c)))
