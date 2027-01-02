;; What the program in Rust does not know how to do, in the middle of a job of several files: all of it is said at once, and no file is written.
(ns penpot-cli.lacking-test
  (:require
   [cljs.test :refer [async deftest is]]
   [penpot-cli.fake-job :as fake :refer [id layer]]
   [promesa.core :as p]))

(def ^:private files (mapv (fn [n] {:id (id n) :name (str "Screens " n)}) (range 1 5)))
(defn- change [n] {:piece (str "piece " n) :file (id n) :do "ops" :ops [{:op "set" :id (layer 11) :opacity 1}]})
(def ^:private pieces (mapv change (range 1 5)))
(defn- lacks? [named _] (when (#{"piece 2" "piece 4"} named) {:engine {:name "rust" :lacks "learn"}}))

(defn- nothing-written [{:keys [error data states saved tried records]}]
  (is (= "2 of 4 pieces cannot be done: piece 2, piece 4" error) "not only the first one")
  (is (= "learn" (:lacks data)))
  (is (= "NOTHING WRITTEN" (:state data)))
  (is (= ["good" "bad" "good" "bad"] (map second states)))
  (is (nil? saved))
  (is (= #{"piece 1" "piece 2" "piece 3" "piece 4"} (set tried)))
  (is (= ["NOTHING WRITTEN"] (map :state records))))

(defn- check [done opts f] (->> (fake/run files pieces opts) (p/fmap f) (p/merr (fn [e] (is (nil? e)) (p/resolved nil))) (p/fnly (fn [_ _] (done)))))

(deftest nothing-of-the-job-is-written (async done (check done {:fails? lacks?} nothing-written)))

(deftest nor-what-does-not-need-it
  (async done
    (check done {:fails? lacks? :independent true}
           (fn [{:keys [data states saved]}]
             (is (nil? saved) "`independent` is for a piece that is wrong, not for an engine that has to learn")
             (is (= "learn" (:lacks data)))
             (is (= ["good" "bad" "good" "bad"] (map second states)))))))
