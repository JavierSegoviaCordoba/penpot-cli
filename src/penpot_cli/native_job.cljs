;; What a page process is asked (worker.cljs), said to the program in Rust (native/update), and its answer as the one of a page process. Nothing is run here.
(ns penpot-cli.native-job
  (:require
   [app.common.files.changes :as ch]
   [penpot-cli.history :as history]))

(defn why-not
  "Why a task is not for the program in Rust, or nil: it only takes the changes of one library in a file."
  [{:keys [steps]}]
  (let [[{:keys [do libraries keep follow]} & more] steps]
    (cond (or (seq more) (not= "update" do)) "it has more to do than to take a library"
          (empty? libraries) "only the values of its tokens are old"
          (next libraries) "it takes several libraries at once"
          (seq keep) "it has `keep`"
          follow "it has `follow`")))

(defn- named [m] (into {} (map (fn [[id kinds]] [id (mapv name kinds)])) m))

(defn job
  "The job of the program for a task that is for it. `paths`: {:fonts :renderer :to :answer, and :verify when the faults are looked at}."
  [{:keys [file given was steps]} {:keys [fonts renderer to answer verify]}]
  (let [{[library] :libraries allow :allow} (first steps) before (get was library)]
    (cond-> {:library (get given library) :files [{:file (get given file) :to to}] :fonts fonts :renderer renderer :answer answer :allow (mapv name allow)}
      before (assoc :libraryBefore before)
      verify (assoc :verify verify))))

(defn design-says "The file `verify` of a job: what the design says of itself." [{:keys [declared rules]}] {:rules rules :declared (named declared)})

(defn rows
  "The answer of a page process from the one of the program. `before` and `after`: the data of the file; what is sent is how each layer ends, as always.
  It is {:why} when those changes do not give the same file: nothing of it can be used."
  [{:keys [file names verify]} before after {:keys [report]}]
  (let [redo (vec (history/forward before (history/delta before after)))]
    (cond (not (history/exact? (ch/process-changes before redo false) after)) {:why "its changes do not give its file"}
          (and verify (nil? report)) {:why "it did not look for the faults"}
          :else {:id file :names names :broken false :faults report :rows [{:step 0 :redo redo :foreign {}}]})))
