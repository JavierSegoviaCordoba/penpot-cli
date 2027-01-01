;; What a copy loses with another component.
(ns penpot-cli.related-test
  (:require [cljs.test :refer [deftest is testing]] [penpot-cli.related :as related]))

(defn- one "A layer of a copy and the one that it follows." [id now main] {:place {:now (merge {:id id :type :path} now) :main (merge {:id :main :type :path} main)}})
(def line {:strokes [{:stroke-color "#111111" :stroke-opacity 1}]})
(def red {:strokes [{:stroke-color "#ff0000" :stroke-opacity 1}]})

(deftest the-tokens-of-the-copy
  (let [was (one :old (assoc red :applied-tokens {:stroke-color "color.error"}) line)]
    (testing "its value is there and the token is not"
      (is (= {:stroke-color {:token "color.error" :put? false}} (get-in (related/lost was (one :new red line)) [:new :tokens]))))
    (testing "its value went too"
      (is (= {:stroke-color {:token "color.error" :put? true}} (get-in (related/lost was (one :new line line)) [:new :tokens]))))
    (testing "nothing is lost, or the new component says another thing"
      (is (empty? (related/lost was (one :new (assoc red :applied-tokens {:stroke-color "color.error"}) line))))
      (is (empty? (related/lost was (one :new line (assoc line :applied-tokens {:stroke-color "color.text"}))))))
    (testing "the token is of the component, and not of the copy"
      (is (empty? (related/lost (one :old (assoc red :applied-tokens {:stroke-color "color.error"}) (assoc red :applied-tokens {:stroke-color "color.error"})) (one :new line line)))))))

(deftest the-data-of-a-plugin
  (let [was (one :old {:plugin-data {:example {"text" "Hello" "same" "a"}}} {:plugin-data {:example {"same" "a"}}})]
    (is (= {:example {"text" "Hello"}} (get-in (related/lost was (one :new {} {})) [:new :data])))
    (is (empty? (related/lost was (one :new {:plugin-data {:example {"text" "Hello"}}} {}))))
    (is (empty? (related/lost was {:another-place (:place (one :new {} {}))})) "a layer that the new one does not have")))

(deftest the-order-of-the-component
  (let [objects {:a {:id :a :of :main-a} :b {:id :b :of :main-b} :own {:id :own}} main-of (fn [s] (when (:of s) {:id (:of s)}))
        odd     (fn [kids] (related/out-of-order (one :copy {:shapes kids} {:shapes [:main-a :main-b]}) objects main-of))]
    (is (= {:copy [:a :b]} (odd [:b :a])))
    (is (empty? (odd [:a :b])))
    (is (empty? (odd [:b :own :a])) "one without a place in the component: nothing says where it goes")))
