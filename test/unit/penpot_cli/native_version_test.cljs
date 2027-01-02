;; A program in Rust of another build is not used.
(ns penpot-cli.native-version-test
  (:require
   [cljs.test :refer [async deftest is]]
   [penpot-cli.native-version :as version]
   [promesa.core :as p]))

(def ^:private right {:program "0.1.0" :protocol version/protocol :penpot "1.2.3"})

(deftest the-form-and-the-penpot-have-to-be-the-same
  (is (nil? (version/other right "1.2.3")))
  (is (nil? (version/other right nil)) "this program is not built whole")
  (is (re-find #"form 99 and here it is" (version/other (assoc right :protocol 99) "1.2.3")))
  (is (re-find #"another build" (version/other {} "1.2.3")))
  (is (re-find #"for Penpot 1\.2\.3 and this program for 1\.2\.4" (version/other right "1.2.4"))))

(deftest what-is-not-the-program
  (async done
    (p/let [nothing (version/wrong "not/there") node (version/wrong (.-execPath js/process))]
      (is (= "it is not there" nothing))
      (is (= "it does not say its version" node))
      (done))))
