;; The tokens of a library after each change of a token, one after the other: {:library the one before all :steps [{:change :library}]}.
(ns penpot-tokens-recorder.changes
  (:require
   [app.common.files.changes :as ch]
   [app.common.types.tokens-lib :as ctob]
   [app.common.uuid :as uuid]
   [penpot-oracle.disk :as disk]
   [penpot-tokens-recorder.made :refer [file lib-of]]))

(defn steps []
  (let [data   (merge (:data (:file (file []))) (lib-of [["base/first" true [["a" :border-radius "1"] ["b" :color "#111111"] ["c" :opacity "0.5"] ["d" :border-radius "{a} * 2"]]] ["second" false [["a" :border-radius "3"]]]]))
        named  (fn [data set name] (ctob/get-token-by-name (:tokens-lib data) set name))
        change (fn [data set token attrs] {:type :set-token :set-id (ctob/get-id (ctob/get-set-by-name (:tokens-lib data) set)) :token-id token :attrs attrs})
        over   (fn [set name attrs] (fn [data] (let [token (named data set name)] (change data set (:id token) (when attrs (merge (into {} token) attrs))))))
        fresh  (fn [n attrs] (let [id (uuid/custom 7 n)] (fn [data] (change data "base/first" id (when attrs (merge {:id id} attrs))))))
        all    [(over "base/first" "a" {:value "7"}) (over "base/first" "b" {:name "z"}) (over "base/first" "z" {:name "b" :value "#222222"})
                (over "base/first" "a" {:name "c"}) (over "base/first" "d" {:name "b" :value "9"}) (over "base/first" "c" nil)
                (fresh 1 {:name "new" :type :spacing :value "4"}) (fresh 2 {:name "b" :type :spacing :value "5"}) (fresh 3 nil)
                (over "second" "a" nil) (over "base/first" "new" {:name "group.new" :description "Example"})]
        plain  #(:tokens-lib (:data (disk/plain {:data %})))]
    (loop [first-one (plain data) data data left all steps []]
      (if-let [f (first left)]
        (let [change (f data) data' (ch/process-changes data [change] false)]
          (recur first-one data' (rest left) (conj steps {:change change :library (plain data')})))
        {:library first-one :steps steps}))))
