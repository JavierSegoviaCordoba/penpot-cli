(ns penpot-cli.pages-test
  (:require
   ["node:fs" :as fs]
   ["node:os" :as os]
   ["node:path" :as path]
   [cljs.test :refer [async deftest is]]
   [penpot-cli.pages :as pages]
   [penpot-cli.queue :as queue]
   [promesa.core :as p]))

;; there is no page.js beside the tests, so its process dies when it starts
(deftest a-page-process-that-dies-says-why
  (async done
    (->> (pages/run! {:file "a file" :steps []})
         (p/fmap (fn [{:keys [failed]}] (is (re-find #"^the page process ended in the middle \(1\): Error: Cannot find module .*page\.js" failed))))
         (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
         (p/fmap (fn [_] (done))))))

(def ^:private worker "A page process that dies as Node does when it has no memory, as many times as its task says, and then answers."
  "const fs = require('node:fs'); setTimeout(() => process.exit(0), 5000); process.on('disconnect', () => process.exit(0));
   process.once('message', task => {
     fs.appendFileSync(task.log, task.file + '\\n');
     const tries = fs.readFileSync(task.log, 'utf8').split('\\n').filter(x => x === task.file).length;
     if (tries <= task.dies) { fs.writeSync(2, 'FATAL ERROR: Reached heap limit Allocation failed - JavaScript heap out of memory\\n'); process.exit(134); }
     setTimeout(() => { fs.writeFileSync(task.answer, '[\"^ \",\"~:rows\",[]]'); process.send({ ok: true }, () => process.exit(0)); }, task.ms);
   });")

(deftest a-process-with-no-memory-is-started-again-by-itself
  (async done
    (let [dir (fs/mkdtempSync (path/join (os/tmpdir) "penpot-cli-pages-")) log (path/join dir "log.txt") code (path/join dir "worker.cjs") before (.. js/process -env -PENPOT_CLI_WORKER) memory queue/memory
          ask (fn [file dies ms] (pages/run! {:file file :dies dies :ms ms :log log}))]
      (fs/writeFileSync code worker)
      (set! queue/memory (fn [] (p/resolved {:free 1e12 :used {}}))) ; whatever the other programs of this computer leave: here they fit all three at once
      (set! (.. js/process -env -PENPOT_CLI_WORKER) code)
      (->> (p/let [[a b c] (p/all [(ask "beside" 0 1500) (ask "once" 1 0) (ask "always" 9 0)])]
             (is (= [{:rows []} {:rows []}] [a b]))
             (is (re-find #"^there is no memory for the page process of this file even alone: it needs more than" (:failed c)))
             (is (= {"beside" 1 "once" 2} (dissoc (frequencies (remove empty? (.split (fs/readFileSync log "utf8") "\n"))) "always"))))
           (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
           (p/fnly (fn [_ _]
                     (set! queue/memory memory)
                     (if before (set! (.. js/process -env -PENPOT_CLI_WORKER) before) (js-delete (.-env js/process) "PENPOT_CLI_WORKER"))
                     (fs/rmSync dir #js {:recursive true :force true})
                     (done)))))))
