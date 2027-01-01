;; Files on disk for the page processes: what the server said, as it came, and what a job has changed. Only for this run of the program.
(ns penpot-cli.disk
  (:require
   ["node:fs" :as fs]
   ["node:os" :as os]
   ["node:path" :as path]
   [app.common.transit :as t]))

(def ^:private place
  (delay (let [up (path/join (os/tmpdir) "penpot-cli") mine (path/join up (str js/process.pid))
               lives? (fn [pid] (try (js/process.kill (js/Number pid) 0) true (catch :default e (= "EPERM" (.-code e)))))]
           (fs/mkdirSync up #js {:recursive true})
           (doseq [d (fs/readdirSync up) :when (and (re-matches #"\d+" d) (not (lives? d)))] (fs/rmSync (path/join up d) #js {:recursive true :force true}))
           (fs/mkdirSync mine #js {:recursive true})
           (.on js/process "exit" (fn [_] (try (fs/rmSync mine #js {:recursive true :force true}) (catch :default _ nil))))
           mine)))

(defonce ^:private n (atom 0))
(defn fresh "A path that nobody has." [word] (.replaceAll (path/join @place (str word "." (swap! n inc) ".transit")) "\\" "/"))
(defn folder "A folder of this program for files that are not in transit." [word] (let [p (.replaceAll (path/join @place word) "\\" "/")] (fs/mkdirSync p #js {:recursive true}) p))
(defn drop! [& paths] (doseq [p paths :when p] (try (fs/rmSync p #js {:force true}) (catch :default _ nil))))

(defonce ^:private kept (atom {})) ;; id -> {:data the very same data that is written there :path :bytes}
(defn- keep! [id data text]
  (let [path (fresh (str id)) old (get @kept id)]
    (fs/writeFileSync path text)
    (swap! kept assoc id {:data data :path path :bytes (.-length text) :before (:path old)})
    (drop! (:before old))
    path))
(defn put! "What the server said of a file, before it is touched." [id data text] (keep! id data text))
(defn path-of "Where a file is on disk as it is now; it is written if nobody did." [{:keys [id data] :as file}]
  (let [k (get @kept id)] (if (identical? data (:data k)) (:path k) (keep! id data (t/encode-str file)))))
(defn write! [word v] (let [p (fresh word)] (fs/writeFileSync p (t/encode-str v)) p))
(defn bytes-of [id] (:bytes (get @kept id) 0))
(defn forget! "The memory of a file, not what is on disk: a page process can be reading it." [id] (when (get @kept id) (swap! kept update id assoc :data nil)))
