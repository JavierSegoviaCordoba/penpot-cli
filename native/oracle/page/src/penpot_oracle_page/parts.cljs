;; Where the time and the memory of a page process go: one part at a time, the innermost one that is open. The memory is the one of the whole process,
;; looked at every few milliseconds by another thread, as the one of the page is busy for seconds.
(ns penpot-oracle-page.parts
  (:require
   ["node:perf_hooks" :refer [performance]]
   ["node:worker_threads" :refer [Worker]]
   [promesa.core :as p]))

(def ^:private most-parts 64)
(def ^:private every "How often the memory is looked at, in ms." 10)
(defonce ^:private now-part (js/Int32Array. (js/SharedArrayBuffer. 4)))
(defonce ^:private peaks (js/Float64Array. (js/SharedArrayBuffer. (* 8 most-parts))))
(defonce ^:private names (atom []))
(defonce ^:private open (atom [])) ; the parts that are open, the innermost one last
(defonce ^:private taken (atom {})) ; part -> {:seconds :waiting :times}
(defonce ^:private since (atom nil))

(def ^:private watch-code
  "const { workerData: { part, peaks, every } } = require('node:worker_threads');
   setInterval(() => { const i = Atomics.load(part, 0), now = process.memoryUsage.rss(); if (now > peaks[i]) peaks[i] = now; }, every);")
(defonce ^:private watcher (delay (.unref (Worker. watch-code #js {:eval true :workerData #js {:part now-part :peaks peaks :every every}}))))

(defn now "The innermost part that is open." [] (peek @open))
(defn- number-of [part]
  (let [i (.indexOf (to-array @names) part)]
    (if (neg? i) (dec (count (swap! names conj part))) i)))
(defn- mark! "Counts what passed for the part that was open until now." []
  (let [use' (.eventLoopUtilization performance) at (.now performance)]
    (when-let [[use0 at0] @since]
      (let [idle (.-idle (.eventLoopUtilization performance use' use0))]
        (swap! taken update (or (now) "other") (fn [m] (-> m (update :seconds + (/ (- at at0) 1000)) (update :waiting + (/ idle 1000)))))))
    (reset! since [use' at])))
(defn- look! [] (let [i (number-of (or (now) "other"))] (js/Atomics.store now-part 0 i) (aset peaks i (max (aget peaks i) (.rss (.-memoryUsage js/process))))))

(defn start! [] @watcher (mark!) (look!))
(defn enter! [part] (mark!) (swap! open conj part) (swap! taken update-in [part :times] inc) (look!))
(defn leave! "An error inside may have left others open." [part] (look!) (mark!) (swap! open (fn [l] (if-let [i (last (keep-indexed (fn [i x] (when (= x part) i)) l))] (subvec l 0 i) l))) (look!))

(defn call-inside [part f args]
  (enter! part)
  (let [r (try (apply f args) (catch :default e (leave! part) (throw e)))]
    (if (p/promise? r) (p/fnly (fn [_ _] (leave! part)) r) (do (leave! part) r))))

(defn inside
  "`f` as a part, until its promise ends if it gives one. The compiler calls each number of arguments by its own name, so each one is written; a function
  that takes any number of them (`&`) needs `inside-any`."
  [part f]
  (fn ([] (call-inside part f [])) ([a] (call-inside part f [a])) ([a b] (call-inside part f [a b])) ([a b c] (call-inside part f [a b c]))
    ([a b c d] (call-inside part f [a b c d])) ([a b c d e] (call-inside part f [a b c d e])) ([a b c d e g] (call-inside part f [a b c d e g]))
    ([a b c d e g h] (call-inside part f [a b c d e g h])) ([a b c d e g h i] (call-inside part f [a b c d e g h i])) ([a b c d e g h i j] (call-inside part f [a b c d e g h i j]))))
(defn- whole "A function of one argument and any others, called without the name that it has in the program: by that name it would find the one of `inside-any`."
  [f] (let [call (unchecked-get f "cljs$core$IFn$_invoke$arity$variadic")] (fn [a more] (call a more))))
(defn inside-any "As `inside`, for a function of one argument and any others." [part f] (let [f (whole f)] (fn [a & more] (call-inside part f [a more]))))

(defn summary "What each part took, in the order in which they came." []
  (mark!)
  {:parts (mapv (fn [part i] (-> (get @taken part) (assoc :part part :peak-mb (js/Math.round (/ (aget peaks i) 1e6))))) @names (range))
   :most-memory-mb (js/Math.round (/ (* 1024 (.-maxRSS (.resourceUsage js/process))) 1e6))
   :processor-seconds (let [u (.cpuUsage js/process)] (/ (+ (.-user u) (.-system u)) 1e6))})
