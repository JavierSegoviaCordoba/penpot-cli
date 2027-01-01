;; The ids of a duplicated page.
(ns penpot-cli.page-ids-test
  (:require [app.common.uuid :as uuid] [cljs.test :refer [deftest is]] [penpot-cli.page-ids :as page-ids]))

(def board (uuid/next)) (def button (uuid/next)) (def outside (uuid/next)) (def main (uuid/next))
(def page
  {:id (uuid/next) :flows {:f {:id :f :name "Start" :starting-frame board}}
   :guides {:g {:id :g :frame-id board :position 10}}
   :plugin-data {:example {"first" (str board)}}
   :objects {uuid/zero {:id uuid/zero :parent-id uuid/zero :frame-id uuid/zero :shapes [board]}
             board     {:id board :name "Home" :parent-id uuid/zero :frame-id uuid/zero :shapes [button]}
             button    {:id button :name "Go" :parent-id board :frame-id board :shape-ref main :interactions [{:destination board :relative-to button} {:destination outside}]
                        :plugin-data {:example {"goes" (str "to " board " or " outside)}}}}})

(deftest each-layer-has-its-own-id
  (let [new (page-ids/with-new-ids page (assoc page :id (uuid/next))) named (into {} (map (juxt :name identity)) (vals (:objects new))) home (named "Home") go (named "Go")]
    (is (= 3 (count (:objects new))))
    (is (every? (fn [[id layer]] (= id (:id layer))) (:objects new)))
    (is (not-any? #{board button} (keys (:objects new))))
    (is (= [(:id home)] (get-in new [:objects uuid/zero :shapes])))
    (is (= [[(:id go)] (:id home) (:id home)] [(:shapes home) (:parent-id go) (:frame-id go)]))
    (is (= [{:destination (:id home) :relative-to (:id go)} {:destination outside}] (:interactions go)) "a link inside goes to the new layer, and one to another place stays")
    (is (= main (:shape-ref go)) "it goes on following its component")
    (is (= (str "to " (:id home) " or " outside) (get-in go [:plugin-data :example "goes"])))
    (is (= (str (:id home)) (get-in new [:plugin-data :example "first"])))
    (is (= [(:id home)] (map :starting-frame (vals (:flows new))) (map :frame-id (vals (:guides new)))))
    (is (not (contains? (:flows new) :f)))))

(deftest an-id-that-penpot-gave-stays
  (let [given (uuid/next) to (-> page (update :objects dissoc board) (assoc-in [:objects given] (assoc (get-in page [:objects board]) :id given))
                                 (assoc-in [:objects uuid/zero :shapes] [given]) (assoc-in [:objects button :parent-id] given) (assoc-in [:objects button :frame-id] given))
        new (page-ids/with-new-ids page to)]
    (is (= [given] (get-in new [:objects uuid/zero :shapes])))
    (is (= given (:destination (first (:interactions (first (filter #(= "Go" (:name %)) (vals (:objects new)))))))))))
