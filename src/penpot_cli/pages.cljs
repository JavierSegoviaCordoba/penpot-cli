;; The page processes: each one opens one file as the page of Penpot does (worker.cljs). As many at once as this computer has memory for, always one at least.
(ns penpot-cli.pages
  (:refer-clojure :exclude [run!])
  (:require
   ["node:child_process" :as cp]
   ["node:fs" :as fs]
   ["node:os" :as os]
   ["node:path" :as path]
   [app.common.transit :as t]
   [penpot-cli.disk :as disk]
   [penpot-cli.turn :as turn]
   [promesa.core :as p]))

(def ^:private env (.. js/process -env))
(def ^:private code (or (.-PENPOT_CLI_WORKER env) (path/join (path/dirname (aget (.-argv js/process) 1)) "page.js")))
(def ^:private cores (let [n (js/parseInt (or (.-PENPOT_CLI_PAGES env) ""))] (if (pos? n) n (max 1 (quot (.-length (os/cpus)) 2)))))

(defn- start! []
  (let [child (cp/fork code #js [] #js {:execArgv #js ["--max-old-space-size=12288"] :windowsHide true :env env
                                        :stdio #js ["ignore" "ignore" (if (.-DEBUG env) "inherit" "ignore") "ipc"]})]
    (.on child "error" (fn [_] nil))
    ;; Windows leaves a program without a window on its slow cores (cli/full-speed.mjs)
    (when-let [lines (and (= "win32" (.-platform js/process)) (.-PENPOT_CLI_FULL_SPEED env))]
      (.unref (.on (cp/spawn "powershell" #js ["-NoProfile" "-NonInteractive" "-Command" (.replace lines "PID" (str (.-pid child)))] #js {:stdio "ignore" :windowsHide true}) "error" (fn [_] nil))))
    child))

(defonce ^:private spare (atom nil)) ;; one that has its renderer ready, so that a small change does not wait for it
(defn ready! "Leaves one page process ready." []
  (when-not @spare (let [c (start!)] (reset! spare c) (.once c "exit" (fn [] (when (identical? c @spare) (reset! spare nil)))))))
(defn- take-one! [] (let [c @spare] (reset! spare nil) (if (and c (.-connected c)) c (start!))))

(defonce ^:private busy (atom 0))
(defonce working (atom {})) ; process -> {:file :at :heard :step}: what each one does
(def beats "While it works, however long that is, a page process says every five seconds that it is there. Without a word for this long, in ms, it may be stuck." 11000)
(def silence "How long is waited from then on, in ms." (let [n (js/parseInt (or (.-PENPOT_CLI_SILENCE env) ""))] (if (pos? n) n 30000)))
(defn cancel! "Ends every page process that works: nobody waits for them." [] (doseq [^js c (keys @working)] (.kill c)))

(defn run!
  "Gives a task to a page process. Resolves to its answer, or to {:failed why :stack}: a process that ends by itself, or that is stuck, is an answer too."
  [task]
  (if (turn/gone?)
    (p/resolved {:failed "the one who asked has gone"})
    (let [out (disk/fresh "answer")]
      (swap! busy inc)
      (p/create (fn [ok _]
                  (let [^js c (take-one!) done (volatile! false) watch (volatile! nil)
                        end (fn [v] (when-not @done (vreset! done true) (js/clearInterval @watch) (swap! working dissoc c) (disk/drop! out)
                                                 (when (zero? (swap! busy dec)) (js/setTimeout #(when (zero? @busy) (ready!)) 200)) (ok v)))]
                    (swap! working assoc c {:file (:file task) :at (js/Date.now) :heard (js/Date.now)})
                    (vreset! watch (js/setInterval (fn [] (let [{:keys [heard step]} (get @working c)]
                                                            (when (and heard (> (- (js/Date.now) heard) (+ beats silence)))
                                                              (end {:failed (str "the page process said nothing for " (turn/seconds heard) (when step (str ", in " step)) " and was ended")}) (.kill c))))
                                                   (min 5000 beats)))
                    (.on c "message" (fn [^js m]
                                       (if (.-beat m)
                                         (when-not @done (swap! working update c #(cond-> (assoc % :heard (js/Date.now)) (.-step m) (assoc :step (.-step m)))))
                                         (end (if (.-failed m) {:failed (.-failed m) :stack (.-stack m)}
                                                  (try (t/decode-str (fs/readFileSync out "utf8")) (catch :default e {:failed (str "its answer cannot be read: " (ex-message e))})))))))
                    (.once c "exit" (fn [n s] (js/setTimeout #(end {:failed (str "the page process ended in the middle (" (or s n) ")")}) 50)))
                    (.send c (clj->js (assoc task :out out) :keyword-fn (fn [k] (subs (str k) 1))) (fn [e] (when e (end {:failed (str "the page process does not take its task: " (.-message e))}))))))))))

;; --- memory

(defonce ^:private used (atom {})) ;; file -> bytes that its process had at the end, the last time
(defn used! [id mb] (when mb (swap! used assoc id (* mb 1e6))))
(defn needs "How much memory the process of a file will take." [id with] (or (some-> (get @used id) (* 1.2)) (+ 1.5e9 (* 30 (reduce + (map disk/bytes-of (cons id with)))))))

(defonce ^:private promised (atom {:at 0 :free js/Infinity}))
(defn- free-memory
  "Windows also ends a program when the memory that it has promised to all of them is over, long before the real one is: the smaller of both."
  []
  (if (not= "win32" (.-platform js/process)) (p/resolved (os/freemem))
      (p/let [free (if (< (- (js/Date.now) (:at @promised)) 5000) (:free @promised)
                       (p/create (fn [ok _] (cp/execFile "powershell" #js ["-NoProfile" "-Command" "(Get-CimInstance Win32_OperatingSystem).FreeVirtualMemory"] #js {:windowsHide true :timeout 8000}
                                                         (fn [e out] (let [kb (js/parseFloat out) v (if (or e (js/isNaN kb)) js/Infinity (* 1024 kb))] (reset! promised {:at (js/Date.now) :free v}) (ok v)))))))]
        (min free (os/freemem)))))

(defn room?
  "Whether one more fits. `running`: [{:need :at}]; the ones that have just started have not taken theirs yet."
  [running need]
  (cond (empty? running) (p/resolved true)
        (>= (count running) cores) (p/resolved false)
        :else (p/let [free (free-memory)] (> (- free (reduce + (keep (fn [{:keys [need at]}] (when (< (- (js/Date.now) at) 40000) need)) running))) (+ need 6e9)))))
