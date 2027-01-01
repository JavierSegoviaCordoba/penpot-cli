;; Runs the tests of the oracle.
(ns penpot-oracle.tests
  (:require
   [cljs.test :as test]
   [penpot-oracle.compare-test]
   [penpot-oracle.files-test]))

(defmethod test/report [::test/default :end-run-tests] [result] (set! (.-exitCode js/process) (if (and (pos? (:test result)) (test/successful? result)) 0 1)))

(defn main [] (test/run-tests 'penpot-oracle.compare-test 'penpot-oracle.files-test))
