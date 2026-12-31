(ns penpot-cli.analysis-test
  (:require
   [cljs.test :refer [async deftest is]]
   [penpot-cli.analysis :as analysis]
   [promesa.core :as p]))

(def ^:private faults
  (analysis/one-by-fix [{:id "twice" :long "twice" :key "x" :proposals [{:fix "Keep a"} {:fix "Keep b"}]}
                        {:id "auto" :long "auto" :key "x" :fix "Do it"}
                        {:id "same" :long "same" :key "x" :fix "Do it too"}
                        {:id "wrong" :long "wrong" :key "bad" :fix "Nobody takes it"}]))
(defn- names [l] (mapv :long l))

(deftest two-proposals-of-a-fault-are-never-tried-together
  (is (= [["auto" "same" "wrong"] ["twice:1"] ["twice:2"]] (mapv names (analysis/turns faults)))))

(deftest only-the-fixes-of-the-extension-that-is-asked-for-are-tried
  (let [l [{:long "own" :fix "Do it"} {:long "notes" :from "notes" :proposals [{:fix "Keep a"}]} {:long "person" :from "notes"}]]
    (is (= ["notes:1"] (names (analysis/worth-trying "notes" l))))
    (is (= ["own" "notes:1"] (names (analysis/worth-trying nil l))))))

(defn- one-for-each-key "As Penpot does it: what was written since the file was read is not written over." [l]
  (p/resolved {:now (names l)
               :bad (:bad (reduce (fn [{:keys [seen] :as m} {:keys [key long]}]
                                    (if (or (= "bad" key) (seen key)) (assoc-in m [:bad long] (str "no " key " after " (count seen))) (update m :seen conj key)))
                                  {:seen #{} :bad {}} l))}))

(deftest a-fix-is-judged-over-the-file-and-not-over-other-fixes
  (async done
    (p/let [{:keys [runs bad]} (analysis/trials one-for-each-key faults)]
      (is (= {"wrong" "no bad after 0"} bad) "with the reason of its own")
      (is (= [["auto"] ["same"] ["twice:1"] ["twice:2"]] (mapv (comp names :done) runs)))
      (done))))
