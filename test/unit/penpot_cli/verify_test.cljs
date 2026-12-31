;; What `check` says of a copy that does not look as its component, although it has as many shadows or one token right.
(ns penpot-cli.verify-test
  (:require
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.example :as example :refer [after file layer set-of]]
   [penpot-cli.verify :as verify]))

(defn- faults [data f tokens rules] (:faults (verify/faults (assoc f :data data) {} tokens {} rules nil)))
(defn- shadow [value] [{:id 1 :style :drop-shadow :offset-x 0 :offset-y 4 :blur 8 :spread 0 :hidden false :color {:color value :opacity 1}}])

(deftest a-shadow-is-compared-whole
  (let [f (file) both (fn [a b] (map :attr (faults (after f (set-of f :main {:shadow (shadow a)}) (set-of f :copy {:shadow (shadow b)})) f {} {})))]
    (is (= [] (both "#000000" "#000000")))
    (is (= [:shadow] (both "#000000" "#ff0000")) "one shadow each, of another colour")))

(deftest a-colour-that-is-not-of-its-token-is-said
  (let [f (file) data (after f (set-of f :one {:fills [{:fill-color "#ff0000" :fill-opacity 1}] :applied-tokens {:fill "color.brand"}})) of (fn [value] (faults data f {"color.brand" {:type :color :resolved-value value}} {}))]
    (is (= [] (of "#ff0000")))
    (is (= ["fill is not the one of its token color.brand"] (map :what (of "#2255cc"))))))

(deftest the-letters-are-not-looked-at-without-the-fonts
  (let [f (file) words {:type "root" :children [{:type "paragraph-set" :children [{:type "paragraph" :children [{:text "Pay now" :font-id "gfont-a" :font-family "A" :font-size "14"}]}]}]}
        data (after f (set-of f :one {:type :text :content words :applied-tokens {:typography "text.body"}}))
        tokens {"text.body" {:type :typography :resolved-value {:font-family ["A"] :font-size 16}}}
        of (fn [fonts] (map :attr (:faults (verify/faults (assoc f :data data) {} tokens {} {} fonts))))]
    (is (= [] (of nil)) "who has no fonts looks at the rest")
    (is (= [:typography] (of {"a" {:id "gfont-a" :variants []}})))))

(deftest two-tokens-of-one-family-are-not-a-fault
  (let [f (file) data (after f (set-of f :main {:applied-tokens {:r1 "month.may"}}) (set-of f :copy {:applied-tokens {:r1 "month.june"}}))]
    (is (= [:token-r1] (map :attr (faults data f {} {}))))
    (is (= [] (faults data f {} {:families ["(may|june)$"]})))
    (testing "without a theme it is said for the whole file" (is (re-find #"no theme is on" (:what (verify/no-theme f)))))))
