;; Somebody else saves the same file at the same time: whether all of ours is there, whatever they did in other places.
(ns penpot-cli.together-test
  (:require
   [app.common.files.changes :as ch]
   [app.common.types.tokens-lib :as ctob]
   [app.common.uuid :as uuid]
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.example :as example :refer [after file set-of]]
   [penpot-cli.history :as history]
   [penpot-cli.together :as together]))

(defn- missing "What is missing of `ours` in a file that only has `there`." [f ours there]
  (mapv last (together/missing (history/delta (:data f) (apply after f ours)) (apply after f there))))

(def ^:private set-id (uuid/next))
(defn- tokens "The change that leaves a library with one set and these tokens, {name value}." [m]
  {:type :set-tokens-lib
   :tokens-lib (reduce (fn [lib [n v]] (ctob/add-token lib set-id (ctob/make-token :id (uuid/uuid (str "3f1c0000-0000-8000-8000-00000000000" (count n))) :name n :type :spacing :value v)))
                       (ctob/add-set (ctob/make-tokens-lib) (ctob/make-token-set :id set-id :name "core")) m)})
(defn- colour [n value] {:type :add-color :color {:id (uuid/uuid (str "3f1c0000-0000-8000-8000-0000000000" n)) :name (str "Colour " n) :color value :opacity 1}})
(defn- board [f name]
  (let [id (uuid/next)]
    {:type :add-obj :id id :page-id (example/page-id f) :frame-id uuid/zero :parent-id uuid/zero :obj (assoc (example/layer (:data f) f :first) :id id :name name :shapes [])}))

(deftest what-is-of-no-layer-is-missed
  (let [f (file) theirs (set-of f :two {:name "Theirs"})]
    (is (= [:tokens-lib] (missing f [(tokens {"a" "8"})] [theirs])))
    (is (= [:colors] (missing f [(colour "01" "#2255cc")] [theirs])))
    (is (= [:page] (missing f [{:type :mod-page :id (example/page-id f) :name "Ours"}] [theirs])))
    (is (= [:page :order-of-pages] (missing f [{:type :add-page :id (uuid/next) :name "Ours"}] [theirs])))))

(deftest the-two-changes-are-there
  (let [f (file)]
    (doseq [[what ours theirs] [["two layers" [(set-of f :one {:opacity 0.5})] [(set-of f :two {:name "Theirs"})]]
                                ["two attributes of a layer" [(set-of f :one {:opacity 0.5})] [(set-of f :one {:name "Theirs"})]]
                                ["two boards on the page" [(board f "Ours")] [(board f "Theirs")]]
                                ["two colours" [(colour "01" "#2255cc")] [(colour "02" "#ffffff")]]]]
      (testing what
        (is (= [] (missing f ours (concat ours theirs))))
        (is (seq (missing f ours theirs)))))
    (testing "two tokens of a set"
      (is (= [] (missing f [(tokens {"a" "8"})] [(tokens {"a" "8" "bb" "16"})])))
      (is (= [:tokens-lib] (missing f [(tokens {"a" "8"})] [(tokens {"a" "4" "bb" "16"})]))))))

(deftest ours-with-another-value-is-missed
  (let [f (file)]
    (is (= [[:opacity]] (missing f [(set-of f :one {:opacity 0.5})] [(set-of f :one {:opacity 0.7})])))
    (is (= [:extra] (remove vector? (missing f [{:type :del-obj :id (example/id :one) :page-id (example/page-id f)}] []))))
    (is (= [] (together/missing (history/delta (:data f) (:data f)) (ch/process-changes (:data f) [(set-of f :two {:name "Theirs"})] false))))))
