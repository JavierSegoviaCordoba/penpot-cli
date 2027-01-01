;; Any value of a file as plain data that can be compared: without records, binary forms nor ids of its own.
(ns penpot-oracle.plain
  (:require
   [app.common.types.fills.impl :as fills]
   [app.common.types.path.impl :as path]
   [app.common.types.tokens-lib :as ctob]
   [app.common.types.tokens-status :as ctos]
   [clojure.datafy :refer [datafy]]
   [linked.map :refer [LinkedMap]]
   [penpot-oracle.ids :as ids]))

(defn plain
  "`names`: {id id}, for the layers that each engine gives its own id. A binary one says that it is, as Penpot does not take it as equal to a list.
  A record always has its fields, so there nil is the same as absent; in a plain map it is not, as Penpot does not take a file with some of them."
  [x names]
  (letfn [(entries [x] (into {} (comp (if (record? x) (filter #(some? (val %))) identity) (map (fn [[k v]] [(go k) (go v)]))) x))
          (go [x]
            (cond
              (number? x) (if (js/isNaN x) :not-a-number x)
              (or (string? x) (nil? x) (boolean? x)) x
              (or (uuid? x) (keyword? x)) (ids/rename x names)
              (fills/fills? x) {:fills (mapv go (seq x))}
              (path/path-data? x) {:path (mapv go (seq x))}
              (inst? x) {:ms (inst-ms x)}
              (or (instance? ctob/TokensLib x) (instance? ctob/TokenSet x) (ctos/tokens-status? x)) (go (datafy x))
              (instance? LinkedMap x) {:in-order (mapv go (keys x)) :entries (entries x)}
              (map? x) (entries x)
              (set? x) (into #{} (map go) x)
              (sequential? x) (mapv go x)
              :else x))]
    (go x)))

(defn- near? [a b] (and (number? a) (number? b) (<= (abs (- a b)) (* 1e-6 (max 1 (abs a) (abs b))))))

(defn differences
  "Where two plain values are not the same: [{:path :expected :actual :near}]. `:near`: both are numbers and almost the same. What is not there is :absent."
  ([a b] (differences [] a b))
  ([path a b]
   (cond
     (or (identical? a b) (= a b)) nil
     (and (map? a) (map? b)) (mapcat (fn [k] (differences (conj path k) (get a k :absent) (get b k :absent))) (distinct (concat (keys a) (keys b))))
     (and (vector? a) (vector? b) (= (count a) (count b))) (mapcat (fn [i] (differences (conj path i) (nth a i) (nth b i))) (range (count a)))
     :else [{:path path :expected a :actual b :near (near? a b)}])))
