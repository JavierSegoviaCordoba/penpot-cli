(ns penpot-cli.jobs-test
  (:require
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.jobs :as jobs]))

(def ^:private request
  {:name "new pay button"
   :pieces [{:piece "library" :file "l" :do "ops" :ops [{:op "set" :opacity 1} {:op "set" :opacity 2}]}
            {:piece "checkout" :file "s" :allow ["texts"] :pieces [{:piece "title" :do "edit" :edits [{:id "a" :text "Pay"}]} {:piece "copies" :do "reset" :resets "odd"}]}]})

(deftest a-group-gives-its-file-and-permissions
  (is (= [["library" "l" []] ["checkout/title" "s" ["texts"]] ["checkout/copies" "s" ["texts"]]]
         (map (juxt :path :file :allow) (jobs/flat (:pieces request))))))

(deftest only-what-is-wrong-is-changed
  (let [ops (fn [r] (get-in r [:pieces 0 :ops]))]
    (testing "one operation of a list"
      (is (= [{:op "set" :opacity 1} {:op "set" :opacity 0.5}] (ops (jobs/mended request {:library {:ops {:2 {:op "set" :opacity 0.5}}}} nil))))
      (is (= [{:op "set" :opacity 2}] (ops (jobs/mended request {:library {:ops {:1 nil}}} nil)))))
    (testing "a piece left out, by its path or its name"
      (is (= ["library" "checkout/title"] (map :path (jobs/flat (:pieces (jobs/mended request nil ["checkout/copies"]))))))
      (is (= ["library" "checkout/copies"] (map :path (jobs/flat (:pieces (jobs/mended request {:title nil} nil)))))))
    (testing "what is not there is refused"
      (is (thrown-with-msg? js/Error #"there is no piece \"footer\"" (jobs/mended request nil ["footer"])))
      (is (thrown-with-msg? js/Error #"there is no operation 9, there are 2" (jobs/mended request {:library {:ops {:9 nil}}} nil))))))

(deftest a-piece-with-nothing-to-do-is-refused
  (let [wrong @#'jobs/wrong-in, file "3f1c0000-0000-8000-8000-00000040cbdd"]
    (is (nil? (wrong {:file file :path "a" :do "ops" :ops [{:op "set"}]})))
    (is (= "a piece ops needs ops" (wrong {:file file :path "a" :do "ops" :ops []})))
    (is (= "a piece edit needs edits" (wrong {:file file :path "a" :do "edit" :edits []})))
    (is (= "a piece reset needs resets" (wrong {:file file :path "a" :do "reset" :resets []})))
    (is (= "a piece ops needs ops" (wrong {:file file :path "a" :do "ops"})))))

(deftest a-permission-that-does-not-exist-is-refused
  (let [wrong @#'jobs/wrong-in, piece {:file "3f1c0000-0000-8000-8000-00000040cbdd" :path "a" :do "ops" :ops [{:op "set"}]}]
    (is (nil? (wrong (assoc piece :allow ["outside" "layers:Old banner" "content:Sample text"]))))
    (is (re-find #"\"allow\" does not know \"outside:content\"; it can be components, content," (wrong (assoc piece :allow ["texts" "outside:content"]))))))
