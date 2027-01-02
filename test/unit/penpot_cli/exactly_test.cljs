;; A drawing is compared by its points, and not by the bytes of a line that nobody reads.
(ns penpot-cli.exactly-test
  (:require
   [app.common.types.path :as path]
   [cljs.test :refer [deftest is]]
   [penpot-cli.exactly :as exactly]))

(defn- drawing "From 0,0 a line to `x`,20, with `left` in the place of the handles, that a line does not have." [x left]
  (let [view (js/DataView. (js/ArrayBuffer. 56))]
    (.setInt16 view 0 1 true) (.setInt16 view 28 2 true)
    (.setFloat32 view 32 left true) (.setFloat32 view 48 x true) (.setFloat32 view 52 20 true)
    (path/from-bytes (js/Uint8Array. (.-buffer view)))))
(defn- pages [content] {"p" {:objects {"a" {:id "a" :name "Union" :type :bool :content content :position-data 1}}}})

(deftest bytes-that-nobody-reads-are-not-a-difference
  (is (not= (drawing 10 0) (drawing 10 7)) "if Penpot compares the points one day, this is not needed")
  (is (exactly/exactly? (drawing 10 0) (drawing 10 7)))
  (is (= [] (exactly/not-given (pages (drawing 10 0)) (pages (drawing 10 7)))))
  (is (exactly/alike? {:content (drawing 10 0)} {:content (drawing 10 7)})))

(deftest any-other-thing-is
  (is (= [["Union" [:content]]] (exactly/not-given (pages (drawing 10 0)) (pages (drawing 10.001 0)))))
  (is (= ["Union"] (mapv first (exactly/not-given {} (pages (drawing 10 0))))))
  (is (not (exactly/alike? {:content (drawing 10 0)} {:content (drawing 10 0) :hidden true})))
  (is (not (exactly/alike? {:x 1} {:x 1.0000001}))))
