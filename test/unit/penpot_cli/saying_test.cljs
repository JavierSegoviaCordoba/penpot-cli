;; The words of a text in another language, with the look of each piece.
(ns penpot-cli.saying-test
  (:require
   [app.common.uuid :as uuid]
   [cljs.test :refer [deftest is]]
   [penpot-cli.saying :as saying]))

(defn- content [& paragraphs]
  {:type "root" :children [{:type "paragraph-set" :children (mapv (fn [pieces] {:type "paragraph" :key "a" :text-align "left" :children pieces}) paragraphs)}]})
(defn- lines [content] (mapv (fn [p] (mapv (juxt :text :font-weight) (:children p))) (get-in content [:children 0 :children])))

(def total (content [{:text "Total: " :font-weight "400"} {:text "12 €" :font-weight "700"}] [{:text "Pay now" :font-weight "500"}]))

(deftest each-run-has-the-look-of-its-letter
  (is (= [[["12 €" "700"] [" en total" "400"]]] (lines (saying/with-runs total [{:text "12 €" :like 7} {:text " en total" :like 0}]))))
  (is (= [[["Paga ya" "500"]]] (lines (saying/with-runs total [{:text "Paga ya" :like 12}]))) "the end of a paragraph is a letter"))

(deftest a-new-line-is-another-paragraph
  (is (= [[["Uno" "400"]] [["" "400"]] [["Dos" "400"]]] (lines (saying/with-runs total [{:text "Uno\n\nDos" :like 0}])))))

(def board (uuid/uuid "00000000-0000-8000-8000-000000000001"))
(def row (uuid/uuid "00000000-0000-8000-8000-000000000002"))
(def text (uuid/uuid "00000000-0000-8000-8000-000000000003"))
(defn- page [width & {:as more}]
  {uuid/zero {:id uuid/zero :type :frame :shapes [board]}
   board {:id board :type :frame :parent-id uuid/zero :shapes [row] :selrect {:x 0 :y 0 :width 200 :height 100}}
   row   (merge {:id row :type :frame :parent-id board :show-content true :shapes [text] :selrect {:x 10 :y 0 :width 50 :height 20}} more)
   text  {:id text :type :text :parent-id row :content total :selrect {:x 10 :y 0 :width width :height 20}}})

(deftest only-the-words-of-a-text-change
  (let [said (saying/say (assoc-in (page 40) [text :position-data] []) {text [{:text "Hola" :like 0}] row [{:text "no" :like 0}]})]
    (is (= "Hola" (saying/words-of said text)))
    (is (not (contains? (get said text) :position-data)))
    (is (= (dissoc (page 40) text) (dissoc said text)))))

(deftest a-text-does-not-fit-when-a-board-cuts-it
  (is (not (saying/does-not-fit? (page 40) (page 90) text)) "the row does not cut")
  (is (saying/does-not-fit? (page 40) (page 90 :show-content false) text))
  (is (saying/does-not-fit? (page 40) (page 195) text) "the board does")
  (is (not (saying/does-not-fit? (page 195) (page 195) text)) "it did not fit before"))

(deftest what-is-hidden-is-not-seen
  (is (saying/seen? (page 40) board text))
  (is (not (saying/seen? (page 40 :hidden true) board text)))
  (is (not (saying/seen? (page 40) row board))))
