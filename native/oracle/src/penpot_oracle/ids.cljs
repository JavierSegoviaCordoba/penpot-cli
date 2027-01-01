;; What Penpot takes at random or from the clock, made the same in every run.
(ns penpot-oracle.ids
  (:require
   [app.common.time :as ct]
   [app.common.types.fills.impl :as fills]
   [app.common.types.path.impl :as path]
   [app.common.uuid :as uuid]
   [cuerdas.core :as str]))

(def ^:private counter (atom 0))

(defn- numbered [prefix n] (uuid/uuid (str prefix (.padStart (.toString n 16) 12 "0"))))

(defn fixed!
  "From now every new id is `prefix` and a number, from 1, and the clock says `now` (ms). `prefix` is an id without its last 12 digits."
  [prefix now]
  (reset! counter 0)
  (set! uuid/next (fn [] (numbered prefix (swap! counter inc))))
  (set! ct/now (fn [] (js/Date. now))))

(def added-prefix "The ids of the layers that a recorded sync adds." "ffffffff-ffff-8fff-8fff-")
(defn added "The n-th new layer, from 1." [n] (numbered added-prefix n))

(def ^:private slot "swap-slot-")
(defn- rename-keyword [k names]
  (if (str/starts-with? (name k) slot)
    (if-let [id (get names (uuid/uuid (subs (name k) (count slot))))] (keyword (str slot id)) k)
    k))

(defn rename
  "`x` with other ids, wherever they are. `names`: {id id}."
  [x names]
  (letfn [(walk [x]
            (cond
              (uuid? x) (get names x x)
              (keyword? x) (rename-keyword x names)
              (or (fills/fills? x) (path/path-data? x)) x
              (record? x) (reduce (fn [r [k v]] (let [v' (walk v)] (if (identical? v v') r (assoc r k v')))) x x)
              (map? x) (into (empty x) (map (fn [[k v]] [(walk k) (walk v)])) x)
              (set? x) (into (empty x) (map walk) x)
              (vector? x) (into (empty x) (map walk) x)
              (sequential? x) (doall (map walk x))
              :else x))]
    (if (empty? names) x (walk x))))
