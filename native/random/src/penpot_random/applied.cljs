;; What a copy says that was touched when its layer gets other tokens.
(ns penpot-random.applied
  (:require
   [app.common.types.container :as ctn]
   [app.common.types.token :as cto]
   [penpot-random.choose :refer [chance id one-of shuffled times]]))

(def functions {"set-tokens" (fn [shape tokens] (select-keys (ctn/set-shape-attr shape :applied-tokens tokens) [:touched :applied-tokens :remote-synced]))})

(def names "The ones of Penpot, others that are no attribute of a token, and the old one of a line." (into (vec cto/all-keys) [:stroke-width :name :fills :strokes :hidden :zz-1]))

(defn- tokens [] (when-not (chance 8) (into {} (map (fn [name] [name (one-of ["one" "one" "two"])])) (take (one-of [0 1 2 4 12 40]) (shuffled names)))))

(defn ask "[function arguments] of one round." []
  (let [before (tokens)
        ;; Often only some of them change.
        after (if (chance 50) (tokens) (reduce (fn [all name] (if (chance 50) (dissoc all name) (assoc all name "three"))) before (times 0 2 #(one-of names))))
        shape (cond-> {:id (id 1) :type (one-of [:text :text :rect :frame :path :group :bool])}
                (some? before) (assoc :applied-tokens before)
                (chance 85) (assoc :shape-ref (id 2))
                (chance 30) (assoc :touched (into #{} (take 2) (shuffled [:fill-group :geometry-group :content-group :name-group])))
                (chance 20) (assoc :remote-synced true))]
    [["set-tokens" [shape after]]]))
