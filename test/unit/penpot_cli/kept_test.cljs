(ns penpot-cli.kept-test
  (:require
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.kept :as kept]))

(def ^:private asked {[:icon :width] "size.md" [:icon :height] "size.md"})
(defn- after [asked op now & {:as more}] (kept/after asked {:op op} (merge {:named #{} :inside? (constantly false) :tokens-of now :given {}} more)))

(deftest what-an-operation-asks-for-is-kept-in-mind
  (is (= asked (after {} "set" {:icon {:width "size.md" :height "size.md"}} :named #{:icon} :given {:width "size.md" :height "size.md"})))
  (is (= {[:icon :width] "size.lg" [:icon :height] "size.md"} (after asked "set" {:icon {:width "size.lg" :height "size.md"}} :named #{:icon} :given {:width "size.lg"})) "the last one wins"))

(deftest a-token-that-another-operation-takes-off-is-lost
  (let [now {:icon {:width "size.md"}} left (after asked "layout" now :named #{:row})]
    (is (= asked left))
    (is (= [[[:icon :height] "size.md"]] (kept/lost left now)))))

(deftest what-is-taken-off-on-purpose-is-not-lost
  (let [now {:icon {:width "size.md"}} one {[:icon :width] "size.md"}]
    (is (= one (after asked "set" now :named #{:icon})) "a height by hand in the same layer")
    (is (= one (after asked "reset" now :named #{:row} :inside? #{:icon})) "the copy that it is in is put back")
    (is (= asked (after asked "layout" now :named #{:row} :inside? #{:icon})) "a layout does not remake what is inside")
    (is (= one (after asked "theme" now)))))

(deftest a-layer-that-is-not-there-has-lost-nothing
  (testing "it was removed" (is (= [] (kept/lost asked {})))))
