(ns penpot-cli.repairs-test
  (:require
   [cljs.test :refer [deftest is]]
   [penpot-cli.fixes :as fixes]
   [penpot-cli.repairs :as repairs]))

(def ^:private a "3f1c0000-0000-8000-8000-00000040cbdd")
(defn- write [key value] {:do "ops" :file "file" :ops [{:op "plugin-data" :namespace "notes" :key key :value value}]})
(def ^:private all
  (fixes/with-ids [{:base "auto" :layer-id a :fix "Do it" :piece (write "x" "1")}
                   {:base "twice" :layer-id a :proposals [{:fix "Keep a" :piece (write "x" "2")} {:fix "Keep b" :piece (write "y" "3")}]}
                   {:base "single" :layer-id a :proposals [{:fix "Use a" :piece (write "z" "1")}]}
                   {:base "person" :layer-id a :problem "Nobody knows"}]))
(defn- why [f] (try (f) nil (catch :default e (ex-message e))))

(deftest only-what-has-one-right-answer-is-fixed-alone
  (is (= ["Do it"] (map :fix (repairs/chosen all nil)))))

(deftest a-proposal-is-chosen-by-its-number
  (is (= ["Keep b"] (map :fix (repairs/chosen all ["twice:2"]))))
  (is (= ["Use a"] (map :fix (repairs/chosen all ["single"]))) "alone it needs no number")
  (is (re-find #"has 2 proposals, say which one: twice:1 \(Keep a\)" (why #(repairs/chosen all ["twice"]))))
  (is (re-find #"only one of its proposals" (why #(repairs/chosen all ["twice:1" "twice:2"]))))
  (is (re-find #"has no fix" (why #(repairs/chosen all ["person"]))))
  (is (re-find #"there is no fault" (why #(repairs/chosen all ["twice:3"])))))

(deftest a-fault-that-goes-away-does-not-pay-for-a-new-one
  (let [fault (fn [id attr] {:id id :kind :own :attr attr})]
    (is (= [(fault "b" :fill)] (repairs/added [(fault "a" :fill)] [(fault "b" :fill)])))
    (is (= [] (repairs/added [(fault "a" :fill) (fault "b" :fill)] [{:id "a" :kind "own" :attr "fill"}])))))

(deftest two-fixes-do-not-write-over-each-other
  (is (re-find #"\(x\), so they go one after the other: auto, twice:1" (why #(repairs/same-place! (repairs/chosen all ["auto" "twice:1"])))))
  (is (nil? (why #(repairs/same-place! (repairs/chosen all ["auto" "twice:2"]))))))
