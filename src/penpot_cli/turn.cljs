;; The command that has the program for itself: whether the one who asked for it is still there, and what it is doing. A write goes alone, so there is one at most.
(ns penpot-cli.turn)

(defonce now (atom nil)) ; {:what "run job.json" :at ms :gone? :writing?}

(defn begin! [what] (reset! now {:what what :at (js/Date.now)}))
(defn end! [] (reset! now nil))
(defn gone? "The one who asked has gone and nothing is written yet: there is nobody to work for." [] (let [{:keys [gone? writing?]} @now] (boolean (and gone? (not writing?)))))
(defn writing!
  "The first save comes now. From here to its end nobody can cut it: it is all written, or all put back."
  []
  (when (gone?) (throw (ex-info "refused: the one who asked has gone" {})))
  (when @now (swap! now assoc :writing? true)))
(defn step! "What it is doing, when no page process works." [text] (when @now (swap! now assoc :step text)))
(defn seconds "Since a moment, in words." [at] (let [s (js/Math.round (/ (- (js/Date.now) at) 1000))] (if (< s 60) (str s " s") (str (quot s 60) " min " (rem s 60) " s"))))
