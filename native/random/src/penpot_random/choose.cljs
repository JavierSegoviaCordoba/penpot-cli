;; What is always the same for a seed: numbers, choices and maps in any order.
(ns penpot-random.choose
  (:require
   [app.common.uuid :as uuid]))

(def ^:private state (volatile! 1))
(defn seed! [n] (vreset! state (bit-or (* n 7919) 0)))
(defn below "mulberry32" [n]
  (let [a (bit-or (+ @state 0x6D2B79F5) 0) _ (vreset! state a)
        t (js/Math.imul (bit-xor a (unsigned-bit-shift-right a 15)) (bit-or 1 a))
        t (bit-xor (+ t (js/Math.imul (bit-xor t (unsigned-bit-shift-right t 7)) (bit-or 61 t))) t)
        r (unsigned-bit-shift-right (bit-xor t (unsigned-bit-shift-right t 14)) 0)]
    (mod r n)))
(defn one-of [v] (nth v (below (count v))))
(defn chance [percent] (< (below 100) percent))
(defn shuffled [v] (loop [v (vec v) out []] (if (seq v) (let [i (below (count v))] (recur (into (subvec v 0 i) (subvec v (inc i))) (conj out (nth v i)))) out)))
(defn times [lo hi f] (vec (repeatedly (+ lo (below (inc (- hi lo)))) f)))

(defn id [n] (uuid/uuid (str "0000000" n "-0000-4000-8000-00000000000" n)))
(def libraries [(id 1) (id 1) (id 1) (id 2)])
(def assets [(id 3) (id 4) (id 5) (id 6) (id 7) (id 8)])
(defn maybe [m percent f] (if (chance percent) (f m) m))

(def extra [:zz-1 :zz-2 :zz-3 :zz-4 :zz-5 :zz-6 :zz-7 :zz-8 :zz-9 :other-1 :other-2])
(defn mixed "The entries of a map in any order, often with some more that take it over the limit of a small map." [m]
  (into {} (shuffled (into (vec m) (when (chance 35) (map (fn [k] [k (one-of [1 nil "x"])]) (take (inc (below 9)) (shuffled extra))))))))
(defn mix [& ms] (into {} (shuffled (into [] cat ms))))
(defn library "{id asset}, seldom nothing." [f] (if (chance 3) (one-of [nil {}]) (into {} (map (fn [id] [id (f id)])) (drop (below 3) (shuffled assets)))))
