;; Runs the tests of the program that need no server.
(ns penpot-cli.unit
  (:require
   [cljs.test :as test]
   [penpot-cli.analysis-test]
   [penpot-cli.cache-test]
   [penpot-cli.changed-test]
   [penpot-cli.design-test]
   [penpot-cli.ending-test]
   [penpot-cli.engine-test]
   [penpot-cli.expected-test]
   [penpot-cli.fixes-test]
   [penpot-cli.guard-test]
   [penpot-cli.history-test]
   [penpot-cli.idle-test]
   [penpot-cli.jobs-test]
   [penpot-cli.kept-test]
   [penpot-cli.learned-test]
   [penpot-cli.named-test]
   [penpot-cli.native-job-test]
   [penpot-cli.native-process-test]
   [penpot-cli.native-test]
   [penpot-cli.numbers-test]
   [penpot-cli.own-places-test]
   [penpot-cli.page-ids-test]
   [penpot-cli.pages-test]
   [penpot-cli.parts-test]
   [penpot-cli.queue-test]
   [penpot-cli.related-test]
   [penpot-cli.renderer-test]
   [penpot-cli.repairs-test]
   [penpot-cli.saying-test]
   [penpot-cli.server-test]
   [penpot-cli.seven-test]
   [penpot-cli.together-test]
   [penpot-cli.tree-test]
   [penpot-cli.turn-test]
   [penpot-cli.verify-test]
   [penpot-cli.waiting-test]
   [penpot-cli.write-test]))

(defmethod test/report [::test/default :end-run-tests] [result] (set! (.-exitCode js/process) (if (and (pos? (:test result)) (test/successful? result)) 0 1)))

(defn main [] (test/run-tests 'penpot-cli.analysis-test 'penpot-cli.cache-test 'penpot-cli.changed-test 'penpot-cli.design-test 'penpot-cli.ending-test 'penpot-cli.engine-test 'penpot-cli.expected-test 'penpot-cli.fixes-test 'penpot-cli.guard-test 'penpot-cli.history-test 'penpot-cli.idle-test 'penpot-cli.jobs-test 'penpot-cli.kept-test 'penpot-cli.learned-test 'penpot-cli.named-test 'penpot-cli.native-job-test 'penpot-cli.native-process-test 'penpot-cli.native-test 'penpot-cli.numbers-test 'penpot-cli.own-places-test 'penpot-cli.page-ids-test 'penpot-cli.pages-test 'penpot-cli.parts-test 'penpot-cli.queue-test 'penpot-cli.related-test 'penpot-cli.renderer-test 'penpot-cli.repairs-test 'penpot-cli.saying-test 'penpot-cli.server-test 'penpot-cli.seven-test 'penpot-cli.together-test 'penpot-cli.tree-test 'penpot-cli.turn-test 'penpot-cli.verify-test 'penpot-cli.waiting-test 'penpot-cli.write-test))
