(ns penpot-cli.history-test
  (:require
   [app.common.files.changes :as ch]
   [app.common.types.fills :as types.fills]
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

(deftest a-small-change-of-opacity-is-a-change
  (let [f (file) data (after f (set-of f :one {:opacity 0.08})) delta (fn [v] (history/delta data (ch/process-changes data [(set-of f :one {:opacity v})] false)))]
    (is (not (history/nothing? (delta 0.075))))
    (is (history/nothing? (delta 0.0802)))))

(deftest what-a-plugin-keeps-is-never-noise
  (let [f (file) data (after f (set-of f :one {:plugin-data {:shared/my-plugin {"note" "one"} :shared/myPlugin {}}}))
        cleaned (ch/process-changes data [(set-of f :one {:plugin-data {:shared/my-plugin {"note" "one"}}})] false)]
    (is (not (history/nothing? (history/delta data cleaned))) "the empty space of a plugin that went away is a change")
    (is (empty? (history/still data cleaned)) "and it is not put back")))

(deftest a-part-is-on-the-server-or-not
  (let [f (file) data (after f (set-of f :one {:opacity 0.5}) (set-of f :two {:opacity 0.5})) delta (history/delta (:data f) data)
        half (after f (set-of f :one {:opacity 0.5})) at (fn [label] #{[(example/page-id f) (example/id label)]})]
    (is (history/there? half delta (at :one)))
    (is (not (history/there? half delta (at :two))))))

(deftest the-record-of-a-job
  (let [id (history/new-id "New pay button")]
    (is (re-find #"new-pay-button$" id))
    (is (nil? (history/record id)) "a name that is kept is no write")
    (is (not= id (history/new-id "New pay button")) "another one that starts at the same moment")
    (history/put-record! {:id id :name "New pay button" :state "SAVED" :files []})
    (is (= "SAVED" (:state (history/record id))))
    (is (= [id] (map :id (history/records))))))

(deftest the-very-same-numbers-come-back
  (let [f (file) before (after f (set-of f :one {:width 19.000002})) ours (ch/process-changes before [(set-of f :one {:width 19 :opacity 0.5})] false)
        {:keys [changes conflicts]} (history/back ours (history/delta before ours))]
    (is (empty? conflicts))
    (is (= 19.000002 (:width (layer (ch/process-changes ours (vec changes) false) f :one))))))

(deftest a-file-does-not-take-the-undo-of-another
  (let [job  (fn [n file & [more]] (merge {:id (str "job-" n) :state "SAVED" :files [{:id file}]} more))
        busy (mapv #(job % "busy") (range 1 200))
        kept (fn [& first-ones] (history/kept (into (vec first-ones) busy)))]
    (testing "the only write of a quiet file stays"
      (is (contains? (kept (job "quiet" "quiet")) "job-quiet")))
    (testing "of the busy one, the last ones"
      (is (= (into #{} (map #(str "job-" %)) (range (- 200 history/most) 200)) (kept))))
    (testing "what cannot be undone takes no place"
      (is (not (contains? (kept (job "undone" "quiet" {:undone "later"})) "job-undone")))
      (is (not (contains? (kept (job "refused" "quiet" {:state "NOTHING WRITTEN"})) "job-refused"))))
    (testing "a write that goes on is never touched"
      (is (contains? (kept (job "now" "quiet" {:state "WRITING"})) "job-now")))))

(deftest a-picture-of-a-library-that-the-server-copied-is-nobody-elses-change
  (let [picture (fn [id w] (types.fills/from-plain [{:fill-opacity 1 :fill-image {:id id :name "logo" :width w :height 112 :mtype "image/png"}}]))
        a (random-uuid) b (random-uuid) f (file)
        sent (after f (set-of f :one {:fills (picture a 112)})) delta (history/delta (:data f) sent)
        saved (fn [w] (ch/process-changes sent [(set-of f :one {:fills (picture b w)})] false))]
    (is (history/as-saved? (picture a 112) (picture b 112)))
    (is (not (history/as-saved? (picture a 112) (picture b 90))) "another picture")
    (is (not (history/same? (picture a 112) (picture b 112))) "to change a picture for another one is a change")
    (testing "it goes back"
      (let [now (saved 112) {:keys [changes conflicts]} (history/back now delta)]
        (is (empty? conflicts))
        (is (history/same? (:fills (layer (:data f) f :one)) (:fills (layer (ch/process-changes now (vec changes) false) f :one))))))
    (testing "another picture that somebody put is a conflict"
      (is (= ["somebody changed it after: fills"] (map :what (:conflicts (history/back (saved 90) delta))))))))

(deftest the-data-of-plugins-goes-back-key-by-key
  (let [saved   (fn [key value] {:type :set-plugin-data :object-type :file :namespace :shared/notes :key key :value value})
        said    (fn [data] (get-in data [:plugin-data :shared/notes]))
        before  (after (file) (saved "title" "Trips") (saved "gone" "x") (saved "revision" "1"))
        ours    (ch/process-changes before [(saved "title" "Travel") (saved "gone" nil) (saved "new" "y") (saved "revision" "2")] false)
        delta   (history/delta before ours)
        back    (fn [now marks] (let [{:keys [changes conflicts]} (history/back now delta false marks)] [(said (ch/process-changes now (vec changes) false)) (map :what conflicts)]))]
    (is (= [{"title" "Trips" "gone" "x" "revision" "1"} []] (back ours nil)))
    (testing "another key that somebody wrote after stays"
      (is (= [{"title" "Trips" "gone" "x" "revision" "1" "other" "z"} []] (back (ch/process-changes ours [(saved "other" "z")] false) nil))))
    (testing "the same key is a conflict, and a mark never is"
      (let [theirs (ch/process-changes ours [(saved "title" "Journeys") (saved "revision" "3")] false)]
        (is (= ["somebody changed the data of a plugin after: notes title" "somebody changed the data of a plugin after: notes revision"] (sort-by #(re-find #"revision" %) (second (back theirs nil)))))
        (is (= ["somebody changed the data of a plugin after: notes title"] (second (back theirs (history/marks-of {:notes {:revision "9"}})))))
        (is (= "9" (get (first (back ours (history/marks-of {:notes {:revision "9"}}))) "revision")))))))

(deftest the-data-of-a-plugin-in-a-layer-goes-back
  (let [f (file) saved (fn [key value] {:type :set-plugin-data :object-type :shape :object-id (example/id :one) :page-id (example/page-id f) :namespace :notes :key key :value value})
        ours (after f (saved "click" "pay")) theirs (ch/process-changes ours [(saved "list" "trips")] false)
        {:keys [changes conflicts]} (history/back theirs (history/delta (:data f) ours))]
    (is (empty? conflicts))
    (is (= {:notes {"list" "trips"}} (:plugin-data (layer (ch/process-changes theirs (vec changes) false) f :one))))))
