;; The clock and what is said with DEBUG=1.
(ns penpot-cli.log)

(defn now [] (js/performance.now))

(defn secs [a] (/ (js/Math.round (- (now) a)) 1000))

(def debug? (some? (.. js/process -env -DEBUG)))

(defn log! [& xs] (when debug? (.error js/console (apply str (.toFixed (/ (now) 1000) 2) " " (interpose " " xs)))))
