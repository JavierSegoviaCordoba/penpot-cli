;; A file of a job that waits on disk is written as if it had waited in memory.
(ns penpot-cli.rests-test
  (:require
   [app.common.files.changes :as ch]
   [cljs.test :refer [async deftest is]]
   [penpot-cli.example :as example :refer [file layer set-of]]
   [penpot-cli.fake-server :as fake]
   [penpot-cli.guard :as guard]
   [penpot-cli.history :as history]
   [penpot-cli.resting :as resting]
   [penpot-cli.rests :as rests]
   [penpot-cli.work :as work]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

(deftest it-is-made-again-only-when-it-is-needed
  (let [times (atom 0) data {:pages [1]} f (resting/resting {:id "a" :name "Screens" :data data} (fn [] (swap! times inc) {:pages [1]}))]
    (is (= ["a" "Screens" nil :none] [(:id f) (:name f) (:other f) (get f :other :none)]))
    (is (= data (:data f)))
    (is (= [1] (get-in f [:data :pages])))
    (is (zero? @times) "what somebody still has is not made again")
    (is (= {:id "a" :name "New" :data data} (resting/whole (assoc f :name "New"))))
    (is (= {:id "a" :name "Screens" :data 2} (assoc f :data 2)))))

(defn- job [w id] {:file (get-in w [:first id]) :now (get-in w [:now id]) :redo (get-in w [:redo id]) :ahead (get-in w [:ahead id])})
(defn- finish [jobs & [opts]] (->> (write/finish jobs (merge {:dry true} opts)) (p/merr (fn [e] (p/resolved (ex-data e))))))

(defn- both "The answer of a write with the file in memory and with it at rest, for these changes." [changes f]
  (let [f (or f (file)) there (fake/start f) f (:file @there) id (:id f) w (work/put-in {} f (apply example/after f changes) changes {})]
    (fake/with there {}
      (fn [] (p/let [rested (rests/rest! w id) in-memory (finish [(job w id)]) at-rest (finish [(job rested id)])] {:f f :w w :rested rested :in-memory in-memory :at-rest at-rest})))))

(defn- check [done work] (->> (work) (p/merr (fn [e] (is (nil? e)) (p/resolved nil))) (p/fnly (fn [_ _] (rests/end!) (done)))))

(deftest the-same-is-sent
  (async done
    (check done
           (fn [] (p/let [f (file) {:keys [w rested in-memory at-rest]} (both [(set-of f :one {:name "New" :opacity 0.5})] f) id (:id f)]
                    (is (resting/resting? (get-in rested [:now id])))
                    (is (= 1 (count (:sends at-rest))))
                    (is (= in-memory at-rest))
                    (resting/forget!)
                    (is (= "New" (:name (layer (get-in rested [:now id :data]) f :one))))
                    (is (history/exact? (get-in w [:now id :data]) (get-in rested [:now id :data])))
                    (is (some? (rests/report-of rested id)))
                    (is (nil? (rests/report-of (work/put-in rested f (get-in rested [:now id :data]) [(set-of f :two {:name "More"})] {}) id)) "with other changes it is looked at again"))))))

(deftest the-guard-finds-the-same
  (async done
    (check done
           (fn [] (p/let [f (file) {:keys [in-memory at-rest]} (both [(set-of f :words {:hidden true})] f)]
                    (is (= 1 (count (:problems at-rest))))
                    (is (= in-memory at-rest)))))))

(deftest what-changes-nothing-is-not-sent
  (async done
    (check done
           (fn [] (p/let [f (file) {:keys [in-memory at-rest]} (both [(set-of f :one {:name (:name (layer (:data f) f :one))})] f)]
                    (is (empty? (:sends at-rest)))
                    (is (= in-memory at-rest)))))))

(deftest what-is-at-rest-is-saved-and-read-back
  (async done
    (check done
           (fn [] (let [f (file) there (fake/start f) f (:file @there) id (:id f) changes [(set-of f :one {:name "New"})] w (work/put-in {} f (apply example/after f changes) changes {})]
                    (fake/with there {}
                      (fn [] (p/let [rested (rests/rest! w id) _ (resting/forget!) out (write/finish [(job rested id)] {:allow guard/kinds})]
                               (is (= "SAVED" (:state out)))
                               (is (= (dissoc (layer (ch/process-changes (:data f) changes false) f :one) :modified-at) (dissoc (layer (fake/data-of there) f :one) :modified-at)))))))))))
