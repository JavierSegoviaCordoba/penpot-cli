;; A script waits for whatever it wants, and can wait for something that never comes, as a command of the server that does not exist here. The page is alive then
;; and nobody else sees it: this ends it, and says for what it waited.
(ns penpot-cli.waiting
  (:require
   [promesa.core :as p]))

(def unanswered "How long is waited once something was asked that nobody answers here and nothing happens, in ms." 10000)
(def still "The same when it is not known for what, in ms." 120000)
(def every "How often it is looked at, in ms." 250)

(defn clock
  "`sign` gives when something happened in the page for the last time, `asked` what was asked and nobody answered, and `sending` how many things go to the server."
  [{:keys [asked] :as page}]
  (atom (assoc page :busy 0 :at (js/performance.now) :before (count (asked)))))
(defn during "What `promise` takes is not waiting without end: a `wait(60000)` was asked for." [clock promise]
  (swap! clock update :busy inc)
  (p/fnly (fn [_ _] (swap! clock #(-> % (update :busy dec) (assoc :at (js/performance.now))))) promise))

(defn- missing "The commands that were asked since the script began and that do not exist here." [clock]
  (into [] (comp (map first) (filter keyword?) (remove #{:fetch}) (map name) (distinct)) (drop (:before @clock) ((:asked @clock)))))

(defn in-time [clock promise]
  (let [ended (atom false) watch
        (p/create (fn [_ no]
                    (let [timer (atom nil)]
                      (reset! timer (js/setInterval
                                     (fn []
                                       (let [{:keys [busy at sign sending]} @clock quiet (- (js/performance.now) (max at (sign))) odd (missing clock)
                                             end (fn [why] (js/clearInterval @timer) (no (ex-info why {:type :timeout})))]
                                         (cond @ended (js/clearInterval @timer)
                                               (or (pos? busy) (pos? (sending))) nil
                                               (and (seq odd) (> quiet unanswered)) (end (str "the script waits for something that does not exist here: " (apply str (interpose ", " odd))))
                                               (> quiet still) (end (str "the script waits and nothing has happened for " (js/Math.round (/ still 1000)) " s: it never ends")))))
                                     every)))))]
    (p/fnly (fn [_ _] (reset! ended true)) (p/race [promise watch]))))
