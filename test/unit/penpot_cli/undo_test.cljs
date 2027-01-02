;; `undo` leaves every number as it was, also the ones that moved less than what anybody sees.
(ns penpot-cli.undo-test
  (:require
   ["node:fs" :as fs]
   ["node:os" :as os]
   ["node:path" :as path]
   [app.common.files.changes :as ch]
   [cljs.test :refer [async deftest is]]
   [penpot-cli.commands :as commands]
   [penpot-cli.example :refer [file layer set-of]]
   [penpot-cli.fake-server :as fake]
   [penpot-cli.gone-back :as gone-back]
   [penpot-cli.guard :as guard]
   [penpot-cli.history :as history]
   [penpot-cli.turn :as turn]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

(defn- in-turn [done work]
  (let [dir history/dir own (fs/mkdtempSync (path/join (os/tmpdir) "penpot-cli-undo-"))]
    (set! history/dir own)
    (turn/begin! "proof")
    (->> (p/do (work))
         (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
         (p/fnly (fn [_ _] (turn/end!) (set! history/dir dir) (fs/rmSync own #js {:recursive true :force true}) (done))))))

(defn- moved "A layer some thousandths away: as the page leaves a text when it lays it out again." [f label by]
  (let [s (layer (:data f) f label)] (set-of f label {:x (+ (:x s) by) :selrect (-> (:selrect s) (update :x + by) (update :x1 + by) (update :x2 + by)) :points (mapv #(update % :x + by) (:points s))})))

(defn- save! [f changes] (write/finish [{:file f :data (ch/process-changes (:data f) (vec changes) false) :redo (vec changes) :what "proof" :exact true}] {:allow guard/kinds}))

(deftest the-last-decimals-go-back-too
  (async done
    (in-turn done
      (fn []
        (let [f (file) there (fake/start f)]
          (fake/with there {}
            (fn [] (p/let [{:keys [job]} (save! (:file @there) [(moved f :words 0.0001) (moved f :one 0.0004) (set-of f :two {:name "Ours"})])
                           saved (layer (fake/data-of there) f :words) out (commands/undo {:job job})]
                     (is (not= (:x saved) (:x (layer (:data f) f :words))) "it was saved")
                     (is (= "SAVED" (:state out)))
                     (is (zero? (inst-ms (gone-back/taken-at (:id f) (js/Date. 1000))))
                         "what it took of a library before the undo is still to take")
                     (is (history/exact? (:data f) (fake/data-of there)))
                     (doseq [label [:words :one :two]] (is (= (dissoc (layer (:data f) f label) :modified-at) (dissoc (layer (fake/data-of there) f label) :modified-at))))))))))))
