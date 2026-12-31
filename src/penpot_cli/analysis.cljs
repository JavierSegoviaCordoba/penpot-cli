;; The analysis of a design: what is wrong in each file, and whether its fixes can be done, with their pictures, or what looks different since a version. No file needs another one but its libraries, that
;; are only read, so each one is a job of its own, in a process of its own (the program with a task instead of a pipe), and the queue starts as many as fit.
(ns penpot-cli.analysis
  (:require
   ["node:fs" :as fs]
   [app.common.transit :as t]
   [app.common.uuid :as uuid]
   [penpot-cli.changed :as changed]
   [penpot-cli.doors :as doors]
   [penpot-cli.files :as files]
   [penpot-cli.fixes :as fixes]
   [penpot-cli.looking :as looking]
   [penpot-cli.pages :as pages]
   [penpot-cli.queue :as queue]
   [penpot-cli.verify :as verify]
   [penpot-cli.work :as work]
   [promesa.core :as p]))

(defn one-by-one [f l] (p/loop [l (seq l) out []] (if l (p/let [r (f (first l))] (p/recur (next l) (conj out r))) out)))

;; A fault has one fix, or some `:proposals` that a person chooses from: `button-same-text:2` is the second one.
(defn numbered [{:keys [proposals] :as x}]
  (map-indexed (fn [i o] (let [n (str ":" (inc i))] (-> (dissoc x :proposals) (merge o {:ask true}) (update :id str n) (update :short str n) (update :long str n) (assoc :of (:long x))))) proposals))
(defn one-by-fix "Every fix alone, also each proposal; what has none stays." [faults] (into [] (mapcat #(if (seq (:proposals %)) (numbered %) [%])) faults))

(defn as-pieces [faults] (mapv (fn [x] (assoc (:piece x) :piece (:long x))) faults))

;; --- one file

(defn- found-in "The faults of a file. `more`: the ones that rules from outside found, of the same form but with `:file-id`." [names more id]
  (p/let [f (files/read-file (uuid/uuid id)) libs (work/libs-of f) {:keys [tokens fonts]} (work/values-or-none f)
          l (:faults (verify/faults f libs tokens {} (work/rules) fonts)) called (get names (keyword id) (:name f))]
    (into [] (map #(assoc % :file-id id))
          (into (cond-> (fixes/faults f called libs l tokens) (and (nil? tokens) (work/uses-tokens? f)) (conj (fixes/no-theme f called))) (comp (filter #(= id (:file-id %))) (map #(assoc % :file called))) more))))
(defn- shots
  "Pictures of the boards of those faults: board -> combination of themes -> path. `now`: the files as they are in a job in memory."
  [{:keys [out combinations scale back]} dir faults now]
  (p/let [_ (fs/mkdirSync (str out "/" dir) #js {:recursive true})
          l (one-by-one (fn [[id l]] (looking/picture {:file id :what (into [] (comp (map :board-id) (distinct)) l) :combinations combinations :scale (or scale 2) :out (str out "/" dir) :around 24 :back (or back "#ffffff") :whole true :now-is (get now (uuid/uuid id))}))
                        (group-by (comp :file :piece) faults))]
    (reduce (fn [m {:keys [id themes path]}] (assoc-in m [id (vec themes)] path)) {} (mapcat :pictures l))))

(defn turns
  "The fixes in the turns that they are tried in. A person chooses one proposal of each fault, so two of the same one are never in a turn: the second would be done over what the first one did. What needs no choice goes first, without any proposal in its pictures."
  [faults]
  (->> faults (reduce (fn [[seen out] {:keys [of] :as x}] (let [n (if of (get seen of 1) 0)] [(cond-> seen of (assoc of (inc n))) (update out n (fnil conj []) x)])) [{} (sorted-map)]) second vals vec))

(defn trials
  "Tries those fixes, `try'` some of them at once: (fn [faults]) promise of {:bad {fault: why not} :now files}. One that could not be done after others is tried again without
  them, from the file as it is, so its reason is its own. [{:done [faults] :now files}] and {fault: why not}, as {:runs :bad}."
  [try' faults]
  (p/loop [left (seq (turns faults)) runs [] bad {}]
    (if (empty? left) {:runs runs :bad bad}
        (p/let [l (first left) r (try' l) failed (filterv #(contains? (:bad r) (:long %)) l) done (filterv #(not (contains? (:bad r) (:long %))) l)
                again? (and (seq failed) (seq done))]
          (p/recur (if again? (cons failed (rest left)) (next left))
                   (cond-> runs (seq done) (conj {:done done :now (:now r)}))
                   (if again? bad (into bad (map (fn [x] [(:long x) (get (:bad r) (:long x))])) failed)))))))

(defn worth-trying "The faults with a fix, of the rules of the extension `from` or of all of them: to try one takes a while." [from faults]
  (filterv #(and (:fix %) (or (nil? from) (= from (:from %)))) (one-by-fix faults)))

(defn- tried
  "Does the fixes of a file in memory: {:bad {fault: why not} :before :after pictures of its boards}."
  [{:keys [out] :as asked} faults]
  (if (empty? faults) {}
      (p/let [{:keys [runs bad]}
              (trials (fn [l] (p/let [{:keys [w rows]} (doors/work-out (mapv #(assoc % :path (:piece %)) (as-pieces l)) {:dry true :first true :alone true})]
                                {:now (:now w) :bad (into {} (keep (fn [x] (when (not= "good" (:state x)) [(:piece x) (:why x)]))) rows)}))
                      faults)
              runs   (when out (into [] (comp (map (fn [r] (update r :done (partial filterv #(and (:board-id %) (not (:of %))))))) (filter (comp seq :done))) runs))
              before (when (seq runs) (shots asked "before" (into [] (mapcat :done) runs) {}))
              after  (one-by-one (fn [[i {:keys [done now]}]] (shots asked (if (zero? i) "after" (str "after-" (inc i))) done now)) (map-indexed vector runs))]
        {:bad bad :before before :after (reduce (partial merge-with merge) {} after)})))

(defn- faults-of
  "All that is said of a file: {:faults :bad :before :after}. `try`: whether its fixes are tried too. The ids of the faults are given again with the ones of the others."
  [{:keys [file names more from] :as asked}]
  (p/let [l    (found-in names more file)
          done (when (:try asked) (tried asked (worth-trying from (fixes/with-ids l))))]
    (assoc done :faults l)))
(defn look-at "What is asked of one file: `look` \"changed\", its difference with a version, or its faults." [asked]
  (if (= "changed" (:look asked)) (changed/look-at asked) (faults-of asked)))

;; --- all of them

(def ^:private small "In bytes: a design that is not bigger is looked at here, as a process of its own costs more than its analysis." 5e6)

(defn of-files
  "{:looks [what `look-at` says of each file] :failed [{:file :why}]}. A process that dies says why, and the other files are still looked at."
  [{:keys [files names more versions kind] :or {kind :analysis} :as asked}]
  (p/let [files  (vec (distinct files))
          sizes  (when (next files) (one-by-one #(files/weigh (uuid/uuid %)) files))
          of     (fn [id] (-> (dissoc asked :files :cmd :ask :kind :versions) (assoc :file id :since (get versions (keyword id)) :name (get names (keyword id)) :names (select-keys names [(keyword id)]) :more (filterv #(= id (:file-id %)) more))))]
    (if (or (nil? (next files)) (and (every? some? sizes) (<= (reduce + sizes) small)))
      (p/fmap (fn [l] {:looks l}) (one-by-one #(look-at (of %)) files))
      (p/let [l (p/all (map (fn [[id size]] (pages/run! (of id) {:kind kind :file id :size (or size 150e6)}))
                            (sort-by #(- (or (second %) js/Infinity)) (map vector files sizes))))
              by-file (zipmap (map first (sort-by #(- (or (second %) js/Infinity)) (map vector files sizes))) l)]
        {:looks (into [] (comp (map by-file) (remove :failed)) files)
         :failed (into [] (keep (fn [id] (when-let [why (:failed (by-file id))] {:file id :why why}))) files)}))))

;; --- the process of one file

(defn wait-for-task! "It answers as a page process does (pages.cljs), and ends." []
  (let [say (fn [m f] (.send js/process (clj->js m) f)) end (fn [m] (say m (fn [] (js/process.exit 0))))
        beat (fn [] (when (.-connected js/process) (say {:beat true :step (some :step (vals @pages/working)) :memory (+ (.rss (.-memoryUsage js/process)) (queue/used))} (fn [_] nil))))]
    (.on js/process "disconnect" (fn [] (js/process.exit 0)))
    ;; a page that tries the fixes takes as much memory as this process: while it works, this one keeps only the faults
    (reset! pages/while-waiting (fn [] (files/let-go!) (reset! work/token-cache {}) (when-let [clean (.-gc js/globalThis)] (clean))))
    (.once js/process "message"
           (fn [task]
             (let [{:keys [answer] :as task} (js->clj task :keywordize-keys true)]
               (beat)
               (js/setInterval beat 5000)
               (->> (p/do (look-at (dissoc task :answer)))
                    (p/fmap (fn [r] (if @pages/starved? (end {:failed "a page of it had no memory" :starved true}) (do (fs/writeFileSync answer (t/encode-str r)) (end {:ok true})))))
                    (p/merr (fn [e] (end {:failed (or (ex-message e) (str e)) :stack (when-not (ex-data e) (.-stack e))}) (p/resolved nil)))))))))
