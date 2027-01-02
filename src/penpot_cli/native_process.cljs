;; One process of the program in Rust for all the files that take the same library: it reads the library once, and it is given each file when that one is ready.
;; Each line that it is given is a file, and each line that it says is the answer of one. It ends by itself when nothing more comes, and with this program.
(ns penpot-cli.native-process
  (:require
   ["node:child_process" :as cp]
   ["node:fs" :as fs]
   ["node:os" :as os]
   ["node:readline" :as readline]
   [app.common.transit :as t]
   [penpot-cli.disk :as disk]
   [penpot-cli.pages :as pages]
   [promesa.core :as p]))

(def limit "How long a file may take, in ms: a page process that says nothing for this long is ended too." pages/silence)
(def rest-time "How long it waits for another file, in ms." 10000)
(defonce ^:private running (atom {})) ; job -> {:child :asked {file {:end :clock}} :bye}

(defn- json [x] (js/JSON.stringify (clj->js x :keyword-fn (fn [k] (subs (str k) 1)))))
(defn write-json! [word x] (let [path (disk/fresh word)] (fs/writeFileSync path (json x)) path))

(defn- settle! [{:keys [end clock child]} value]
  (js/clearTimeout clock)
  (swap! pages/working dissoc child)
  (p/resolve! end value))

(defn- answer! "The one who asked for a file has its answer." [job file value]
  (when-let [waiting (get-in @running [job :asked file])]
    (swap! running update-in [job :asked] dissoc file)
    (settle! waiting value)))

(defn- over!
  "It ended, or it has to: nobody is left waiting. It is not the one of that job any more before the first one knows, as who asks again does it at once."
  [job child value]
  (let [{now :child :keys [asked bye]} (get @running job)]
    (when (identical? child now)
      (js/clearTimeout bye)
      (swap! running dissoc job)
      (doseq [waiting (vals asked)] (settle! waiting value)))))

(defn- start! [program job]
  (let [path  (write-json! "native-job" (assoc job :files [] :more true :atOnce (.-length (os/cpus))))
        child (cp/spawn program #js [path] #js {:stdio #js ["pipe" "pipe" "pipe"] :windowsHide true})
        said  (volatile! "")]
    (swap! running assoc job {:child child :asked {}})
    (pages/full-speed! child)
    (.on (.-stdin child) "error" (fn [_] nil)) ; its end says more
    (.on (.-stderr child) "data" (fn [text] (vswap! said #(let [all (str % text)] (subs all (max 0 (- (count all) 2000)))))))
    (.on (.createInterface readline #js {:input (.-stdout child)}) "line"
         (fn [line] (when-let [answer (try (t/decode-str line) (catch :default _ nil))] (answer! job (:file answer) answer))))
    (.on child "error" (fn [e] (disk/drop! path) (over! job child {:why (str "it does not start: " (ex-message e))})))
    (.on child "close" (fn [code signal]
                         (disk/drop! path)
                         (over! job child {:why (str "it ended in the middle (" (or signal code) ")" (when (seq @said) (str ": " (.slice (.trim (.replace @said #"\s+" " ")) 0 300)))) :died? true})))
    child))

(defn- bye! "It is let go when no file comes for a while." [job]
  (when-let [{:keys [^js child asked]} (get @running job)]
    (when (empty? asked)
      (swap! running assoc-in [job :bye]
             (js/setTimeout (fn [] (when (and (identical? child (get-in @running [job :child])) (empty? (get-in @running [job :asked]))) (swap! running dissoc job) (.end (.-stdin child)))) rest-time)))))

(defn- give! [program job {:keys [file] :as wanted} id]
  (let [^js child (or (get-in @running [job :child]) (start! program job)) end (p/deferred) mark #js {:kill (fn [] (.kill child))}]
    (js/clearTimeout (get-in @running [job :bye]))
    (swap! pages/working assoc mark {:file id :at (js/Date.now) :heard (js/Date.now) :step "update, in Rust"})
    (swap! running assoc-in [job :asked file]
           {:end end :child mark :clock (js/setTimeout (fn [] (over! job child {:why (str "it did not end in " (/ limit 1000) " s")}) (.kill child)) limit)})
    (.write (.-stdin child) (str (json wanted) "\n"))
    (p/fnly (fn [_ _] (bye! job)) end)))

(defn- once "An answer names its file, so the same file asked for twice waits until the one before has its own." [program job {:keys [file] :as wanted} id]
  (if-let [{before :end} (get-in @running [job :asked file])] (p/mcat (fn [_] (once program job wanted id)) before)
          (give! program job wanted id)))

(defn ask!
  "Gives a file to the process of `job`, that starts if there is none. `wanted`: {:file :changes}, paths; `id`: which file that is. Resolves to its answer, or to {:why}.
  A process that dies can have had another file to blame, so the ones that it had are asked for once more."
  [program job wanted id]
  (p/let [answer (once program job wanted id)] (if (:died? answer) (once program job wanted id) answer)))
