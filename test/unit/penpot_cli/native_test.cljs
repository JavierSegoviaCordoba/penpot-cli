;; When the program in Rust cannot do a file, a page process does it, and why is said.
(ns penpot-cli.native-test
  (:require
   [cljs.test :refer [async deftest is]]
   [penpot-cli.native :as native]
   [penpot-cli.native-fonts :as fonts]
   [penpot-cli.pages :as pages]
   [promesa.core :as p]))

(def ^:private env (.-env js/process))
(defn- asked-for
  "The answer with PENPOT_CLI_NATIVE being `program`, and a page process that only says how it was called."
  [program task & [f]]
  (let [run pages/run! before (.-PENPOT_CLI_NATIVE env)]
    (if program (set! (.-PENPOT_CLI_NATIVE env) program) (js-delete env "PENPOT_CLI_NATIVE"))
    (set! pages/run! (fn [task & _] (p/resolved {:rows [] :task (if (fn? task) (task) task)})))
    (->> (native/run! (fn [] task) {:file "a" :size 1 :there (fn [id] (merge {:id id :data {}} f))})
         (p/fnly (fn [_ _] (set! pages/run! run) (if before (set! (.-PENPOT_CLI_NATIVE env) before) (js-delete env "PENPOT_CLI_NATIVE")))))))

(def ^:private node (.-execPath js/process)) ; a program that cannot do anything with a job
(def ^:private task {:file "a" :given {"a" "a.transit" "b" "b.transit"} :was {} :steps [{:do "update" :libraries ["b"]}]})

(deftest nobody-asks-for-it
  (async done (p/let [r (asked-for nil task) off (asked-for "0" task)] (is (= {:rows [] :task task} r off)) (done))))

(deftest what-it-cannot-do-the-page-does
  (async done
    (p/let [missing (asked-for "not-there" task)
            keeps   (asked-for node (assoc-in task [:steps 0 :keep] ["text"]))
            library (asked-for node (assoc task :verify {}) {:is-shared true})
            dies    (asked-for node task)]
      (is (every? #(= [] (:rows %)) [missing keeps library dies]))
      (is (re-find #"there is no program in .*not-there" (:by missing)))
      (is (re-find #"`keep`" (:by keeps)))
      (is (re-find #"a library too" (:by library)))
      (is (re-find #"ended without an answer \(1\): .*" (:by dies)))
      (done))))

(deftest the-fonts-that-it-does-not-take
  (is (nil? (fonts/why-not ["/fonts/a.ttf" "/internal/gfonts/font/a/v1/b.ttf"])))
  (is (re-find #"neither of Penpot nor of Google" (fonts/why-not ["/fonts/a.ttf" {:font-id "custom-a"}]))))

