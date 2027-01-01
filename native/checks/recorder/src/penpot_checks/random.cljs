;; Numbers that look random and are the same in every run.
(ns penpot-checks.random)

(defn from "A function that gives the next number from 0 to 1 (mulberry32)." [seed]
  (let [state (volatile! (bit-or seed 0))]
    (fn []
      (let [a (vswap! state #(bit-or (+ % 0x6D2B79F5) 0)) t (js/Math.imul (bit-xor a (unsigned-bit-shift-right a 15)) (bit-or 1 a))
            t (bit-xor (+ t (js/Math.imul (bit-xor t (unsigned-bit-shift-right t 7)) (bit-or 61 t))) t)]
        (/ (unsigned-bit-shift-right (bit-xor t (unsigned-bit-shift-right t 14)) 0) 4294967296)))))

(defn pick [next! items] (nth items (js/Math.floor (* (next!) (count items)))))
(defn chance? [next! part] (< (next!) part))
