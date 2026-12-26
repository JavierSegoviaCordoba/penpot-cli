;; The program stays in memory between commands, so that files, fonts and the renderer are ready. Each line of its pipe is a command in JSON,
;; and its answer is another line.
(ns penpot-cli.main
  (:require
   ["node:net" :as net]
   ["node:readline" :as readline]
   [app.common.logging :as l]
   [app.wasm :as wasm]
   [penpot-cli.commands :as commands]
   [penpot-cli.pages :as pages]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

;; Two commands for the same file go one after the other; for different files they only share the processor.
(defonce queues (atom {}))

(defonce started (atom (p/resolved nil)))

(defn run-line
  "Runs a command when the ones before it for its files have ended. `reply` gets one line of JSON."
  [line reply]
  (let [json  (js->clj (js/JSON.parse line) :keywordize-keys true)
        ;; A job can have any file: it waits for all the ones before it, and the ones after wait for it.
        alone? (contains? #{"run" "fix" "resume" "undo" "after-crash" "edit" "ops" "script" "themes" "mend" "accept" "reset" "switch" "swap" "update" "restore" "server" "tag"} (:cmd json)) ; a write may reach other files: one at a time
        keys' (if alone? #{:all} (into #{} (remove nil?) (cons (:file json) (:files json))))
        before (p/all (into [@started] (if alone? (vals @queues) (map #(get @queues % (p/resolved nil)) (cons :all keys')))))
        run   (->> before
                   (p/mcat (fn [_] (p/do (commands/handle json))))
                   (p/fmap (fn [r] (p/let [note @started] (reply (js/JSON.stringify (clj->js (cond-> r (and note (map? r)) (assoc :note note))))) (when note (reset! started (p/resolved nil))))))
                   (p/merr (fn [e]
                             (let [text (or (ex-message e) (str e)) {:keys [state problems job pieces verify]} (ex-data e) known (or state (.startsWith text "refused"))]
                               ;; Nothing reaches the server before the door, and the door always says how it ended.
                               (reply (js/JSON.stringify (clj->js {:error text :state (or state "NOTHING WRITTEN") :problems problems :job job :pieces pieces :verify verify :stack (or (:stack (ex-data e)) (when-not known (.-stack e)))}))))
                             (p/resolved nil))))]
    (doseq [k keys'] (swap! queues assoc k run))
    run))

(defn serve
  "Listens in `pipe`, only for this computer and this user. It ends with `stop`, or after PENPOT_CLI_IDLE minutes without work."
  [pipe]
  (let [last (atom (js/Date.now)) idle (js/Number (or (.. js/process -env -PENPOT_CLI_IDLE) 60))
        server (net/createServer
                (fn [^js socket]
                  (let [rl (.createInterface readline #js {:input socket})]
                    (.on socket "error" (fn [_] nil))
                    (.on rl "line" (fn [line] (reset! last (js/Date.now))
                                     (if (= line "stop")
                                       ;; never in the middle of a write
                                       (->> (p/all (vals @queues)) (p/fmap (fn [_] (js/process.exit 0))))
                                       (run-line line (fn [r] (reset! last (js/Date.now)) (when (.-writable socket) (.write socket (str r "\n")))))))))))]
    (.on server "error" (fn [_] (js/process.exit 0)))
    (pages/ready!)
    (.listen server pipe (fn [] (reset! started (p/catch (write/finish-history!) (fn [e] (str "the write that was cut could not be looked at: " (ex-message e)))))))
    (when (pos? idle) (js/setInterval #(when (> (- (js/Date.now) @last) (* idle 60000)) (js/process.exit 0)) 60000))))

(defn main []
  (l/setup! {:app :warn})
  (set! wasm/artifact-dir (.. js/process -env -PENPOT_CLI_RENDERER))
  (p/let [_ (wasm/init!)] (serve (.. js/process -env -PENPOT_CLI_PIPE))))
