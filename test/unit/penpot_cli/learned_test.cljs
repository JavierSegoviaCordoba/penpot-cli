(ns penpot-cli.learned-test
  (:require
   ["node:fs" :as fs]
   ["node:os" :as os]
   ["node:path" :as path]
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.learned :as learned]))

(deftest what-a-job-took-is-known-the-next-time
  (let [dir (fs/mkdtempSync (path/join (os/tmpdir) "penpot-cli-memory-")) place learned/place, near (fn [a b] (< (abs (- a b)) 1))]
    (set! learned/place (path/join dir "memory.json"))
    (try
      (testing "a guess the first time" (is (= (+ 1.5e9 3e9) (learned/need :page "a" 1e8))))
      (learned/took! :page "a" 1e8 2e9 false)
      (testing "then what it took, and some more" (is (near 2.3e9 (learned/need :page "a" 1e8))))
      (testing "for its size of now" (is (near 4.6e9 (learned/need :page "a" 2e8))))
      (testing "another kind of job is another one" (is (= 4.5e9 (learned/need :analysis "a" 1e8))))
      (testing "one that died needed more than what it had" (learned/took! :page "a" 1e8 1e9 true) (is (near 2.3e9 (learned/need :page "a" 1e8))))
      (testing "it is on the disk, whole" (is (= {"page a" [2e9 1e8]} (js->clj (js/JSON.parse (fs/readFileSync learned/place "utf8"))))) (is (= 1 (count (fs/readdirSync dir)))))
      (finally (set! learned/place place) (fs/rmSync dir #js {:recursive true :force true})))))
