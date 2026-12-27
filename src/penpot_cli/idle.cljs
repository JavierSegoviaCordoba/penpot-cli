;; When a program that has nothing to do ends. It stays between commands so that the next one is fast, but it has some GB: it does not keep them from the
;; others when they are needed, nor when nobody can call it any more because there is another build. What it had read is on the disk (cache.cljs).
(ns penpot-cli.idle
  (:require
   ["node:fs" :as fs]
   ["node:os" :as os]
   [penpot-cli.queue :as queue]))

(def limit "Minutes; 0: it never ends by itself." (let [n (js/parseFloat (or (.. js/process -env -PENPOT_CLI_IDLE) ""))] (if (js/isNaN n) 15 n)))
(def calm "How long without work before it ends sooner than that, in ms." 60000)

(defn- stamp "Which build a program is of." [code] (try (.-mtimeMs (fs/statSync code)) (catch :default _ nil)))
(defn another-build "A function that says whether the code of this program is not the one with which it started." [code]
  (let [mine (stamp code)] (fn [] (not= mine (stamp code)))))
(defn short-of-memory? "What is free is so little that the queue would hardly start another job." [] (< (os/freemem) (* 2 queue/spare)))

(defn over? "Whether it is time to end, `quiet` ms after the last word of a command. Never while one works, however long it is without a word." [quiet {:keys [limit calm busy? old? short?]}]
  (and (pos? limit) (not (busy?)) (or (>= quiet limit) (and (>= quiet calm) (or (old?) (short?))))))

(defn watch!
  "Calls `end` once, when it is time. `last`: an atom with when the last word was."
  [last end {:keys [every] :as asked}]
  (let [timer (volatile! nil)]
    (vreset! timer (js/setInterval #(when (over? (- (js/Date.now) @last) asked) (js/clearInterval @timer) (end)) every))))
