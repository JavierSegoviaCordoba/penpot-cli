;; Where in its picture a board may be different, when the layers that changed are all expected: in the box of each one and as far as its shadows, lines and
;; blurs reach. What a layer inside paints further away is not there, and it is a surprise.
(ns penpot-cli.areas
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.geom.rect :as grc]
   [app.common.geom.shapes.bounds :as gsb]))

(defn- reach
  "How far out of its box a layer paints."
  [{:keys [type shadow strokes blur selrect]}]
  (+ 1
     (transduce (comp (remove :hidden) (map (fn [{:keys [offset-x offset-y spread] b :blur}] (+ (max (abs (or offset-x 0)) (abs (or offset-y 0))) (abs (or spread 0)) (* 2 (or b 0))))))
                max 0 shadow)
     (transduce (map #(* 2 (or (:stroke-width %) 0))) max 0 strokes)
     (if (and blur (not (:hidden blur))) (* 3 (or (:value blur) 0)) 0)
     (if (= :text type) (/ (:height selrect 0) 4) 0))) ; letters go a bit out of a tight box

(defn- area
  "[x y width height] in pixels, from the corner of the board, of the layer `id` in one state."
  [objects board id scale margin]
  (let [{bx :x by :y} (:selrect (get objects board))
        {:keys [x y width height]} (grc/points->rect (:points (get objects id)))]
    [(* scale (- x margin bx)) (* scale (- y margin by)) (* scale (+ width (* 2 margin))) (* scale (+ height (* 2 margin)))]))

(defn of
  "The places of those layers in the pictures of a board, in both states."
  [was now board ids scale]
  (vec (for [id ids
             :let [margin (reduce max 0 (for [o [was now] i (when (contains? o id) (cfh/get-children-ids-with-self o id))] (reach (get o i))))]
             o [was now] :when (contains? o id)]
         (area o board id scale margin))))

(defn space
  "How much room to leave around a board, in both states, for a picture that has all that it paints and where each pixel is known: the corner of the board is
  that far from the corner of the picture."
  [was now board]
  (let [out (fn [objects]
              (let [{:keys [selrect] :as shape} (get objects board) b (gsb/get-object-bounds objects shape)]
                (max 0 (- (:x selrect) (:x b)) (- (:y selrect) (:y b))
                     (- (+ (:x b) (:width b)) (+ (:x selrect) (:width selrect)))
                     (- (+ (:y b) (:height b)) (+ (:y selrect) (:height selrect))))))]
    (+ 64 (js/Math.ceil (max (out was) (out now))))))
