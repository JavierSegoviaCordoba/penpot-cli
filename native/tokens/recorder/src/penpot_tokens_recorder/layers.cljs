;; What the tokens change in the layers of an invented file, when Penpot has it open. One file for each case, <folder>/<case>.transit:
;;   {:before the file once it is open, :redo {page-id [changes]}, :background {page-id colour}, :after {page-id objects}}
;; and <folder>/fonts.transit, the fonts that the cases name as Penpot has them. Only the changes that come from the tokens are taken: measuring texts
;; and laying out come after them.
(ns penpot-tokens-recorder.layers
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [app.common.files.changes :as ch]
   [app.common.transit :as t]
   [app.common.uuid :as uuid]
   [app.main.data.workspace.tokens.propagation :as dwtp]
   [app.main.fonts :as fonts]
   [app.main.store :as st]
   [penpot-cli.page :as page]
   [penpot-oracle.disk :as disk]
   [penpot-tokens-recorder.cases :as cases]
   [penpot-tokens-recorder.changes :as changes]
   [promesa.core :as p]))

(defn- write! [folder name data] (fs/writeFileSync (path/join folder (str name ".transit")) (t/encode-str data)))

(defn- from-tokens? [{:keys [origin]}]
  (contains? #{"update-shapes-buffer" "update-canvas-background" "update-guides"} (name origin)))

(defn- record-case! [folder name {:keys [file libs]}]
  (p/let [_       (page/open! {:file file :libs libs :profile {:id (uuid/next)}})
          before  (disk/plain (dissoc (:file (page/state)) :library-of))
          _       (st/emit! (dwtp/propagate-workspace-tokens))
          _       (p/delay 400) ; the values are worked out in promises. What the page does after it, as measuring, is not waited for
          {:keys [commits]} (page/drain!)
          _       (when (.. js/process -env -SHOW) (doseq [c commits x (:redo c)]
                                                                (println name (clojure.core/name (:origin c)) (:type x) (get-in before [:data :pages-index (:page-id x) :objects (:id x) :name]) (pr-str (mapv (juxt :attr :val :ignore-touched) (:operations x))))))
          redo    (into [] (comp (filter from-tokens?) (mapcat :redo)) commits)
          after   (ch/process-changes (:data before) redo false)]
    (page/close!)
    (write! folder name {:before before :libs libs :redo redo
                         :after (update-vals (:pages-index (:data (disk/plain {:data after}))) #(select-keys % [:objects :background :guides]))})))

(defn- used-fonts [] (into [] (filter #(contains? cases/families (:family %))) (vals @fonts/fontsdb)))

(defn record! [folder & only]
  (fs/mkdirSync folder #js {:recursive true})
  (p/do (page/start!)
        (write! folder "fonts" (used-fonts))
        (write! folder "changes" (changes/steps))
        (p/loop [l (cond->> cases/all (seq only) (filter (comp (set only) first)))]
          (when-let [[name make] (first l)]
            (p/do (record-case! folder name (make)) (p/recur (next l)))))))
