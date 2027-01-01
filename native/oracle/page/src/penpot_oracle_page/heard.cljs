;; What a page process gives and is given: every commit of the page in its order, with what made it, and every answer of the server.
(ns penpot-oracle-page.heard
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [app.common.transit :as t]
   [app.main.data.changes :as dch]
   [app.main.store :as st]
   [beicon.v2.core :as rx]
   [cuerdas.core :as str]
   [penpot-oracle-page.parts :as parts]
   [promesa.core :as p]))

(def folder "Where this process leaves what it heard." (str (.. js/process -env -PENPOT_ORACLE_RECORD) "/" (js/Date.now) "-" js/process.pid))
(defonce ^:private commits (atom []))
(defonce step (atom nil)) ; the one of the task that is being done

(defn write! [name data] (let [file (path/join folder name)] (fs/mkdirSync (path/dirname file) #js {:recursive true}) (fs/writeFileSync file data)))
(defn transit! [name data] (write! name (t/encode-str data)))
(defn json! [name data] (write! name (str (js/JSON.stringify (clj->js data) nil 2) "\n")))

(defn- hear [event]
  (when (dch/commit? event)
    (let [{:keys [redo-changes undo-changes] :as commit} @event]
      (swap! commits conj (-> (select-keys commit [:file-id :origin :tags :undo-group :stack-undo? :save-undo? :ignore-wasm? :translation? :skip-component-sync?])
                              (assoc :step @step :part (parts/now) :at (js/performance.now) :redo redo-changes :undo undo-changes))))))
(defonce ^:private listening (delay (rx/subs! hear st/stream)))
(defn listen! [] @listening)

;; The page calls it with eight arguments; the ninth is only for whoever asks whether there is anything to take.
(defonce ^:private syncs (atom []))
(defn counting-syncs "Keeps what each sync of the page was asked for and gave. `f`: how it is called; `f'`: the function as it was." [f f']
  (fn
    ([changes group asset-type file-id asset-id library-id libraries current]
     (let [at (js/performance.now) r (f' changes group asset-type file-id asset-id library-id libraries current)]
       (swap! syncs conj {:step @step :asset-type asset-type :asset-id asset-id :library-id library-id :changes (count (:redo-changes r)) :ms (- (js/performance.now) at)})
       r))
    ([changes group asset-type file-id asset-id library-id libraries current early-return?]
     (f changes group asset-type file-id asset-id library-id libraries current early-return?))))

(defonce ^:private refusals (atom []))
(defn refused! "What the guard found in a step, before what the task allows is taken out." [found]
  (swap! refusals conj {:step @step :found (mapv (fn [m] (-> (select-keys m [:kind :id :page :name :what]) (update-vals #(if (keyword? %) (name %) (str %))))) found)})
  (json! "guard.json" @refusals) found)

(defn commits! "One line for each commit to read it, and all of them whole." []
  (transit! "commits.transit" @commits)
  (transit! "syncs.transit" @syncs)
  (json! "commits.json" (mapv (fn [i {:keys [file-id origin tags step part redo at]}]
                                {:number i :step step :part part :file (str file-id) :origin (str origin) :tags (mapv str tags) :at (js/Math.round at) :changes (count redo) :types (frequencies (map (comp name :type) redo))})
                              (range) @commits)))

(defn keeping "A question to the server whose answer is kept." [f kind name-of]
  (fn [a b]
    (p/let [r (f a b)]
      (if (instance? js/ArrayBuffer r)
        (write! (str kind "/" (str/replace (name-of a b) #"[^A-Za-z0-9._-]+" "_")) (js/Buffer.from r))
        (transit! (str kind "/" (name-of a b) ".transit") r))
      r)))
