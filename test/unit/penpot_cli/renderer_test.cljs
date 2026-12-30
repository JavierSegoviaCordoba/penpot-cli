;; The errors of the renderer are known by what they are, and not by their words.
(ns penpot-cli.renderer-test
  (:require
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.renderer :as renderer]))

(deftest an-error-of-the-renderer
  (let [e (ex-info "it ran out of room" {:type :wasm-error :code :wasm-critical})]
    (is (renderer/broken? e))
    (testing "also inside the error of an operation"
      (is (renderer/broken? (ex-info "operation 2 (set)" {} (ex-info "the page" {} e)))))
    (testing "and never by the words of another one"
      (is (not (renderer/broken? (ex-info "the text \"WASM Error (wasm-critical)\" is too long" {}))))
      (is (not (renderer/broken? (js/Error. "WASM Error")))))))
