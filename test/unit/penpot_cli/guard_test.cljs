(ns penpot-cli.guard-test
  (:require
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.example :refer [after file id page-id set-of]]
   [penpot-cli.guard :as guard]))

(defn- kinds [f data & [asked]] (let [f' (assoc f :data data)] (map :kind (guard/problems f f' {(:id f) f'} asked))))
(defn- gone [f label] {:type :del-obj :id (id label) :page-id (page-id f)})

(deftest what-nobody-asked-for-is-said
  (let [f (file)]
    (is (= [:hidden] (kinds f (after f (set-of f :one {:hidden true})))))
    (is (= [:names] (kinds f (after f (set-of f :one {:name "Other"})))))
    (is (= [:layers] (kinds f (after f (gone f :one)))))
    (testing "what was asked is not"
      (is (empty? (kinds f (after f (set-of f :one {:hidden true})) {(id :one) #{:hidden}}))))
    (testing "nothing is said of an attribute that loses nothing"
      (is (empty? (kinds f (after f (set-of f :one {:opacity 0.5}))))))))

(deftest a-narrow-permission-lets-go-only-that
  (let [f (file) f (assoc f :data (after f (set-of f :first {:name "Old banner"}))) f' (assoc f :data (after f (gone f :first))) all (guard/problems f f' {(:id f) f'} nil)]
    (is (seq all))
    (is (every? #(guard/allowed? #{(keyword "layers:Old banner")} %) all))
    (is (not-any? #(guard/allowed? #{(keyword "layers:New banner")} %) all))))

(deftest unknown-permissions
  (is (guard/known? :texts))
  (is (guard/known? (keyword "content:Sample text")))
  (is (not (guard/known? :everything))))
