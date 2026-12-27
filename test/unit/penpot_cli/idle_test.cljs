;; A program without work does not keep the memory of the computer.
(ns penpot-cli.idle-test
  (:require
   ["node:fs" :as fs]
   ["node:os" :as os]
   ["node:path" :as path]
   [cljs.test :refer [async deftest is testing]]
   [penpot-cli.idle :as idle]
   [promesa.core :as p]))

(def ^:private no (constantly false))
(def ^:private yes (constantly true))
(defn- over? [quiet & {:as said}] (idle/over? quiet (merge {:limit 1000 :calm 100 :busy? no :old? no :short? no} said)))

(deftest it-ends-sooner-when-its-memory-is-needed-or-nobody-can-call-it
  (is (= [false true] [(over? 999) (over? 1000)]))
  (is (= [false true] [(over? 99 :short? yes) (over? 100 :short? yes)]))
  (is (= [false true] [(over? 99 :old? yes) (over? 100 :old? yes)]))
  (testing "never in the middle of a command" (is (false? (over? 1e9 :busy? yes :old? yes :short? yes))))
  (testing "one that was asked to stay, stays" (is (false? (over? 1e9 :limit 0 :old? yes :short? yes)))))

(deftest another-build-is-another-one
  (let [dir (fs/mkdtempSync (path/join (os/tmpdir) "penpot-cli-idle-")) code (path/join dir "program.js")]
    (fs/writeFileSync code "1")
    (let [other? (idle/another-build code)]
      (is (false? (other?)))
      (fs/utimesSync code 1 1)
      (is (true? (other?)))
      (fs/rmSync dir #js {:recursive true})
      (is (true? (other?)) "it is being built"))))

(deftest while-it-works-it-stays
  (async done
    (let [last (atom (js/Date.now)) ends (atom 0) busy (atom true)]
      (idle/watch! last #(swap! ends inc) {:every 5 :limit 5000 :calm 60 :busy? #(deref busy) :old? no :short? yes})
      (->> (p/delay 200)
           (p/fmap (fn [_] (is (zero? @ends)) (reset! busy false)))
           (p/mcat (fn [_] (p/delay 200)))
           (p/fmap (fn [_] (is (= 1 @ends) "once") (done)))))))
