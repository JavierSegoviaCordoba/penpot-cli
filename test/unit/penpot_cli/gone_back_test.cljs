;; A file that went back after it took a library has its changes still to take.
(ns penpot-cli.gone-back-test
  (:require
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.gone-back :as gone-back]))

(def ^:private taken (js/Date. "2030-01-01T10:00:00Z"))
(defn- record [at m] (merge {:state "SAVED" :at at :files [{:id "one"} {:id "two"}]} m))

(deftest what-went-back-has-the-library-to-take
  (testing "an undo and a restore after the date"
    (is (gone-back/since? [(record "2030-01-01T11:00:00.000Z" {:undoes "a"})] "one" taken))
    (is (gone-back/since? [(record "2030-01-01T11:00:00.000Z" {:restored true})] "two" taken)))
  (testing "a write that went back once its libraries were marked"
    (let [back {:state "ROLLED BACK" :back "2030-01-01T11:00:00.000Z" :files [{:id "one" :state "as before"} {:id "two" :state "not yet"}]}]
      (is (gone-back/since? [(record "2030-01-01T09:00:00.000Z" back)] "one" taken))
      (is (not (gone-back/since? [(record "2030-01-01T09:00:00.000Z" back)] "two" taken)))))
  (testing "what does not put the file back after it"
    (is (not (gone-back/since? [(record "2030-01-01T09:00:00.000Z" {:undoes "a"})] "one" taken)) "it took the library again")
    (is (not (gone-back/since? [(record "2030-01-01T11:00:00.000Z" {})] "one" taken)) "any other write")
    (is (not (gone-back/since? [(record "2030-01-01T11:00:00.000Z" {:undoes "a" :state "ROLLED BACK"})] "one" taken)) "an undo that was not saved")
    (is (not (gone-back/since? [(record "2030-01-01T11:00:00.000Z" {:undoes "a"})] "three" taken)) "another file")))
