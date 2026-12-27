;; How much memory each job took, kept on the disk of the user from one run to the next one: what is guessed from the size of a file is only for the first time.
(ns penpot-cli.learned
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [penpot-cli.log :as log]))

(def place "nil: it is only known while this program lives." (not-empty (.. js/process -env -PENPOT_CLI_MEMORY)))
(def ^:private most-jobs 500)

(defn- read-all [] (try (into {} (js->clj (js/JSON.parse (fs/readFileSync place "utf8")))) (catch :default _ {})))
(defonce ^:private took (atom nil)) ; "kind id" -> [bytes that it had at most, the size of what it was given]
(defn- known [] (or @took (reset! took (if place (read-all) {}))))
(defn- name-of [kind id] (str (name kind) " " id))

(defn need "How much memory a job will take: what it took the last time, for its size of now, with some more; or a guess." [kind id size]
  (let [[bytes before] (get (known) (name-of kind id))]
    (if bytes (* 1.15 bytes (if (and (pos? size) (pos? before)) (max 1 (/ size before)) 1))
        (+ 1.5e9 (* 30 size)))))

(defn took! "A job ended, or died, having had that much at most. Several programs may write: each one adds what it knows, and the file is changed at once.
  `died?`: it had no memory, so it needs more than that." [kind id size bytes died?]
  (when (and (pos? bytes) (or (not died?) (> bytes (first (get (known) (name-of kind id) [0])))))
    (known)
    (swap! took assoc (name-of kind id) [bytes size])
    (when place
      (let [new (str place "." js/process.pid) mine (get @took (name-of kind id)) all (assoc (read-all) (name-of kind id) mine)]
        (try (fs/mkdirSync (path/dirname place) #js {:recursive true})
             (fs/writeFileSync new (js/JSON.stringify (clj->js (into {} (take-last most-jobs all)))))
             (fs/renameSync new place)
             (catch :default e (log/log! "memory" (ex-message e)) (try (fs/rmSync new #js {:force true}) (catch :default _ nil))))))))
