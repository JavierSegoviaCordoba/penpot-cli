;; The program stays in memory between commands, so that files, fonts and the renderer are ready. Each line of its pipe is a command in JSON,
;; and its answer is another line.
(ns penpot-cli.main
  (:require
   ["node:net" :as net]
   ["node:readline" :as readline]
   [app.common.logging :as l]
   [app.common.uuid :as uuid]
   [app.wasm :as wasm]
   [cuerdas.core :as str]
   [penpot-cli.analysis :as analysis]
   [penpot-cli.commands :as commands]
   [penpot-cli.files :as files]
   [penpot-cli.idle :as idle]
   [penpot-cli.pages :as pages]
   [penpot-cli.turn :as turn]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

;; Two commands for the same file go one after the other; for different files they only share the processor.
(defonce queues (atom {}))

(defonce at-work (atom 0)) ; how many commands have not ended

(defonce started (atom (p/resolved nil)))

(defn- doing "What the page processes do now, in words." []
  (->> (vals @pages/working)
       (map (fn [{:keys [file name step at heard]}] (str "\"" (or name (:name (get @files/in-memory (uuid/uuid file))) file) "\"" (when step (str " " step)) ", " (turn/seconds at) (when (> (- (js/Date.now) heard) pages/beats) (str ", it may be stuck: not a word for " (turn/seconds heard))))))
       (str/join "; ")))

(defn- progress "What the one who asked is told while there is no answer." [asked begun?]
  (let [{:keys [what at]} @turn/now now (doing)]
    (cond (not @begun?) (str "waiting" (when what (str " for \"" what "\", that began " (turn/seconds at) " ago")) (when (seq now) (str ": " now)))
          :else (str "working, " (turn/seconds asked) (cond (seq now) (str ": " now) (:step @turn/now) (str ": " (:step @turn/now)))))))

(defn run-line
  "Runs a command when the ones before it for its files have ended. `reply` gets one line of JSON, and `tell` what it does meanwhile, every few seconds.
  `gone` is an atom with whether the one who asked has gone: then it does not start, and if it goes alone and writes nothing yet, it ends."
  [line reply tell gone]
  (let [json  (js->clj (js/JSON.parse line) :keywordize-keys true)
        ;; A job can have any file: it waits for all the ones before it, and the ones after wait for it.
        alone? (contains? #{"run" "fix" "resume" "undo" "after-crash" "edit" "ops" "script" "themes" "mend" "accept" "reset" "switch" "swap" "update" "restore" "server" "tag"} (:cmd json)) ; a write may reach other files: one at a time
        keys' (if alone? #{:all} (into #{} (remove nil?) (cons (:file json) (:files json))))
        asked (js/Date.now) begun? (atom false) ended? (atom false) what (str/join " " (remove nil? [(:cmd json) (or (:name json) (:path json))]))
        ticks (js/setInterval #(tell (progress asked begun?)) 10000)
        _     (swap! at-work inc)
        _     (add-watch gone :end (fn [_ _ _ v] (when (and v @begun? (not @ended?) alone?) (swap! turn/now assoc :gone? true) (when (turn/gone?) (pages/cancel!)))))
        before (p/all (into [@started] (if alone? (vals @queues) (map #(get @queues % (p/resolved nil)) (cons :all keys')))))
        run   (->> before
                   (p/mcat (fn [_] (when @gone (throw (ex-info "refused: the one who asked has gone" {})))
                             (reset! begun? true) (when alone? (turn/begin! what))
                             (p/do (commands/handle json))))
                   (p/fmap (fn [r] (p/let [note @started] (reply (js/JSON.stringify (clj->js (cond-> r (and note (map? r)) (assoc :note note))))) (when note (reset! started (p/resolved nil))))))
                   (p/merr (fn [e]
                             (let [text (or (ex-message e) (str e)) {:keys [state problems job pieces verify]} (ex-data e) known (or state (.startsWith text "refused"))]
                               ;; Nothing reaches the server before the door, and the door always says how it ended.
                               (reply (js/JSON.stringify (clj->js {:error text :state (or state "NOTHING WRITTEN") :problems problems :job job :pieces pieces :verify verify :stack (or (:stack (ex-data e)) (when-not known (.-stack e)))}))))
                             (p/resolved nil)))
                   (p/fmap (fn [r] (js/clearInterval ticks) (reset! ended? true) (swap! at-work dec) (when (and alone? @begun?) (turn/end!)) r)))]
    (doseq [k keys'] (swap! queues assoc k run))
    run))

(defn serve
  "Listens in `pipe`, only for this computer and this user. It ends with `stop`, or when it has had no work for a while (idle.cljs)."
  [pipe]
  (let [last (atom (js/Date.now))
        server (net/createServer
                (fn [^js socket]
                  (let [rl (.createInterface readline #js {:input socket}) gone (atom false)
                        write (fn [x] (when (.-writable socket) (.write socket (str x "\n"))))]
                    (.on socket "error" (fn [_] nil))
                    (.on socket "close" (fn [] (reset! gone true)))
                    (.on rl "line" (fn [line] (reset! last (js/Date.now))
                                     (if (= line "stop")
                                       ;; never in the middle of a write
                                       (->> (p/all (vals @queues)) (p/fmap (fn [_] (js/process.exit 0))))
                                       (run-line line
                                                 (fn [r] (reset! last (js/Date.now)) (write r))
                                                 (fn [text] (reset! last (js/Date.now)) (write (js/JSON.stringify #js {:progress text})))
                                                 gone)))))))]
    (.on server "error" (fn [_] (js/process.exit 0)))
    ;; a folder is only read: its pages are the ones of its analysis, in other processes
    (when-not (.. js/process -env -PENPOT_CLI_DESIGN) (pages/ready!))
    (.listen server pipe (fn [] (reset! started (p/catch (write/finish-history!) (fn [e] (str "the write that was cut could not be looked at: " (ex-message e)))))))
    (idle/watch! last #(js/process.exit 0) {:every 20000 :limit (* idle/limit 60000) :calm idle/calm :busy? #(pos? @at-work) :old? (idle/another-build (aget (.-argv js/process) 1)) :short? idle/short-of-memory?})))

(defn main []
  (l/setup! {:app :warn})
  (set! wasm/artifact-dir (.. js/process -env -PENPOT_CLI_RENDERER))
  (p/let [_ (wasm/init!)] (if (.-send js/process) (analysis/wait-for-task!) (serve (.. js/process -env -PENPOT_CLI_PIPE)))))
