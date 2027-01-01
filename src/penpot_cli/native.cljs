;; The program in Rust (native/update) instead of a page process, to take the changes of a library in a file. Only when PENPOT_CLI_NATIVE asks for it, and only its
;; work is another one: what it gives goes through the same guard, the same save and the same look back. What it cannot do, a page process does, and it is said why.
(ns penpot-cli.native
  (:refer-clojure :exclude [run!])
  (:require
   ["node:child_process" :as cp]
   ["node:fs" :as fs]
   ["node:path" :as path]
   [app.common.files.tokens :as cfo]
   [app.common.transit :as t]
   [app.common.uuid :as uuid]
   [penpot-cli.disk :as disk]
   [penpot-cli.files :as files]
   [penpot-cli.learned :as learned]
   [penpot-cli.log :as log]
   [penpot-cli.native-fonts :as fonts]
   [penpot-cli.native-job :as job]
   [penpot-cli.pages :as pages]
   [penpot-cli.queue :as queue]
   [penpot-cli.turn :as turn]
   [promesa.core :as p]))

(defn- beside [& names] (apply path/join (path/dirname (aget (.-argv js/process) 1)) ".." "native" names))
(defn program
  "Where it is, or nil when nobody asks for it. PENPOT_CLI_NATIVE: 1 for the one that was built with this program, or its path."
  []
  (let [asked (.. js/process -env -PENPOT_CLI_NATIVE)]
    (cond (contains? #{nil "" "0"} asked) nil
          (= "1" asked) (beside (if (= "win32" (.-platform js/process)) "penpot-update.exe" "penpot-update"))
          :else (path/resolve asked))))

(def limit "How long it may take, in ms: a page process that says nothing for this long is ended too." pages/silence)
(defn- talk
  "Runs it with a job. Resolves to what it left in `answer`, or to {:why}."
  [job-file answer {:keys [file]}]
  (p/create
   (fn [ok _]
     (let [said (volatile! "") child (cp/spawn (program) #js [job-file] #js {:stdio #js ["ignore" "ignore" "pipe"] :windowsHide true})
           clock (volatile! nil)
           end (fn [v] (js/clearTimeout @clock) (swap! pages/working dissoc child) (ok v))]
       (swap! pages/working assoc child {:file file :at (js/Date.now) :heard (js/Date.now) :step "update, in Rust"})
       (vreset! clock (js/setTimeout (fn [] (.kill child) (end {:why (str "it did not end in " (/ limit 1000) " s")})) limit))
       (pages/full-speed! child)
       (.on (.-stderr child) "data" (fn [text] (vswap! said #(let [all (str % text)] (subs all (max 0 (- (count all) 2000)))))))
       (.on child "error" (fn [e] (end {:why (str "it does not start: " (ex-message e))})))
       (.on child "close" (fn [code signal]
                            (end (try (t/decode-str (fs/readFileSync answer "utf8"))
                                      (catch :default _ {:why (str "it ended without an answer (" (or signal code) ")" (when (seq @said) (str ": " (.trim @said))))})))))))))

(defn- work
  "The task done by the program: an answer as the one of a page process, or {:why}."
  [task there size has!]
  (p/let [id   (:file task) library (first (:libraries (first (:steps task))))
          [f l] (p/all [(there id) (there library)])
          source (cfo/get-effective-tokens-source (:data f))
          {:keys [folder why]} (if (contains? #{nil (:id f) (:id l)} source) (fonts/folder-for [f l]) {:why "its tokens are of another library"})]
    (if why {:why why}
        (let [[to answer verify job-file :as used] (mapv disk/fresh ["native-file" "native-answer" "native-verify" "native-job"]) t0 (log/now)
              write! (fn [path json] (fs/writeFileSync path (js/JSON.stringify (clj->js json :keyword-fn (fn [k] (subs (str k) 1))))))]
          (when (:verify task) (write! verify (job/design-says (:verify task))))
          (write! job-file (job/job task {:fonts folder :renderer (beside "renderer") :to to :answer answer :verify (when (:verify task) verify)}))
          (->> (p/let [{:keys [why peak-mb] [done] :files :as said} (talk job-file answer task) t1 (log/now)]
                 (when peak-mb (has! (* 1e6 peak-mb)) (learned/took! :native id size (* 1e6 peak-mb) false))
                 (cond why {:why why}
                       (:refused done) {:why (:refused done)}
                       :else (let [after (:data (files/plain (t/decode-str (fs/readFileSync to "utf8")))) r (job/rows task (:data f) after done)]
                               (log/log! "native" (:name f) (pr-str (:parts said) (:parts done)) "its changes" (log/secs t1))
                               (cond-> r (:rows r) (-> (assoc-in [:rows 0 :seconds] (log/secs t0)) (assoc :seconds (log/secs t0)))))))
               (p/fnly (fn [_ _] (apply disk/drop! used))))))))

(defn- unfit "Why it is not asked at all." [task f]
  (cond (not (fs/existsSync (program))) (str "there is no program in " (program))
        ;; what was wrong already in a library is said too, and it only looks at the file as it ends
        (and (:verify task) (:is-shared f)) "the file is a library too"
        :else (job/why-not task)))

(defn run!
  "As `pages/run!`, for a page. `there`: gives a file of the task as the job has it now, by its id. An answer has :by, who did it, when the program was asked for."
  [make {:keys [there size file] :as opts}]
  (if-not (program) (pages/run! make opts)
          (p/let [task (if (fn? make) (make) make) f (there file) page (fn [why] (p/fmap #(assoc % :by (str "the page, as the program in Rust does not do it: " why)) (pages/run! task opts)))]
            (if-let [why (unfit task f)] (page why)
                    (p/let [{r :value} (->> (queue/add! (learned/need :native file size) (fn [has!] (if (turn/gone?) {:gone true} (work task there size has!))))
                                            (p/merr (fn [e] (p/resolved {:value {:why (ex-message e)}}))))]
                      (cond (:gone r) {:failed "the one who asked has gone"}
                            (:why r) (page (:why r))
                            :else (assoc r :by "the program in Rust")))))))
