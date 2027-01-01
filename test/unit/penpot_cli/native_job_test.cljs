;; What the program in Rust is asked, and what is made of its answer.
(ns penpot-cli.native-job-test
  (:require
   [app.common.files.changes :as ch]
   [app.common.uuid :as uuid]
   [cljs.test :refer [deftest is]]
   [penpot-cli.native-job :as job]))

(defn- id [n] (uuid/uuid (str "3f1c0000-0000-8000-8000-" (.padStart (str n) 12 "0"))))
(def ^:private step {:do "update" :libraries ["library"] :keep [] :follow false :allow ["sizes" :outside]})
(def ^:private task {:file "screens" :names {} :given {"screens" "screens.transit" "library" "library.transit" "icons" "icons.transit"} :was {"screens" "a.transit" "library" "b.transit"} :steps [step]})

(deftest only-one-library-and-nothing-else
  (is (nil? (job/why-not task)))
  (doseq [[steps why] {[step step] #"more to do" [{:do "ops"}] #"more to do" [(assoc step :libraries ["a" "b"])] #"several libraries" [(assoc step :libraries [])] #"values of its tokens" [(assoc step :keep ["text"])] #"`keep`" [(assoc step :follow true)] #"`follow`"}]
    (is (re-find why (job/why-not (assoc task :steps steps))))))

(deftest the-job-of-a-task
  (let [paths {:fonts "fonts" :renderer "renderer" :to "to.transit" :answer "answer.transit"}]
    (is (= {:library "library.transit" :libraryBefore "b.transit" :files [{:file "screens.transit" :to "to.transit"}] :fonts "fonts" :renderer "renderer" :answer "answer.transit" :allow ["sizes" "outside"]}
           (job/job task paths)))
    (is (nil? (:libraryBefore (job/job (assoc task :was {}) paths))) "a library that the job does not change")
    (is (= "verify.json" (:verify (job/job task (assoc paths :verify "verify.json"))))))
  (is (= {:rules nil :declared {"a layer" ["fills"]}} (job/design-says {:declared {"a layer" #{:fills}}}))))

(def ^:private page (id 1))
(defn- data [width] {:pages [page] :pages-index {page {:id page :name "Start" :objects {uuid/zero {:id uuid/zero :type :frame :shapes [(id 2)]} (id 2) {:id (id 2) :name "John Doe" :type :rect :parent-id uuid/zero :width width}}}}})

(deftest its-file-is-said-as-changes
  (let [{:keys [rows faults id]} (job/rows task (data 10) (data 20) {})]
    (is (= ["screens" nil] [id faults]))
    (is (= (data 20) (ch/process-changes (data 10) (:redo (first rows)) false)))
    (is (= [{}] (map :foreign rows)))))

(deftest without-the-faults-that-were-asked-it-is-not-used
  (is (re-find #"faults" (:why (job/rows (assoc task :verify {:rules nil}) (data 10) (data 20) {}))))
  (is (= {:faults []} (:faults (job/rows (assoc task :verify {:rules nil}) (data 10) (data 20) {:report {:faults []}})))))
