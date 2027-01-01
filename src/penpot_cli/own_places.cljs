;; The place of the pieces of a copy in a frame without layout. An update leaves some of them where they were on the page, or moves them twice: once with
;; their component and once with their frame, that goes with what grew or went away above it. The piece comes out of its frame.
(ns penpot-cli.own-places
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.types.component :as ctk]
   [app.common.types.shape.layout :as ctl]))

(defn- corner [s] (select-keys (:selrect s) [:x :y]))
(defn- size [s] (select-keys (:selrect s) [:width :height]))
(defn- near? [a b] (every? (fn [k] (< (abs (- (k a) (k b))) 0.02)) (keys a)))
(defn- apart "From one corner to the other." [a b] (merge-with - (corner a) (corner b)))
(defn- unturned? [s] (zero? (or (:rotation s) 0)))

(defn- by-component
  "How far from the corner of its frame `p` the component puts a layer `s`, that follows `m`, in a frame `mp`: what its constraints say when the frame has another
  size than there. Nil when its size goes with the one of the frame, or is not the one of the component."
  [s p m mp]
  (when (and (:selrect m) (:selrect mp) (every? unturned? [s p m mp]) (near? (size s) (size m)))
    (let [side (fn [at length constraint]
                 (let [more (- (length (:selrect p)) (length (:selrect mp))) from (- (at (:selrect m)) (at (:selrect mp)))]
                   (case (constraint s) :center (+ from (/ more 2)) (:right :bottom) (+ from more) (:scale :leftright :topbottom) nil from)))
          x (side :x :width :constraints-h) y (side :y :height :constraints-v)]
      (when (and x y) {:x x :y y}))))

(defn moved
  "{id {:x :y :width :height}}, where each piece that an update moved in its frame has to be. One with a place of its own goes back to it, and any other one goes
  where its component says; what is in `asked` was moved on purpose. `was` and `now`: the layers of a page before the update and after it. `main-of`: a layer -> the one it follows, with its :container in
  the meta. One whose size went with the one of its frame is not here."
  [was now main-of asked]
  (into {} (keep (fn [[id s]]
                   (let [b (get was id) frame (get now (:parent-id s)) old (get was (:parent-id s))]
                     (when (and b old (not (identical? s b)) (= (:id frame) (:parent-id b)) (:shape-ref s) (not (cfh/text-shape? s))
                                (cfh/frame-shape? frame) (:shape-ref frame) (or (not (ctl/any-layout? frame)) (ctl/position-absolute? s))
                                (every? :selrect [s b frame old]) (not (near? (apart b old) (apart s frame))))
                       (when-let [right (if (ctk/touched-group? s :geometry-group)
                                          (when (and (not (contains? asked id)) (near? (size s) (size b)) (near? (size frame) (size old)) (= (:rotation frame) (:rotation old))) (apart b old))
                                          (when-let [m (main-of s)] (by-component s frame m (get-in (meta m) [:container :objects (:parent-id m)]))))]
                         (when-not (near? right (apart s frame)) [id (merge (size s) (merge-with + (corner frame) right))]))))))
        now))
