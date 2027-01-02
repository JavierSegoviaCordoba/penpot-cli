;; Works out the pieces of a job, many files at once: a file waits only for the libraries that it uses and that the job is still changing. When a library ends,
;; what changed in it goes to every file that uses it, and from there on if that one is a library too. All of it in memory: nothing is written here.
;; An item: {:file id :pieces [piece] :update {library #{kinds allowed}}}, what is left to do in one file.
(ns penpot-cli.tree
  (:require
   [app.common.files.changes :as ch]
   [app.common.uuid :as uuid]
   [clojure.string :as str]
   [penpot-cli.disk :as disk]
   [penpot-cli.files :as files]
   [penpot-cli.native :as native]
   [penpot-cli.needs :refer [blocked from? gives in-order not-tried uses]]
   [promesa.core :as p]))

;; --- what each kind of piece is for the page

(defn- step-of [{:keys [do ops edits resets keep id values component themes sets pages code redo library]}]
  (case do
    "ops" {:do "ops" :ops ops} "script" {:do "script" :code code}
    "edit" {:do "ops" :ops (mapv #(assoc % :op "set") edits)}
    "reset" {:do "ops" :ops [{:op "reset" :ids resets :keep (if (sequential? keep) keep (boolean keep))}]}
    "switch" {:do "ops" :ops [{:op "switch" :id id :values values}]}
    "swap" {:do "ops" :ops [(cond-> {:op "swap" :id id :component component} values (assoc :props values) library (assoc :library library))]}
    "themes" {:do "themes" :themes themes :sets sets} "mend" {:do "pages" :pages pages}
    "changes" {:do "changes" :changes (disk/write! "changes" redo)}))

(defn- prepare
  "The steps of an item, one after the other: {:steps [{:piece :step :libs}]}, where a piece that cannot be done has :bad and one with nothing to do has :nothing."
  [{:keys [behind stale? with-pictures look links odd free!]} w {:keys [file pieces update]} {:keys [dry alone]}]
  (p/let [f (look w file) _ (when (and free! (not dry)) (free! f))
          ;; what comes by itself from a library of the job is done anyway: to try it before would be all its work twice
          old (when (seq pieces) (behind f w {:try? (not= "update" (:do (first pieces))) :but (set (keys update))})) direct (p/fmap #(into {} (map (juxt :id identity)) %) (links file))
          ;; what its own "update" says is also for the ones that come by themselves from a library of the job
        said  (filter #(= "update" (:do %)) pieces) follow (boolean (some :follow said)) keep (into [] (comp (mapcat :keep) (distinct)) said)
        first' (when (seq update) [{:own true :libs (vec (keys update)) :step {:do "update" :libraries (mapv str (keys update)) :keep keep :follow follow :allow (into [] (distinct) (concat (mapcat identity (vals update)) (mapcat :allow said)))}}])]
    (p/loop [l (seq pieces) taken (set (keys update)) out (vec first')]
      (if-let [piece (first l)]
        (p/let [piece (if (= "odd" (:resets piece)) (p/let [ids (odd f w)] (assoc piece :resets ids)) piece)
                add (fn [libs step] (conj out {:piece piece :libs libs :step (assoc step :allow (:allow piece))})) no (fn [& why] (conj out {:piece piece :bad (apply str why)}))
              left (remove #(taken (:id %)) old)]
          (case (:do piece)
            "update" ;; `all`: also from the libraries that the file is said to have already: a mark of date does not prove that its copies are right
            (let [libs (if (:all piece) (into [] (remove taken) (keys direct)) (mapv :id left))]
                       (p/let [due (or (seq libs) (seq out) (stale? f w))]
                         (p/recur (next l) (into taken libs) (if due (add libs {:do "update" :keep keep :follow follow :libraries (mapv str libs)}) (conj out {:piece piece :nothing true})))))
            "accept" (let [lid (uuid/uuid (:library piece))]
                       (if (get direct lid) (p/recur (next l) (conj taken lid) (add [lid] {:do "update" :libraries [(str lid)]}))
                           (p/recur (next l) taken (no "\"" (:name f) "\" does not use that library"))))
            (if (and (seq left) (not= "changes" (:do piece)))
              (p/recur (next l) taken (no "\"" (:name f) "\" is behind its library " (str/join ", " (map #(str "\"" (:name %) "\"") left)) ": `update` it first, then run this again"))
              (p/let [r (p/catch (p/do (p/fmap #(step-of (assoc piece :ops %)) (with-pictures file (:ops piece) dry))) (fn [e] {::bad (ex-message e)}))]
                (p/recur (next l) taken (if (::bad r) (no (str/replace (::bad r) #"^refused: " "")) (add [] r)))))))
        {:steps (if alone out (in-order out))}))))

(defn- task
  "What the page process is given: the file and its libraries as the job has them now, and as they were before it."
  [{:keys [look links]} w file steps {:keys [dry verify rules]}]
  (p/let [rows (links file) f (look w file) ids (into #{} (comp (map :id) (filter #(or (get-in w [:now %]) (not (:is-indirect (first (filter (comp #{%} :id) rows))))))) rows)
          libs (p/all (mapv #(look w %) ids))
          was  (filter #(get-in w [:now %]) (conj ids file))]
    {:file (str file) :given (into {} (map (fn [f] [(str (:id f)) (disk/path-of f)])) (cons f libs)) :names (:names w) :rules rules :dry (boolean dry)
     :was (into {} (map (fn [id] [(str id) (disk/write! "was" (get-in w [:first id]))])) was)
     :steps steps :verify (when verify {:declared (update-keys (:declared w) str) :rules rules})}))

;; --- the end of an item

(defn- used-by?
  "Whether the file uses any of what changed in the library."
  [{:keys [data]} lid {:keys [comps assets tokens?]} own-tokens?]
  (or (and tokens? own-tokens?)
      (let [comps (set comps) other (into #{} (map second) assets)]
        (boolean (some (fn [{:keys [objects]}]
                         (some (fn [s] (or (and (= lid (:component-file s)) (comps (:component-id s)))
                                           (and (seq other) (some other (filter uuid? (tree-seq coll? seq (select-keys s [:fills :strokes :shadow :content :typography-ref-id])))))))
                               (vals objects)))
                       (vals (:pages-index data)))))))

(defn- taken "The file has all that the library has now: it is said to the server once all is saved." [{:keys [mark!]} w file libs]
  (reduce (fn [w lid] (-> w (update :fresh (fnil conj #{}) [file lid]) (update :after (fnil conj []) #(mark! file lid)))) w libs))

(defn- add-item "One item for each file: what comes for a file that is waiting goes with it." [queue {:keys [file pieces update]}]
  (if-let [i (first (keep-indexed (fn [i x] (when (= file (:file x)) i)) queue))]
    (clojure.core/update queue i (fn [x] (-> x (clojure.core/update :pieces into pieces) (clojure.core/update :update #(merge-with into % update)))))
    (conj queue {:file file :pieces (vec pieces) :update update})))

(defn- goes-on
  "What changed in a file goes to the ones that use it: [w queue]."
  [{:keys [users-of changed look source-of]} {:keys [w] :as st} was file allow]
  (p/let [now (get-in w [:now file]) what (when (and now (not (identical? (:data now) (:data was)))) (changed (:data was) (:data now)))]
    (if-not (or (seq (:comps what)) (seq (:assets what)) (:tokens? what)) st
      (p/let [users (users-of now)]
        (p/loop [l (seq (remove #{file} users)) st st]
          (if-let [id (first l)]
            (p/let [f (look (:w st) id)]
              (p/recur (next l)
                       (cond
                         (not (used-by? f file what (= file (source-of f)))) st
                         ;; `first`: only the files that the job names; the others are said, to be updated right behind
                         (and (:only st) (not ((:only st) id))) (assoc-in st [:later id] (:name f))
                         :else
                               (let [times (inc (get-in st [:times [file id]] 0))]
                                 (when (> times 8) (throw (ex-info (str "\"" (:name now) "\" and \"" (:name f) "\" change each other without end") {})))
                                 (-> st (assoc-in [:times [file id]] times) (update :queue add-item {:file id :pieces [] :update {file (set allow)}}))))))
            st))))))

(defn- ended
  "Puts the answer of a page process in the job."
  [{:keys [look put] :as doors} {:keys [w] :as st} {:keys [file steps]} answer]
  (p/let [f0 (look w file) name' (:name f0)
          row (fn [{:keys [piece own]} m] (merge {:piece (if own (str name' ": update") (:path piece)) :do (if own "update" (:do piece)) :file (str file) :name name' :own own} m))
          rows (if (:failed answer) (repeat {:failed (:failed answer) :stack (:stack answer)}) (:rows answer))]
    (let [st (loop [st st l steps rows rows]
               (if-let [{:keys [piece libs bad nothing waits] :as s} (first l)]
                 (cond
                   waits   (recur (update st :rows conj (row s (not-tried piece waits))) (next l) rows)
                   ;; its process could not go on after another piece: it is tried again in a new one
                   (and (:broken answer) (empty? rows)) (update st :queue add-item {:file file :pieces (into [] (comp (keep :piece) (remove (fn [p] (some #(= (:path p) (:piece %)) (:rows st))))) l) :update {}})
                   bad     (recur (update st :rows conj (row s {:state "bad" :why bad :seconds 0 :def piece})) (next l) rows)
                   nothing (recur (update st :rows conj (row s {:state "good" :did {:libraries 0} :seconds 0})) (next l) rows)
                   :else
                   (let [{:keys [failed skipped problems stack redo asked declared returned foreign seconds engine]} (first rows) row (fn [s m] (row s (cond-> m engine (assoc :engine engine))))]
                     (recur (cond
                              skipped (update st :rows conj (row s (not-tried piece (or (:path (:piece (nth (filterv :step steps) skipped))) (str name' ": update")))))
                              failed (update st :rows conj (row s {:state "bad" :why failed :problems problems :stack stack :seconds seconds :def piece}))
                              :else  (-> st
                                         (update :w (fn [w] (let [now (or (get-in w [:now file]) f0)]
                                                              (-> (if (seq redo) (put w f0 (ch/process-changes (:data now) redo false) redo asked) w)
                                                                  (update :declared #(merge-with into % declared))
                                                                  (as-> w (taken doors w file libs))))))
                                         (update :rows conj (row s {:state "good" :did {:changes (count redo) :libraries (count libs)} :returned returned :seconds seconds}))
                                         (update :foreign into (map (fn [[lid redo]] [lid redo piece])) foreign)))
                            (next l) (next rows))))
                 st))]
      (-> st (update-in [:w :names] merge (:names answer))
          (cond-> (:faults answer) (assoc-in [:w :faults file] {:now (:faults answer) :had (:had answer)}))))))

(defn- many? "Whether the job has more files than the ones that stay in memory." [{:keys [links-of]}] (> (count links-of) files/most-files))

(defn- at-rest "A file that is done does not wait for the others in memory, unless it is a library of them." [{:keys [rest!]} {:keys [w links-of] :as st} file]
  (if (and rest! (many? st) (not-any? #(some #{file} %) (vals links-of))) (p/fmap #(assoc st :w %) (p/do (rest! w file))) st))

(defn- settle-item [doors st {:keys [file item] :as run} answer]
  (p/let [doors (cond-> doors (:was-file answer) (update :look (fn [look] (fn [w id] (if (and (= id file) (nil? (get-in w [:now id]))) (:was-file answer) (look w id))))))
          was ((:look doors) (:w st) file) st (ended doors (assoc st :foreign []) run answer)
          allow (into [] (distinct) (concat (mapcat :allow (:pieces item)) (mapcat identity (vals (:update item)))))
          st (reduce (fn [st [lid redo piece]]
                       (update st :queue add-item {:file lid :pieces [{:path (str (:path piece) ": update main") :do "changes" :redo redo :allow (:allow piece)}] :update {}}))
                     st (:foreign st))]
    ;; with a bad piece nothing will be written: only what was asked is still looked at
    (if (or (:alone st) (some #(not= "good" (:state %)) (:rows st))) st (p/fmap #(at-rest doors % file) (goes-on doors st was file allow)))))

;; --- the order

(defn- ready
  "The part of an item that can be done now, or nil: [now later]."
  [{:keys [queue running w links-of]} {:keys [file pieces] :as item}]
  (let [busy (into (into #{} (map :file) (remove #(identical? % item) queue)) (keys running))
        elsewhere (into #{} (mapcat gives) (concat (mapcat :pieces (remove #(identical? % item) queue)) (mapcat (comp :pieces :item) (vals running))))
        ok? (fn [piece] (not-any? #(from? elsewhere %) (uses piece))) [now later] (split-with ok? pieces)]
    (when (and (not (contains? running file)) (not-any? busy (disj (set (get links-of file)) file)) (or (seq now) (empty? pieces)))
      [(assoc item :pieces (vec now)) (when (seq later) {:file file :pieces (vec later) :update {}})])))

(defn- next-item
  "The item to start now: libraries that others wait for come first. When all wait for each other, the first one goes."
  [{:keys [queue running links-of] :as st}]
  (let [waiting (fn [{:keys [file]}] (count (filter #(some #{file} (get links-of (:file %))) queue)))
        l (sort-by (juxt (comp - waiting) (comp - disk/bytes-of :file)) queue)]
    (or (some (fn [x] (when-let [r (ready st x)] (cons x r))) l)
        (when (and (empty? running) (seq queue)) (let [x (first queue)] [x x nil])))))

(defn- full?
  "Whether a job of many files has enough of them in memory to be worked out. Each one takes as long to be read as the program in Rust to do it, so more of them would only wait: two that
  are big, or four."
  [{:keys [running] :as st}]
  (and (many? st) (native/asked?) (or (>= (count running) 4) (and (>= (count running) 2) (> (transduce (map disk/bytes-of) + (keys running)) 1.5e8)))))

(defn- start "Everything that waits for no library goes to the queue of the processes, that starts what this computer has room for." [{:keys [links look] :as doors} st opts]
  (p/loop [st st]
    (p/let [new   (remove #(contains? (:links-of st) %) (map :file (:queue st)))
            rows  (p/all (mapv (fn [id] (p/fmap (fn [l] [id (mapv :id (remove :is-indirect l))]) (links id))) new))
            st    (update st :links-of into rows)
            full  (full? st)
            [x now later] (when-not full (next-item st))
            f     (when x (look (:w st) (:file now)))
            stop  (fn [piece] (when-let [why (blocked st (:file now) piece)] (merge {:piece (:path piece) :do (:do piece) :file (str (:file now)) :name (:name f)} (not-tried piece why))))]
      (cond
        (or full (nil? x)) st
        (some stop (:pieces now))
        (p/let [rows (keep stop (:pieces now)) now (update now :pieces #(into [] (remove stop) %))]
          (p/recur (-> st (update :rows into rows)
                       (update :queue (fn [q] (cond-> (into [] (remove #(identical? % x)) q) later (add-item later) (or (seq (:pieces now)) (seq (:update now))) (add-item now)))))))
        :else
        (p/let [w (:w st) file (:file now) {:keys [steps]} (prepare doors w now opts)
                asked (into [] (keep :step) steps) paths (atom (into [] (keep :changes) asked))
                ;; what the process reads is written when its turn comes, that can be much later
                make (fn [] (p/let [t (task doors w file asked opts)] (swap! paths into (vals (:was t))) t))
                size (reduce + (map disk/bytes-of (cons file (get-in st [:links-of file]))))
                ;; a script can send pictures to the server
                again? (or (boolean (:dry opts)) (not-any? #(= "script" (:do %)) asked))]
          ;; never a binding of `p/let`, that would wait for its end before the next one starts
          (p/recur (-> st (assoc-in [:running file] {:file file :item now :steps steps :paths paths
                                                     :end (p/fmap (fn [r] [file r]) (if (seq asked) (native/run! make {:file (str file) :size size :again? again? :updates? (boolean (some #(= "update" (:do %)) asked)) :there #(look w (uuid/uuid %))}) (p/resolved {:rows []})))})
                       (update :queue (fn [q] (cond-> (into [] (remove #(identical? % x)) q) later (add-item later)))))))))))

(defn work-out
  "Does the pieces in memory. `:alone` in the options: only to look, so what changes in a library does not go on to its files. {:w the job :rows [{:piece :state good|bad|waits :why :problems}]}, all of them, so that every bad one is known at once."
  [doors w pieces opts]
  (p/loop [st {:w w :rows [] :running {} :links-of {} :doors doors :foreign [] :alone (:alone opts)
               :only (when (:first opts) (into #{} (map (comp uuid/uuid :file)) pieces))
               :queue (reduce (fn [q p] (add-item q {:file (uuid/uuid (:file p)) :pieces [p] :update {}})) [] pieces)}]
    (p/let [st (start doors st opts)]
      (if (empty? (:running st))
        (let [place (into {} (map-indexed (fn [i p] [(:path p) i])) pieces)]
          {:w (:w st) :later (into {} (map (fn [[id n]] [(str id) n])) (:later st)) :rows (vec (sort-by #(get place (:piece %) 1e9) (:rows st)))})
        (p/let [[file answer] (p/race (mapv :end (vals (:running st))))
                run (get-in st [:running file]) st (settle-item doors (update st :running dissoc file) run answer)]
          (apply disk/drop! @(:paths run))
          (p/recur st))))))
