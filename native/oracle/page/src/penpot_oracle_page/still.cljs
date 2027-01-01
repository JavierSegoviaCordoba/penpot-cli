;; What the program does between the page and the server: a layer that only has noise against what it was gets its old numbers back (`still` of
;; src/penpot_cli/history.cljs). So what the server ends with is not what the page ended with, and another engine needs both steps.
;;   node still.js <before> <page> <out>   folders of whole files, `*.transit`
(ns penpot-oracle-page.still
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [app.common.files.changes :as ch]
   [app.common.transit :as t]
   [cuerdas.core :as str]
   [penpot-cli.files :as files]
   [penpot-cli.history :as history]))

(defn main []
  (let [[before page out] (drop 2 (.-argv js/process)) read' (fn [folder name] (files/plain (t/decode-str (fs/readFileSync (path/join folder name) "utf8"))))]
    (fs/mkdirSync out #js {:recursive true})
    (doseq [name (fs/readdirSync page) :when (str/ends-with? name ".transit") :let [was (read' before name) now (read' page name) back (history/still (:data was) (:data now))]]
      (fs/writeFileSync (path/join out name) (t/encode-str (update now :data ch/process-changes back false)))
      (println name (count back) "layers with their old numbers again"))
    (.exit js/process 0)))
