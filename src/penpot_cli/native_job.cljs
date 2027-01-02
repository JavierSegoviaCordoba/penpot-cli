;; What a page process is asked (worker.cljs), said to the program in Rust (native/update), and its answer as the one of a page process. Nothing is run here.
(ns penpot-cli.native-job)

(defn why-not
  "Why a task is not for the program in Rust, or nil: it only takes the changes of libraries in a file, and the values of its tokens."
  [{:keys [steps]}]
  (let [[{:keys [do keep follow]} & more] steps]
    (cond (or (seq more) (not= "update" do)) "it has more to do than to take a library"
          (seq keep) "it has `keep`"
          follow "it has `follow`")))

(defn- named [m] (into {} (map (fn [[id kinds]] [id (mapv name kinds)])) m))

(defn job
  "The job of the program for a task that is for it, the same one for all the files that take that library. `others`: the paths of the libraries that
  the file uses and does not take. `paths`: {:fonts :renderer, and :verify when the faults are looked at}. `team`: its fonts.
  `still`: what only moved by rounding is as it was, as the write does at its end (history.cljs): of tens of thousands of changes some tens are left, and all that comes after is as much faster."
  [{:keys [given was steps]} others {:keys [fonts renderer verify]} team]
  (let [{:keys [libraries allow]} (first steps) library (fn [id] (let [before (get was id)] (cond-> {:library (get given id)} before (assoc :libraryBefore before))))]
    (cond-> {:fonts fonts :renderer renderer :allow (mapv name allow) :teamFonts team :still true}
      true (assoc :libraries (mapv library libraries) :others (vec others))
      (empty? libraries) (assoc :sync false)
      verify (assoc :verify verify))))

(defn design-says "The file `verify` of a job: what the design says of itself." [{:keys [declared rules]}] {:rules rules :declared (named declared)})

(defn rows
  "The answer of a page process from the one of the program. `redo`: how each layer ends; the program has looked that it gives the file that it worked out.
  It is {:why} when it lacks something that was asked."
  [{:keys [file names verify]} redo {:keys [report]}]
  (if (and verify (nil? report)) {:why "it did not look for the faults"}
      {:id file :names names :broken false :faults report :rows [{:step 0 :redo (vec redo) :foreign {}}]}))
