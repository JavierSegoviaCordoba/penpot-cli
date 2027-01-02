;; What the program in Rust is asked, and what is made of its answer.
(ns penpot-cli.native-job-test
  (:require
   [cljs.test :refer [deftest is]]
   [penpot-cli.native-job :as job]))

(def ^:private step {:do "update" :libraries ["library"] :keep [] :follow false :allow ["sizes" :outside]})
(def ^:private task {:file "screens" :names {} :given {"screens" "screens.transit" "library" "library.transit" "icons" "icons.transit"} :was {"screens" "a.transit" "library" "b.transit"} :steps [step]})

(deftest only-libraries-and-nothing-else
  (is (nil? (job/why-not task)))
  (doseq [libraries [[] ["a" "b"]]] (is (nil? (job/why-not (assoc-in task [:steps 0 :libraries] libraries))) "only the values of its tokens, or several libraries"))
  (doseq [[steps why] {[step step] #"more to do" [{:do "ops"}] #"more to do"}]
    (is (re-find why (job/why-not (assoc task :steps steps))))))

(deftest the-job-of-a-task
  (let [paths {:fonts "fonts" :renderer "renderer"}]
    (is (= {:libraries [{:library "library.transit" :libraryBefore "b.transit"}] :others ["icons.transit"] :fonts "fonts" :renderer "renderer" :allow ["sizes" "outside"] :teamFonts [] :still true}
           (job/job task ["icons.transit"] paths [])))
    (is (= [{:library "library.transit"}] (:libraries (job/job (assoc task :was {}) [] paths []))) "a library that the job does not change")
    (is (= "verify.json" (:verify (job/job task [] (assoc paths :verify "verify.json") []))))
    (let [only-values (assoc-in task [:steps 0 :libraries] [])]
      (is (= [[] ["library.transit"] false] ((juxt :libraries :others :sync) (job/job only-values ["library.transit"] paths []))) "the library is only read")))
  (let [rules {"font-sizes" [12]} of #(job/job (-> task (assoc :rules rules) (update-in [:steps 0] merge %)) [] {} [])]
    (is (= ["text" "hidden"] (:keep (of {:keep ["text" "hidden"]}))))
    (is (= [true rules] ((juxt :follow :rules) (of {:follow true}))))
    (is (not-any? (of {}) [:keep :follow :rules]) "the same program in memory for all that do not say it"))
  (is (= {:rules nil :declared {"a layer" ["fills"]}} (job/design-says {:declared {"a layer" #{:fills}}}))))

(def ^:private redo (list {:type :mod-obj :id "a layer"}))
(deftest its-changes-are-the-ones-of-one-step
  (is (= {:id "screens" :names {} :broken false :faults nil :had nil :rows [{:step 0 :redo (vec redo) :foreign {} :asked {}}]} (job/rows task redo {}))))

(deftest what-was-kept-was-asked-for
  (is (= {"a layer" #{:layers :tokens}} (-> (job/rows task redo {:asked {"a layer" [:layers :tokens]}}) :rows first :asked)) "as the guard of the write wants it"))

(deftest what-was-wrong-in-a-library-before
  (let [fault ["a layer" :raw :fills] had #(:had (job/rows (assoc task :verify {}) redo {:report {:faults []} :had %}))]
    (is (= #{fault} (had [fault])))
    (is (= #{} (had [])) "nothing was")
    (is (nil? (had nil)) "it is not a library")))

(deftest the-file-of-a-task
  (is (= {:file "screens.transit" :changes "out"} (job/wanted task "out")) "nobody looks at the faults")
  (is (= {:file "screens.transit" :changes "out" :before "a.transit"} (job/wanted (assoc task :verify {}) "out")))
  (is (= {:file "screens.transit" :changes "out"} (job/wanted (assoc task :verify {} :was {}) "out")) "the job did not change it before"))

(deftest without-the-faults-that-were-asked-it-is-not-used
  (let [task (assoc task :verify {:rules nil})]
    (is (re-find #"faults" (:why (job/rows task redo {}))))
    (is (= {:faults []} (:faults (job/rows task redo {:report {:faults []}}))))))
