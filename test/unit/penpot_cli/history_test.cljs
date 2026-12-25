(ns penpot-cli.history-test
  (:require
   [app.common.files.changes :as ch]
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.example :as example :refer [after file layer set-of]]
   [penpot-cli.history :as history]))

(deftest a-write-goes-back
  (let [f (file) data (after f (set-of f :one {:opacity 0.5 :name "Changed"}) (set-of f :words {:hidden true}))
        {:keys [changes conflicts]} (history/back data (history/delta (:data f) data))]
    (is (empty? conflicts))
    (is (history/exact? (ch/process-changes data (vec changes) false) (:data f)))))

(deftest what-somebody-did-after-stays
  (let [f (file) ours (after f (set-of f :one {:opacity 0.5})) delta (history/delta (:data f) ours)]
    (testing "in another place"
      (let [theirs (ch/process-changes ours [(set-of f :two {:name "Theirs"})] false) {:keys [changes conflicts]} (history/back theirs delta) end (ch/process-changes theirs (vec changes) false)]
        (is (empty? conflicts))
        (is (= "Theirs" (:name (layer end f :two))))
        (is (= (:opacity (layer (:data f) f :one)) (:opacity (layer end f :one))))))
    (testing "in the same place it is a conflict"
      (let [theirs (ch/process-changes ours [(set-of f :one {:opacity 0.7})] false)]
        (is (= ["somebody changed it after: opacity"] (map :what (:conflicts (history/back theirs delta)))))))))

(deftest a-layer-that-went-away-comes-back
  (let [f (file) data (after f {:type :del-obj :id (example/id :second) :page-id (example/page-id f)}) {:keys [changes]} (history/back data (history/delta (:data f) data))
        end (ch/process-changes data (vec changes) false)]
    (is (nil? (layer data f :two)))
    (is (history/exact? end (:data f)))))

(deftest the-short-form-says-each-layer-once
  (let [f (file) redo [(set-of f :one {:opacity 0.2}) (set-of f :one {:opacity 0.4}) (set-of f :one {:opacity 0.6 :name "Last"})]
        data (apply after f redo) short' (history/forward (:data f) (history/delta (:data f) data))]
    (is (= 1 (count short')))
    (is (history/exact? (ch/process-changes (:data f) (vec short') false) data))))

(deftest rounding-is-not-a-change
  (let [f (file) moved (fn [by] (let [s (layer (:data f) f :one)] (set-of f :one {:x (+ (:x s) by) :selrect (-> (:selrect s) (update :x + by) (update :x1 + by) (update :x2 + by)) :points (mapv #(update % :x + by) (:points s))})))
        settled (fn [data] (ch/process-changes data (history/still (:data f) data) false))
        nothing? (fn [data] (history/nothing? (history/delta (:data f) (settled data))))]
    (is (nothing? (after f (moved 0.02))))
    (is (not (nothing? (after f (moved 0.4)))))
    (testing "an opacity is not a place"
      (let [data (after f (set-of f :one {:opacity 0.30})) data' (ch/process-changes data [(set-of f :one {:opacity 0.34})] false)]
        (is (empty? (history/still data data')))
        (is (not (history/nothing? (history/delta data data'))))))))

(deftest a-part-is-on-the-server-or-not
  (let [f (file) data (after f (set-of f :one {:opacity 0.5}) (set-of f :two {:opacity 0.5})) delta (history/delta (:data f) data)
        half (after f (set-of f :one {:opacity 0.5})) at (fn [label] #{[(example/page-id f) (example/id label)]})]
    (is (history/there? half delta (at :one)))
    (is (not (history/there? half delta (at :two))))))

(deftest the-record-of-a-job
  (let [id (history/new-id "New pay button")]
    (is (re-find #"new-pay-button$" id))
    (history/put-record! {:id id :name "New pay button" :state "SAVED" :files []})
    (is (= "SAVED" (:state (history/record id))))
    (is (= [id] (map :id (history/records))))))
