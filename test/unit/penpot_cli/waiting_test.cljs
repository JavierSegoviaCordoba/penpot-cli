;; A script that waits for something that never comes ends, and says for what; one that takes its time does not.
(ns penpot-cli.waiting-test
  (:require
   [cljs.test :refer [async deftest is]]
   [penpot-cli.waiting :as waiting]
   [promesa.core :as p]))

(defn- never [] (p/create (fn [_ _] nil)))
(deftest a-script-never-waits-without-end
  (async done
    (let [asked (atom []) clock #(waiting/clock {:sign (constantly 0) :asked (fn [] @asked) :sending (constantly 0)})
          was [waiting/unanswered waiting/still waiting/every] put (fn [[a b c]] (set! waiting/unanswered a) (set! waiting/still b) (set! waiting/every c))
          why (fn [promise] (p/merr (fn [e] (p/resolved (ex-message e))) promise))]
      (put [100 400 20])
      (->> (p/let [asks  (clock) _ (swap! asked conj [:create-something {}]) odd (why (waiting/in-time asks (never)))
                   quiet (why (waiting/in-time (clock) (never)))
                   slow  (let [c (clock)] (why (waiting/in-time c (waiting/during c (p/delay 900 "done")))))]
             (is (re-find #"does not exist here: create-something" odd))
             (is (re-find #"nothing has happened" quiet))
             (is (= "done" slow) "a wait that was asked for is not without end"))
           (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
           (p/fnly (fn [_ _] (put was) (done)))))))
