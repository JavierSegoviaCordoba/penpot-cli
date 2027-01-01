;; The processes that this program starts for a file: a page (worker.cljs), that opens it as the one of Penpot does, or an analysis (analysis.cljs), that looks for its
;; faults. Both wait for their memory in the same queue (queue.cljs), and one that dies is an answer that says why: the others go on.
(ns penpot-cli.pages
  (:refer-clojure :exclude [run!])
  (:require
   ["node:child_process" :as cp]
   ["node:fs" :as fs]
   ["node:os" :as os]
   ["node:path" :as path]
   ["./reason.js" :refer [noMemory reasonIn]]
   [app.common.transit :as t]
   [penpot-cli.disk :as disk]
   [penpot-cli.learned :as learned]
   [penpot-cli.queue :as queue]
   [penpot-cli.turn :as turn]
   [promesa.core :as p]))

(def ^:private env (.. js/process -env))
(defn- built [file] (path/join (path/dirname (aget (.-argv js/process) 1)) file))
(def silence
  "How long is waited for one that does not say its beat, in ms. The beat is of the same thread that works, so a long sum looks the same as one that never ends:
  a process that dies is known at once, by its end, and this is only for one that turns round and round." 300000)
(def ^:private kinds
  "`heap`: a ceiling in MB, not what it takes."
  {:page     {:word "page" :code #(or (.-PENPOT_CLI_WORKER env) (built "page.js")) :heap 12288}
   :analysis {:word "analysis" :code #(built "program.js") :heap 16384 :flags ["--expose-gc"]}
   ;; the same one, but it has a file twice: what it takes is learned apart
   :comparison {:word "comparison" :code #(built "program.js") :heap 16384 :flags ["--expose-gc"]}})

(defonce ^:private wrote (atom {})) ; process -> the end of what it wrote: when it dies, why is there
(defn- ending "How a process that ended without an answer did it: {:failed in words :memory? whether it may have been the memory}." [kind child code signal]
  (let [text (get @wrote child "") why (reasonIn text #js {:total (os/totalmem) :free (os/freemem)})]
    {:failed (str "the " (:word (kinds kind)) " process ended in the middle (" (or signal code) ")" (when why (str ": " why)))
     :memory? (or (= "SIGKILL" signal) (and (nil? signal) (or (nil? why) (noMemory text))))}))

(defn full-speed! "Windows leaves a program without a window on its slow cores (cli/full-speed.mjs)." [^js child]
  (when-let [lines (and (= "win32" (.-platform js/process)) (.-PENPOT_CLI_FULL_SPEED env))]
    (.unref (.on (cp/spawn "powershell" #js ["-NoProfile" "-NonInteractive" "-Command" (.replace lines "PID" (str (.-pid child)))] #js {:stdio "ignore" :windowsHide true}) "error" (fn [_] nil)))))
(defn- start! [kind]
  (let [{:keys [code heap flags]} (kinds kind)
        child (cp/fork (code) #js [] #js {:execArgv (into-array (cons (str "--max-old-space-size=" heap) flags)) :windowsHide true :env env
                                        :stdio #js ["ignore" "ignore" (if (.-DEBUG env) "inherit" "pipe") "ipc"]})]
    (.on child "error" (fn [_] nil))
    (when-let [^js words (.-stderr child)]
      (.setEncoding words "utf8")
      (.on words "data" (fn [text] (swap! wrote update child (fn [was] (let [all (str was text)] (subs all (max 0 (- (count all) 20000)))))))))
    (full-speed! child)
    child))

(defonce ^:private spare (atom nil)) ;; one that has its renderer ready, so that a small change does not wait for it
(def ^:private short? "An analysis ends soon: it leaves nothing ready." (some? (.-send js/process)))
(defn ready! "Leaves one page process ready." []
  (when-not (or @spare short?) (let [c (start! :page)] (reset! spare c) (.once c "exit" (fn [] (when (identical? c @spare) (reset! spare nil) (swap! wrote dissoc c)))))))
(defn- take-one! [kind] (if (= :page kind) (let [c @spare] (reset! spare nil) (if (and c (.-connected c)) c (start! kind))) (start! kind)))

(defonce ^:private busy (atom 0))
(defonce working (atom {})) ; process -> {:file :at :heard :step}: what each one does
(def beats "While it works, however long that is, a page process says every five seconds that it is there. Without a word for this long, in ms, it is
  in one long step of Penpot, that says nothing until its end, or stuck. `silence` ends it." 11000)
(defn cancel! "Ends every page process that works: nobody waits for them." [] (doseq [^js c (keys @working)] (.kill c)))

;; --- a task

(defonce while-waiting (atom nil)) ;; what this process does once a page has its task, to give back the memory that it does not need meanwhile

(defn- without-memory "An answer that says that there was no memory, in it or in one of its steps, is of a process that had none: what it says of the others is not sure either."
  [{:keys [failed rows memory?] :as answer} took]
  (if (or memory? (some #(and % (noMemory %)) (cons failed (map :failed rows)))) {:failed (or failed (some :failed rows)) :stack (:stack answer) :memory? true :took took} answer))
(defn- talk
  "Gives a task to a process. Resolves to its answer, or to {:failed why :stack :memory? whether there was no memory for it :took bytes}. `has!` is told how much memory it has."
  [kind task size has!]
  (let [out (disk/fresh "answer") quiet silence most (volatile! 0)]
    (swap! busy inc)
    (p/create (fn [ok _]
                (let [^js c (take-one! kind) done (volatile! false) watch (volatile! nil)
                      end (fn [v] (when-not @done
                                    (vreset! done true) (js/clearInterval @watch) (swap! working dissoc c) (disk/drop! out)
                                    (when (and (zero? (swap! busy dec)) (= :page kind)) (js/setTimeout #(when (zero? @busy) (ready!)) 200))
                                    (let [v (without-memory v @most)] (learned/took! kind (:file task) size @most (:memory? v)) (ok v))))]
                  (swap! working assoc c {:file (:file task) :name (:name task) :at (js/Date.now) :heard (js/Date.now)})
                  (vreset! watch (js/setInterval (fn [] (let [{:keys [heard step]} (get @working c)]
                                                          (when (and heard (> (- (js/Date.now) heard) (+ beats quiet)))
                                                            (end {:failed (str "the " (:word (kinds kind)) " process said nothing for " (turn/seconds heard) (when step (str ", in " step)) " and was ended")}) (.kill c))))
                                                 (min 5000 beats)))
                  (.on c "message" (fn [^js m]
                                     (if (.-beat m)
                                       (when-not @done
                                         (when-let [n (.-memory m)] (has! n) (vswap! most max n))
                                         (swap! working update c #(cond-> (assoc % :heard (js/Date.now)) (.-step m) (assoc :step (.-step m)))))
                                       (end (if (.-failed m) {:failed (.-failed m) :stack (.-stack m) :memory? (true? (.-starved m))}
                                                (try (t/decode-str (fs/readFileSync out "utf8")) (catch :default e {:failed (str "its answer cannot be read: " (ex-message e))})))))))
                  (.once c "exit" (fn [n s] (js/setTimeout (fn [] (end (ending kind c n s)) (swap! wrote dissoc c)) 50)))
                  (.send c (clj->js (assoc task :answer out) :keyword-fn (fn [k] (subs (str k) 1))) (fn [e] (if e (end {:failed (str "the process does not take its task: " (.-message e))})
                                                                                                                          (when-let [f @while-waiting] (js/setTimeout f 0))))))))))

;; Whether a page of this process had no memory. An analysis says it when it ends, and the queue of the program, that knows what else runs, does it again.
(defonce starved? (atom false))
(defn run!
  "Gives a task, or a function that makes it when its turn comes, to a process, when there is room for it. Resolves to its answer, or to {:failed why :stack}: a
  process that ends by itself, or that is stuck, is an answer too. One that has no memory is run again with fewer beside it: nothing is written to the server here.
  `size`: the bytes of what it reads; `again?`: false for a task that sends something."
  [task & [{:keys [kind size again?] :or {kind :page size 0 again? true} id :file}]]
  (let [go (fn [has!] (if (turn/gone?) {:failed "the one who asked has gone"} (p/let [task (if (fn? task) (task) task)] (talk kind task size has!))))
        need (learned/need kind (or id (:file task)) size)]
    (if short? (p/let [{r :value} (queue/add! need go)] (when (:memory? r) (reset! starved? true)) r)
        (queue/until-it-fits need go {:again? again? :name (str "the " (:word (kinds kind)) " process of this file")}))))
