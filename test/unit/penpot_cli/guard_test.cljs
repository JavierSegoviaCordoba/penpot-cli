(ns penpot-cli.guard-test
  (:require
   [app.common.test-helpers.compositions :as tho]
   [app.common.test-helpers.files :as thf]
   [app.common.test-helpers.ids-map :as thi]
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.example :refer [after file id layer page-id set-of]]
   [penpot-cli.guard :as guard]
   [penpot-cli.seen :as seen]))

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

(defn- with-a-hidden-swapped-piece
  "A chip with a hidden icon, and a copy of it whose icon was swapped: the only thing that it has of its own is the mark of its place."
  []
  (thi/reset-idmap!)
  (let [f     (-> (thf/sample-file :file) (tho/add-nested-component-with-copy :icon :icon-main :icon-child :chip :chip-main :place :copy))
        f     (assoc f :data (after f (set-of f :place {:hidden true})))
        piece (first (:shapes (layer (:data f) f :copy)))]
    [(update-in f [:data :pages-index (page-id f) :objects piece] assoc :hidden true :shape-ref (id :icon-main) :touched #{(keyword (str "swap-slot-" (id :place)))}) piece]))
(defn- shown [f piece] (update-in f [:data :pages-index (page-id f) :objects piece] dissoc :hidden))

(deftest a-swapped-piece-that-was-hidden-does-not-come-back-in-silence
  (let [[f piece] (with-a-hidden-swapped-piece) f' (shown f piece) said (fn [f' & [asked]] (map (juxt :kind :what) (guard/problems f f' {(:id f) f'} asked)))]
    (is (= [[:hidden "it is shown"]] (said f')))
    (is (empty? (said f' {piece #{:hidden}})))
    (testing "with the layer of its place it may"
      (is (empty? (filter #(= (str piece) (:id %)) (guard/problems f (assoc f' :data (after f' (set-of f' :place {:hidden false}))) {(:id f) (assoc f' :data (after f' (set-of f' :place {:hidden false})))} {(id :place) #{:hidden}})))))))

(deftest what-is-written-in-a-copy-is-said
  (let [[f] (with-a-hidden-swapped-piece)
        copy (id :copy)
        with (fn [m] (assoc f :data (update-in (:data f) [:pages-index (page-id f) :objects copy] merge m)))
        said (fn [f'] (map :kind (guard/problems f f' {(:id f) f'} nil)))]
    (testing "Penpot marks what somebody writes in a copy, and not what comes from its component"
      (is (= [:hidden] (said (with {:hidden true :touched #{:visibility-group}}))))
      (is (empty? (said (with {:hidden true}))))
      (is (= [:names] (said (with {:name "Other" :touched #{:name-group}}))))
      (is (empty? (said (with {:name "Other"})))))))

(deftest what-an-update-took-out-of-its-place
  (let [[f piece] (with-a-hidden-swapped-piece) f' (shown f piece)]
    (is (empty? (seen/out-of-place (:data f) f {(:id f) f})))
    (is (= {piece {:page (page-id f) :own {:hidden true} :size {} :tokens {}}} (seen/out-of-place (:data f) f' {(:id f) f'})))
    (testing "it follows the layer of its place, not what it was"
      (let [now (assoc f' :data (after f' (set-of f' :place {:hidden false})))]
        (is (not (get-in (seen/out-of-place (:data f) now {(:id f) now}) [piece :own :hidden])))))
    (testing "the token of its margin is of its place too"
      (let [with (fn [f data tokens] (update-in data [:pages-index (page-id f) :objects piece] assoc :applied-tokens tokens))
            was  (with f (:data f) {:m1 "space.xs" :fill "color.text"}) now (assoc f :data (with f (:data f) {}))]
        (is (= {:m1 "space.xs"} (get-in (seen/out-of-place was now {(:id f) now}) [piece :tokens])))))))
