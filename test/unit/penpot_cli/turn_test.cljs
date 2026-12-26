;; Nothing waits for ever: a page process that is stuck, or whose command was cut, is ended and says why.
(ns penpot-cli.turn-test
  (:require
   ["node:child_process" :as cp]
   ["node:fs" :as fs]
   ["node:os" :as os]
   ["node:path" :as path]
   [cljs.test :refer [async deftest is]]
   [penpot-cli.pages :as pages]
   [penpot-cli.turn :as turn]
   [promesa.core :as p]))

(def ^:private spare @#'pages/spare)
(def ^:private folder (fs/mkdtempSync (path/join (os/tmpdir) "penpot-cli-turn-")))
(defn- with-page! "The next page process is this program." [code]
  (let [file (path/join folder "page.cjs")] (fs/writeFileSync file code) (reset! spare (cp/fork file #js [] #js {:stdio #js ["ignore" "ignore" "ignore" "ipc"]}))))
(def ^:private stuck "process.on('message', () => process.send({ beat: true, step: 'operation 2 of 3' })); setInterval(() => {}, 1000);")

(deftest a-page-that-says-nothing-is-ended
  (async done
    (let [was pages/silence beats pages/beats]
      (set! pages/silence 1000)
      (set! pages/beats 500)
      (with-page! stuck)
      (->> (pages/run! {:file "a"})
           (p/fmap (fn [r] (is (re-find #"said nothing for .*, in operation 2 of 3 and was ended" (str (:failed r)))) (is (empty? @pages/working))))
           (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
           (p/fnly (fn [_ _] (set! pages/silence was) (set! pages/beats beats) (done)))))))

(deftest what-nobody-waits-for-ends
  (async done
    (turn/begin! "run job")
    (with-page! stuck)
    (js/setTimeout (fn [] (swap! turn/now assoc :gone? true) (pages/cancel!)) 300)
    (->> (p/let [cut (pages/run! {:file "a"}) next (pages/run! {:file "b"})]
           (is (re-find #"ended in the middle" (str (:failed cut))))
           (is (= "the one who asked has gone" (:failed next)))
           (is (= "refused: the one who asked has gone" (try (turn/writing!) (catch :default e (ex-message e)))) "and nothing is written"))
         (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
         (p/fnly (fn [_ _] (turn/end!) (done))))))

(deftest a-write-that-has-begun-is-not-cut
  (turn/begin! "run job")
  (turn/writing!)
  (swap! turn/now assoc :gone? true)
  (is (not (turn/gone?)))
  (turn/end!))
