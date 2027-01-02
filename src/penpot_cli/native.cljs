;; The program in Rust (native/update) instead of a page process, to take the changes of a library in a file. PENPOT_CLI_ENGINE says who does it, and only its
;; work is another one: what it gives goes through the same guard, the same save and the same look back. What it cannot do, a page process does, and it is said why.
(ns penpot-cli.native
  (:refer-clojure :exclude [run!])
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [app.common.files.tokens :as cfo]
   [app.common.transit :as t]
   [app.common.uuid :as uuid]
   [penpot-cli.disk :as disk]
   [penpot-cli.files :as files]
   [penpot-cli.log :as log]
   [penpot-cli.native-fonts :as fonts]
   [penpot-cli.native-job :as job]
   [penpot-cli.native-process :as process]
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

(defn ready? "Whether it is there and nobody asks for a page." [] (boolean (some-> (program) fs/existsSync)))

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

(defn- work
  "The task done by the program: an answer as the one of a page process, or {:why}."
  [task there]
  (p/let [id   (:file task) f (there id) taken (into #{} (map uuid/uuid) (:libraries (first (:steps task)))) libraries (with-libraries f taken there)
          others (remove #(taken (:id %)) libraries) team (get @files/font-variants (:id f))
          {:keys [folder why]} (fonts/folder-for (cons f libraries) team)]
    (if why {:why why}
        (let [changes (disk/fresh "native-changes") t0 (log/now)
              the-job (job/job task (mapv disk/path-of (sort-by (comp str :id) others)) {:fonts folder :renderer (beside "renderer") :verify (when (:verify task) (verify-file (:verify task)))} (fonts/team team))]
          (->> (p/let [done (asked! the-job {:file (get-in task [:given id]) :changes changes} id)]
                 (if-let [why (or (:why done) (:refused done))] {:why why}
                         (let [r (job/rows task (t/decode-str (fs/readFileSync changes "utf8")) done)]
                           (log/log! "native" (:name f) (:peak-mb done) "MB" (pr-str (:parts done)))
                           (cond-> r (:rows r) (-> (assoc-in [:rows 0 :seconds] (log/secs t0)) (assoc :seconds (log/secs t0)))))))
               (p/fnly (fn [_ _] (disk/drop! changes))))))))

(defn need "How much memory a file of that many bytes takes in the program: measured, 120 MB and twice its size. The library and the rest are little beside what the queue leaves free." [bytes] (+ 1.5e8 (* 2.5 bytes)))

(defn- unfit "Why it is not asked at all." [task f]
  ;; what was wrong already in a library is said too, and it only looks at the file as it ends
  (if (and (:verify task) (:is-shared f)) "the file is a library too" (job/why-not task)))

(defn- missing "How to have it, in one line." []
  (str "the program in Rust that takes the libraries is not in " (program) " (`npm run build:native` in the repository builds it, or `--engine page` if you do not want it)"))

(defn run!
  "As `pages/run!`, for a page. `there`: gives a file of the task as the job has it now, by its id. An answer has :engine, who did it, unless a page was asked for: {:name \"rust\"}, or
  {:name \"page\" :why} and, when there is no program, :missing; and :was-file, the file itself: of many files only the last ones stay in memory, and to read it again takes as long as to update it."
  [make {:keys [there file] :as opts}]
  (if-not (program) (pages/run! make opts)
          (p/let [task (if (fn? make) (make) make) f (there file) page (fn [why & [more]] (p/fmap #(assoc % :engine (merge {:name "page" :why why} more)) (pages/run! task opts)))]
            (if-let [why (when (ready?) (unfit task f))] (page why)
                    (p/let [{r :value} (if-not (ready?) {:value {:missing (missing)}} (->> (queue/add! (need (disk/bytes-of (:id f))) (fn [_] (if (turn/gone?) {:gone true} (work task there))))
                                            (p/merr (fn [e] (p/resolved {:value {:why (ex-message e)}})))))]
                      (cond (:missing r) (page (:missing r) {:missing true})
                            (:gone r) {:failed "the one who asked has gone"}
                            (:why r) (page (:why r))
                            :else (assoc r :engine {:name "rust"} :was-file f)))))))
