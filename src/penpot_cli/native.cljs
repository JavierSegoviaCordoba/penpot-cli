;; The program in Rust (native/update) takes the changes of the libraries in a file. What it gives goes through the same guard, the same save and the same look back as
;; what a page process does. What it does not know how to do fails, with the reason, so that it is mended: a page does it only when PENPOT_CLI_ENGINE asks for a page.
(ns penpot-cli.native
  (:refer-clojure :exclude [run!])
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [clojure.string :as str]
   [app.common.files.tokens :as cfo]
   [app.common.transit :as t]
   [app.common.uuid :as uuid]
   [penpot-cli.disk :as disk]
   [penpot-cli.files :as files]
   [penpot-cli.log :as log]
   [penpot-cli.native-fonts :as fonts]
   [penpot-cli.native-job :as job]
   [penpot-cli.native-process :as process]
   [penpot-cli.native-reason :as reason]
   [penpot-cli.native-steps :as steps]
   [penpot-cli.native-version :as version]
   [penpot-cli.pages :as pages]
   [penpot-cli.queue :as queue]
   [penpot-cli.turn :as turn]
   [penpot-cli.work :as work]
   [promesa.core :as p]))

(defn- beside [& names] (apply path/join (path/dirname (aget (.-argv js/process) 1)) ".." "native" names))
(defn program
  "Where it should be, or nil when a page is asked for. PENPOT_CLI_ENGINE: `rust`, also when nothing is said, for the one that was built with this program; its path, or `page`."
  []
  (let [asked (.. js/process -env -PENPOT_CLI_ENGINE)]
    (cond (= "page" asked) nil
          (contains? #{nil "" "rust"} asked) (beside (if (= "win32" (.-platform js/process)) "penpot-update.exe" "penpot-update"))
          :else (path/resolve asked))))

(defn asked? "Whether the libraries are for it: nobody asks for a page." [] (some? (program)))

(defonce ^:private said (atom nil)) ; [what a design says of itself, its file]: the same one for all the files of a job
(defn- verify-file [verify]
  (let [[was path] @said]
    (if (= was verify) path (let [path (process/write-json! "native-verify" (job/design-says verify))] (reset! said [verify path]) path))))

(defn- used "The other files whose components or tokens this one uses." [{:keys [id data]}]
  (disj (into #{(cfo/get-effective-tokens-source data)} (comp (mapcat (comp vals :objects)) (keep :component-file)) (vals (:pages-index data))) id nil))

(defn- with-libraries
  "The libraries that a file takes or uses, and the ones that these use. One that is not there any more is left out, and the program says what it lacks."
  [f taken there]
  (p/loop [todo (into taken (used f)) out {}]
    (if (empty? todo) (vals out)
        (p/let [l (p/all (mapv (fn [id] (p/catch (p/do (there (str id))) work/not-there)) todo)) l (remove nil? l) out (into out (map (juxt :id identity)) l)]
          (p/recur (into #{} (comp (mapcat used) (remove #(or (= (:id f) %) (contains? out %) (contains? todo %)))) l) out)))))

(defn- asked!
  "The answer of the program. A font that it lacks is brought, and it is asked again."
  [the-job wanted id]
  (p/let [done (process/ask! (program) the-job wanted id)
          more? (when (= :missing (:kind done)) (fonts/bring-missing! (:refused done)))]
    (if more? (asked! the-job wanted id) done)))

(defn- lacking
  "The answer when it cannot do what it should: `lacks` is \"learn\", it is not done or it failed, or \"build\", it is not there or it is another one. Whoever reads it is told what to do (cli/engine.mjs)."
  [why lacks]
  {:rows [{:step 0 :failed why :engine {:name "rust" :lacks lacks}}]})

(defn- as-page
  "Its answer as the one of a page process. What its guard stops is nobody's lack: a page would stop it too."
  [task done changes files]
  (if-let [why (or (:why done) (:refused done))]
    (if (= :guard (:kind done)) {:rows [{:step 0 :failed (str/replace why #"^refused: " "") :problems (:problems done) :engine {:name "rust"}}]}
        (lacking (reason/named why files) "learn"))
    (let [r (job/rows task (t/decode-str (fs/readFileSync changes "utf8")) done)]
      (if (:why r) (lacking (:why r) "learn") (assoc-in r [:rows 0 :engine] {:name "rust"})))))

(defn- work
  "One update done by the program, in the file `f`, as the answer of a page process."
  [task f there]
  (p/let [id (:file task) t0 (log/now) taken (into #{} (map uuid/uuid) (:libraries (first (:steps task)))) libraries (with-libraries f taken there)
          others (remove #(taken (:id %)) libraries) team (get @files/font-variants (:id f))
          {:keys [folder why]} (fonts/folder-for (cons f libraries) team)]
    (if why (lacking why "learn")
        (let [changes (disk/fresh "native-changes")
              the-job (job/job task (mapv disk/path-of (sort-by (comp str :id) others)) {:fonts folder :renderer (beside "renderer") :verify (when (:verify task) (verify-file (:verify task)))} (fonts/team team))]
          (->> (p/let [done (asked! the-job {:file (get-in task [:given id]) :changes changes} id) secs (log/secs t0)]
                 (log/log! "native" (:name f) (:peak-mb done) "MB" (pr-str (:parts done)))
                 (-> (as-page task done changes (cons f libraries)) (assoc :seconds secs) (assoc-in [:rows 0 :seconds] secs)))
               (p/fnly (fn [_ _] (disk/drop! changes))))))))

(defn need "How much memory a file of that many bytes takes in the program: measured, 120 MB and twice its size. The library and the rest are little beside what the queue leaves free." [bytes] (+ 1.5e8 (* 2.5 bytes)))

(defn- unfit "Why it is not asked at all." [task f]
  ;; what was wrong already in a library is said too, and it only looks at the file as it ends
  (if (and (:verify task) (:is-shared f)) "the file is a library too, and its faults are looked at" (job/why-not task)))

(defn- update!
  "One update, when there is room for it in the memory."
  [task f there]
  (if-let [why (unfit task f)] (lacking why "learn")
          (p/let [wrong (version/wrong (program))]
            (if wrong (lacking (str "the program in Rust cannot be used, " (program) ": " wrong) "build")
                (p/let [{r :value} (queue/add! (need (disk/bytes-of (:id f))) (fn [_] (if (turn/gone?) {:failed "the one who asked has gone"} (work task f there))))] r)))))

(defn run!
  "As `pages/run!`, for a page. `updates?`: whether some step takes libraries; without one it is all for a page process. `there`: gives a file of the task as the job has it now, by its
  id. A row of an update has :engine, {:name \"rust\"} and, when it could not do it, :lacks. The answer has :was-file, the file itself: of many files only the last ones stay in memory,
  and to read it again takes as long as to update it."
  [make {:keys [there file updates?] :as opts}]
  (if-not (and updates? (asked?)) (pages/run! make opts)
          (p/let [task (if (fn? make) (make) make) f (there file)
                  r    (steps/run! task f (fn [part now] (if (steps/update? (first (:steps part))) (update! part now there) (pages/run! part opts))))]
            (assoc r :was-file f))))
