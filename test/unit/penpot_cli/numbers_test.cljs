(ns penpot-cli.numbers-test
  (:require
   [cljs.test :refer [deftest is]]
   [penpot-cli.example :refer [file layer]]
   [penpot-cli.numbers :as numbers]))

(deftest only-the-rounding-of-the-renderer-is-taken-off
  (is (= 143 (numbers/clean 142.99998)))
  (is (= 142.9 (numbers/clean 142.9)))
  (let [f (file) s (layer (:data f) f :one)]
    (is (identical? s (numbers/clean-shape s)))
    (is (= 40 (get-in (numbers/clean-shape (assoc-in s [:selrect :width] 39.99999)) [:selrect :width])))))
