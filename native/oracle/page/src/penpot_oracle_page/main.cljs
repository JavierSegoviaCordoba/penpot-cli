;; The page process of the program as it is (penpot-cli.worker), heard: what it is asked, every commit, its answer, and the time and the memory of each part.
;; It decides nothing and changes nothing: each function that is a part is called as it was. The program uses it with PENPOT_CLI_WORKER=<this file>.
;;   PENPOT_ORACLE_RECORD=<folder>   each process leaves a folder in it
;;   PENPOT_ORACLE_ALONE=1           for an invented file that no server has: it has no libraries and no fonts of its own
;;   PENPOT_ORACLE_PROFILE=1         and a profile of the processor, that makes it slower
(ns penpot-oracle-page.main
  (:require
   ["node:fs" :as fs]
   ["node:inspector" :as inspector]
   ["node:path" :as path]
   [app.common.logic.libraries :as cll]
   [app.main.data.workspace.wasm-text :as dwwt]
   [app.render-wasm.api :as wasm.api]
   [penpot-cli.carrying :as carrying]
   [penpot-cli.following :as following]
   [penpot-cli.guard :as guard]
   [penpot-cli.laying-out :as laying-out]
   [penpot-cli.operations :as operations]
   [penpot-cli.page :as page]
   [penpot-cli.server :as server]
   [penpot-cli.updating :as updating]
   [penpot-cli.worker :as worker]
   [penpot-oracle-page.heard :as heard]
   [penpot-oracle-page.parts :as parts :refer [inside]]
   [potok.v2.core :as ptk]
   [promesa.core :as p]))

(defn- keep-files! "The files of a task are of the program, that drops them." [task]
  (doseq [kind ["given" "was"] [id file] (js/Object.entries (or (unchecked-get task kind) #js {}))]
    (let [to (path/join heard/folder kind (str id ".transit"))] (fs/mkdirSync (path/dirname to) #js {:recursive true}) (fs/copyFileSync file to))))

(defn- event-part "The name of the part that an event of the page is." [event] (str "event " (name (ptk/type event))))

(defn- name-parts! []
  (set! cll/generate-sync-file-changes (heard/counting-syncs (inside "sync: what has to change" cll/generate-sync-file-changes) cll/generate-sync-file-changes))
  (set! dwwt/get-wasm-text-new-size (inside "measuring texts" dwwt/get-wasm-text-new-size))
  (set! wasm.api/propagate-modifiers (inside "layout" wasm.api/propagate-modifiers))
  (set! page/open! (inside "opening the file" page/open!))
  (set! page/go! (inside "opening another page" page/go!))
  (let [event! page/event!] (set! page/event! (fn [& events] (parts/call-inside (event-part (first events)) event! events))))
  (set! following/follow! (inside "follow" following/follow!))
  (set! following/in-their-place! (inside "swapped pieces in their place" following/in-their-place!))
  (set! following/thin-new! (inside "lines of new drawings" following/thin-new!))
  (set! following/faults (inside "checks" following/faults))
  (set! carrying/carry! (inside "keep" carrying/carry!))
  (set! carrying/carry-align! (inside "keep the alignment" carrying/carry-align!))
  (set! laying-out/lay-out-page! (inside "laying out a page again" laying-out/lay-out-page!))
  (set! laying-out/frame-drawings! (parts/inside-any "drawings in their frame" laying-out/frame-drawings!))
  (set! laying-out/keep-own-places! (inside "own places" laying-out/keep-own-places!))
  (let [problems guard/problems] (set! guard/problems (fn [before after libs asked & more] (heard/refused! (parts/call-inside "guard" problems (list* before after libs asked more))))))
  (let [ops! operations/run-ops! update! updating/run-update! n (volatile! -1) next! (fn [f] (fn [x] (reset! heard/step (vswap! n inc)) (f x)))]
    (set! operations/run-ops! (next! (inside "operations" ops!)))
    (set! updating/run-update! (next! (inside "update" update!))))
  (when (.. js/process -env -PENPOT_ORACLE_ALONE) (set! server/rpc (fn [_ _] (p/resolved []))))
  (set! server/rpc (heard/keeping server/rpc "server" (fn [cmd {:keys [file-id id]}] (str cmd "-" (or file-id id)))))
  (set! server/asset (heard/keeping server/asset "assets" (fn [address _] address))))

(defn- profile! "Gives what ends it." []
  (if-not (.. js/process -env -PENPOT_ORACLE_PROFILE)
    (fn [])
    (let [s (inspector/Session.)]
      (.connect s) (.post s "Profiler.enable") (.post s "Profiler.setSamplingInterval" #js {:interval 1000}) (.post s "Profiler.start")
      (fn [] (.post s "Profiler.stop" (fn [_ r] (heard/write! "page.cpuprofile" (js/JSON.stringify (.-profile r)))))))))

(defn main []
  (let [run worker/run]
    (name-parts!)
    (set! worker/run
          (fn [task]
            (let [as-js (clj->js task) end-profile! (profile!) begun (js/performance.now)]
              (fs/mkdirSync heard/folder #js {:recursive true})
              (keep-files! as-js)
              (heard/json! "task.json" as-js)
              (parts/start!)
              (->> (p/do (page/start!) (heard/listen!) ((inside "reading, and the rest" run) task))
                   (p/fnly (fn [_ e]
                             (let [seconds (/ (- (js/performance.now) begun) 1000) took (parts/summary)]
                               (end-profile!)
                               (when (fs/existsSync (:answer task)) (fs/copyFileSync (:answer task) (path/join heard/folder "answer.transit")))
                               (heard/commits!)
                               (heard/json! "took.json" (assoc took :seconds seconds :failed (some-> e ex-message)))))))))))
  (worker/main))
