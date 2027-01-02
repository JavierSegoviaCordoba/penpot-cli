;; Runs the functions of Penpot that the crate has to equal, on invented cases, and writes what they answer.
;;   node recorder.js values <cases.json> <answers.json>   the value of each token (values.cljs)
;;   node recorder.js layers <folder>                       what the tokens change in the layers of small files (layers.cljs)
;;                                                          with PENPOT_CLI_RENDERER, the folder build/penpot/renderer
;;   node recorder.js booleans <questions> <file>           the lines of some booleans (booleans.cljs), with PENPOT_CLI_RENDERER too
(ns penpot-tokens-recorder.main
  (:require
   [penpot-tokens-recorder.booleans :as booleans]
   [penpot-tokens-recorder.layers :as layers]
   [penpot-tokens-recorder.values :as values]
   [promesa.core :as p]))

(defn main []
  (let [[what & args] (drop 2 (js->clj js/process.argv))]
    (->> (p/do (case what "values" (apply values/record! args) "layers" (apply layers/record! args) "booleans" (apply booleans/record! args)))
         (p/fnly (fn [_ e] (when e (js/console.error (or (.-stack e) e)) (when-let [d (ex-data e)] (js/console.error (pr-str d)))) (js/process.exit (if e 1 0)))))))
