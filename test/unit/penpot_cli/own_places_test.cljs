;; Where a piece of a copy goes in its frame after an update.
(ns penpot-cli.own-places-test
  (:require [cljs.test :refer [deftest is testing]] [penpot-cli.own-places :as own-places]))

(defn- box [x y width height] {:x x :y y :width width :height height})
(def main-frame {:id :main-frame :type :frame :selrect (box 1000 0 200 200)})
(defn- main "The layer of the component, 20 from the corner of its frame." [constraint]
  (with-meta {:id :main-piece :type :path :parent-id :main-frame :constraints-h constraint :constraints-v constraint :selrect (box 1020 20 160 160)} {:container {:objects {:main-frame main-frame}}}))
(defn- page "A frame of 220 at `top`, and its piece at `y`." [top y constraint more]
  {:frame {:id :frame :type :frame :shape-ref :main-frame :selrect (box 0 top 220 220)}
   :piece (merge {:id :piece :type :path :parent-id :frame :shape-ref :main-piece :constraints-h constraint :constraints-v constraint :selrect (box 30 y 160 160)} more)})
(defn- place [was now constraint asked] (:y (get (own-places/moved was now (constantly (main constraint)) asked) :piece)))

(deftest a-piece-goes-with-its-frame
  (testing "in the middle: the frame went up 60 and the piece 130"
    (is (= 170 (place (page 200 230 :center {}) (page 140 100 :center {}) :center #{}))))
  (testing "at the corner of the component, or at the other one"
    (is (= 160 (place (page 200 220 :left {}) (page 140 100 :left {}) :left #{})))
    (is (= 180 (place (page 200 240 :right {}) (page 140 100 :right {}) :right #{}))))
  (testing "nothing to do when it went with it, or nothing moved"
    (is (nil? (place (page 200 230 :center {}) (page 140 170 :center {}) :center #{})))
    (is (nil? (place (page 200 230 :center {}) (page 200 230 :center {}) :center #{}))))
  (testing "one whose size is the one of the frame is for who gives it that size"
    (is (nil? (place (page 200 230 :scale {}) (page 140 100 :scale {}) :scale #{})))))

(deftest a-place-of-its-own-is-kept
  (let [touched {:touched #{:geometry-group}}]
    (is (= 191 (place (page 200 251 :center touched) (page 140 251 :center touched) :center #{})) "it stayed on the page while its frame went away")
    (is (nil? (place (page 200 251 :center touched) (page 200 280 :center touched) :center #{:piece})) "somebody moved it on purpose")))
