;; Two engines that did the same job leave equal files, whatever ids they give; and nothing but what the server writes is left out.
(ns penpot-oracle.files-test
  (:require
   [app.common.time :as ct]
   [app.common.uuid :as uuid]
   [cljs.test :refer [deftest is]]
   [penpot-oracle.files :as files]
   [penpot-oracle.ids :as ids]
   [penpot-oracle.small.all :as small]
   [penpot-oracle.sync :as sync]))

(defn- done "{:before :after :file} of a small case, as files." [name]
  (let [{:keys [task files]} (small/build (first (filter #(= name (:name %)) small/cases))) id (:file task) {:keys [after redo]} (sync/run task files)]
    {:before files :after (assoc-in files [id :data] after) :file id :redo redo}))
(defn- found [{:keys [before after]} actual] (into [] (mapcat :found) (vals (files/compare-files before after actual))))

(deftest the-same-is-equal (let [d (done "layers/added-two")] (is (empty? (found d (:after d))))))

(deftest other-ids-are-equal
  (let [{:keys [before after file redo] :as d} (done "layers/added-two")
        names (into {} (map-indexed (fn [i id] [id (uuid/uuid (str "eeeeeeee-eeee-4eee-8eee-" (.padStart (str i) 12 "0")))])) (distinct (keep #(when (= :add-obj (:type %)) (:id %)) redo)))]
    (is (seq names))
    (is (empty? (found d (assoc-in after [file :data] (sync/apply-changes (get-in before [file :data]) (ids/rename redo names))))))))

(deftest one-attribute-is-a-difference
  (let [{:keys [after file] :as d} (done "attributes/fill") [page-id page] (first (get-in after [file :data :pages-index])) id (first (remove #{uuid/zero} (keys (:objects page))))]
    (is (= [[:name [] "other"]] (map (juxt :attr :path :actual) (found d (assoc-in after [file :data :pages-index page-id :objects id :name] "other")))))))

(deftest only-the-server-is-left-out
  (let [{:keys [before after file] :as d} (done "attributes/fill")]
    (is (empty? (found d (update after file assoc :revn 99 :vern 99 :modified-at (ct/now)))))
    (is (= [:revn] (:left-out (get (files/compare-files before after (assoc-in after [file :revn] 99)) file))))
    (is (= [:name] (map :attr (found d (assoc-in after [file :name] "other")))))
    (is (= 1 (count (found d (dissoc after file)))))))
