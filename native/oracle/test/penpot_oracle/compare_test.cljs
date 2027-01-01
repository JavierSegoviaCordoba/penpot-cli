;; The comparer finds what is not the same, and does not complain of what is.
(ns penpot-oracle.compare-test
  (:require
   [app.common.uuid :as uuid]
   [cljs.test :refer [deftest is testing]]
   [penpot-oracle.compare :as compare]
   [penpot-oracle.ids :as ids]
   [penpot-oracle.small.all :as small]
   [penpot-oracle.sync :as sync]))

(defn- answer-of "{:data :answer} of a small case." [name]
  (let [{:keys [task files]} (small/build (first (filter #(= name (:name %)) small/cases)))]
    {:data (get-in files [(:file task) :data]) :answer (sync/run task files)}))
(defn- kinds "The kinds of difference after `f` changes the redo." [name f]
  (let [{:keys [data answer]} (answer-of name)] (set (map :kind (compare/compare-answers data answer (update answer :redo (comp vec f)))))))
(defn- in-operations [redo f] (map (fn [c] (cond-> c (:operations c) (update :operations (comp vec f)))) redo))

(deftest the-same-is-equal
  (doseq [c small/cases :let [{:keys [data answer]} (answer-of (:name c))]]
    (is (empty? (compare/compare-answers data answer answer)) (:name c))))

(deftest a-recording-is-always-the-same
  (is (= (:redo (:answer (answer-of "layers/added-two"))) (:redo (:answer (answer-of "layers/added-two"))))))

(deftest the-undo-brings-the-file-back
  (let [{:keys [data answer]} (answer-of "attributes/fill") back (sync/apply-changes (:after answer) (:undo answer))]
    (is (= (:pages-index data) (:pages-index back)))))

(deftest other-ids-are-equal
  (doseq [name ["layers/added-two" "boards/several-in-nested-groups" "boards/grid-added"]]
    (let [{:keys [data answer]} (answer-of name)
          added (distinct (keep #(when (= :add-obj (:type %)) (:id %)) (:redo answer)))
          names (zipmap added (map #(uuid/custom 5 %) (reverse (range (count added)))))]
      (is (seq added))
      (is (empty? (compare/compare-answers data answer (-> answer (update :redo ids/rename names) (update :undo ids/rename names)))) name))))

(deftest another-order-is-equal
  (testing "the operations of a change" (is (= #{} (kinds "attributes/rotated-main" #(in-operations % reverse)))))
  (testing "the copies, one after the other" (is (= #{} (kinds "layers/several-pages" #(mapcat val (reverse (group-by :page-id %))))))))

(deftest what-is-wrong-is-found
  (testing "a change is missing" (is (contains? (kinds "attributes/fill" rest) :result)))
  (testing "a change more" (is (contains? (kinds "attributes/fill" #(conj (vec %) (first %))) :changes)))
  (testing "another value" (is (contains? (kinds "attributes/fill" (fn [l] (in-operations l (partial map #(assoc % :val []))))) :result)))
  (testing "a number that is almost the same" (is (= #{:float} (kinds "attributes/moved-inside" (fn [l] (in-operations l (partial map #(cond-> % (= :x (:attr %)) (update :val + 1e-9)))))))))
  (testing "it touches the copy" (is (contains? (kinds "attributes/fill" (fn [l] (in-operations l (partial map #(dissoc % :ignore-touched))))) :result)))
  (testing "a layer in another place" (is (contains? (kinds "layers/added-first" (partial map #(cond-> % (= :add-obj (:type %)) (assoc :index 1)))) :result)))
  (testing "two new layers of the same parent, in the other order" (is (seq (kinds "layers/added-two" reverse))))
  (testing "a group is not measured again" (is (contains? (kinds "boards/copy-in-a-group" (partial remove #(= :reg-objects (:type %)))) :measured)))
  (testing "nothing at all" (is (contains? (kinds "layers/removed" (constantly [])) :result))))

(deftest the-undo-is-said-apart
  (let [{:keys [data answer]} (answer-of "attributes/fill")]
    (is (= #{:undo} (set (map :kind (compare/compare-answers data answer (assoc answer :undo []))))))))

(deftest a-difference-says-where
  (let [{:keys [data answer]} (answer-of "attributes/fill") d (first (filter #(= :result (:kind %)) (compare/compare-answers data answer (assoc answer :redo []))))]
    (is (= ["Page 1" "Card" "Back" :fills] [(:container d) (:component d) (:layer d) (:attr d)]))))

(deftest nil-is-not-absent-in-a-plain-map
  (is (contains? (kinds "attributes/fill" (fn [l] (in-operations l (partial map #(update-in % [:val 0] assoc :fill-image nil))))) :result)))
