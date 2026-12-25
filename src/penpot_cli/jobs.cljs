;; `run job.json`: many changes of several files as one thing, and its history. All the pieces are worked out in memory, one after the other, before
;; anything is written; one that cannot be done does not stop the ones after it, so that all the bad ones are known at once. Any bad: NOTHING WRITTEN,
;; the job is kept and `resume` runs it again with only that piece changed or left out.
;;   {"name": "new pay button", "allow": ["texts"], "verify": true | false | "must",
;;    "pieces": [{"piece": "library", "file": "Shop/Screens", "do": "update"},
;;               {"piece": "header", "file": "Shop/Screens", "pieces": [{"piece": "title", "do": "edit", "edits": [...]}, {"piece": "row", "do": "ops", "ops": [...]}]}]}
;; Names ("as": "$row") go from one piece to the next ones.
(ns penpot-cli.jobs
  (:require
   [clojure.string :as str]
   [clojure.walk :as walk]
   [penpot-cli.history :as history]
   [promesa.core :as p]))

(def ^:private fields
  "What each kind of piece takes, apart from piece, file, do, allow and note."
  {"accept" #{:library :since} "reset" #{:resets :keep} "switch" #{:id :values} "swap" #{:id :component :values} "ops" #{:ops} "edit" #{:edits} "update" #{}
   "themes" #{:themes :sets} "mend" #{:pages}})
(def ^:private needed {"accept" [:library] "reset" [:resets] "switch" [:id :values] "swap" [:id :component] "ops" [:ops] "edit" [:edits] "themes" [:themes]})

(defn flat
  "The pieces one after the other, each with its path (group/piece), the file and the permissions of its group."
  [pieces & [{:keys [path file allow]}]]
  (into [] (mapcat (fn [i {:keys [piece pieces] :as x}]
                     (let [path (str (when path (str path "/")) (or piece (str (inc i)))) up {:path path :file (or (:file x) file) :allow (into (vec allow) (:allow x))}]
                       (if pieces (flat pieces up) [(-> x (merge up) (dissoc :piece))])))
                   (range) pieces)))

(defn- wrong-in [{:keys [file path] :as piece} kinds]
  (let [kind (:do piece) odd (remove (into #{:path :file :do :allow :note} (get fields kind)) (keys piece))]
    (cond (not (contains? kinds kind)) (str "\"do\" is " (pr-str kind) "; it can be " (str/join ", " (sort (keys kinds))))
          (not (and (string? file) (re-matches #"[0-9a-f-]{36}" file))) "it has no file"
          (seq odd) (str "a piece " kind " does not take " (str/join ", " (map name odd)))
          :else (when-let [k (seq (remove #(some? (get piece %)) (get needed kind)))] (str "a piece " kind " needs " (str/join ", " (map name k)))))))

;; --- names

(defn- gives [piece] (into #{} (keep :as) (:ops piece)))
(defn- uses [piece]
  (into #{} (filter #(and (string? %) (str/starts-with? % "$"))) (tree-seq coll? seq (update piece :ops (partial mapv #(dissoc % :as))))))
(defn- waits-for "The bad piece whose name this one uses." [piece bad]
  (some (fn [b] (when (some (fn [n] (some #(or (= % n) (str/starts-with? % (str n "."))) (uses piece))) (gives (:def b))) (:piece b))) bad))
(defn- with-names [piece names]
  (if (= "ops" (:do piece)) piece (walk/postwalk #(if (and (string? %) (str/starts-with? % "$")) (if-let [v (get names %)] (str v) (throw (ex-info (str "there is no layer " %) {}))) %) piece)))

;; --- running

;; The last jobs stay in memory step by step: `resume` goes on from the first piece that is not the same.
(defonce ^:private kept (atom {}))
(defn- keep! [id m] (swap! kept #(-> (into {} (take-last 1 (sort-by (comp :at val) (dissoc % id)))) (assoc id (assoc m :at (js/Date.now))))))

(defn- brief [info] (into {} (filter (fn [[_ v]] (or (number? v) (string? v)))) info))

(defn- work
  "One piece on the job in memory `w`. {:w :row}: `w` as it was when the piece is bad."
  [{:keys [kinds guard secs now]} w piece bad dry]
  (let [t0 (now) row (fn [m] (merge {:piece (:path piece) :do (:do piece) :file (:file piece) :seconds (secs t0)} m))
        wait (waits-for piece bad)]
    (if wait
      {:w w :row (row {:state "waits" :why (str "it needs \"" wait "\"") :def piece})}
      (->> (p/do (p/let [[w' info] ((get kinds (:do piece)) w (assoc (with-names piece (:names w)) :dry dry))
                         found (guard w w' (:allow piece))]
                   (if (seq found)
                     {:w w :row (row {:state "bad" :why (str "it would do " (count found) " things that nobody asked for") :problems (vec (take 200 found)) :def piece})}
                     {:w w' :row (row {:state "good" :did (brief info) :name (some-> (get-in w' [:first (uuid (:file piece))]) :name)})})))
           (p/merr (fn [e] (p/resolved {:w w :row (row {:state "bad" :why (str/replace (or (ex-message e) (str e)) #"^refused: " "") :problems (:problems (ex-data e)) :def piece
                                                        :stack (when-not (or (:state (ex-data e)) (str/starts-with? (or (ex-message e) "") "refused")) (.-stack e))})})))))))

(defn- same-until "How many pieces of the last try are the same and were good." [old pieces]
  (count (take-while true? (map (fn [a b] (and (= (:piece a) b) (= "good" (:state (:row a))))) old pieces))))

(defn run
  "Runs a job, or runs one of the history again (`:resume` id, with `:fix` and `:without` already in it)."
  [{:keys [open verify end report stop! secs now] :as do'} {:keys [request dry ask id tries]}]
  (p/let [t0     (now)
          pieces (mapv #(update % :allow into (:allow request)) (flat (:pieces request)))
          name'  (or (:name request) "job")
          id     (or id (history/new-id name'))
          _      (when-not (or dry (history/request id)) (history/put-request! id request))
          put    (fn [m] (when-not dry
                           (history/put-record! (merge {:id id :name name' :job true :at (.toISOString (js/Date.)) :tries (inc (or tries 0)) :ask ask} m))))
          fail   (fn [why m] (put (merge {:state "NOTHING WRITTEN" :why why} m)) (stop! "NOTHING WRITTEN" why (merge {:job (when-not dry id)} m)))
          clean  (fn [rows] (mapv #(dissoc % :def) rows))
          twice  (into #{} (comp (filter #(> (val %) 1)) (map key)) (frequencies (map :path pieces)))
          wrong  (into [] (keep (fn [x] (when-let [w (if (twice (:path x)) "two pieces have this name" (wrong-in x (:kinds do')))] {:piece (:path x) :do (:do x) :state "bad" :why w}))) pieces)]
    (cond
      (empty? pieces) (fail "the job has no pieces" {})
      (seq wrong) (fail (str (count wrong) " of " (count pieces) " pieces are not well written") {:pieces wrong})
      :else
      (p/let [ids   (into [] (distinct) (mapcat #(cons (:file %) (:files %)) pieces))
              open' (p/merr #(p/resolved {:closed (ex-message %)}) (p/do (open ids dry)))
              _     (when (:closed open') (fail (str/replace (:closed open') #"^refused: " "") {}))
              revs  (into {} open')
              old   (get @kept id)
              n     (if (= revs (:revs old)) (same-until (:steps old) pieces) 0)
              steps (p/loop [steps (vec (take n (:steps old))) todo (drop n pieces)]
                      (if-let [x (first todo)]
                        (p/let [{:keys [w row]} (work do' (or (:w (peek steps)) {}) x (into [] (comp (map :row) (filter #(not= "good" (:state %)))) steps) dry)]
                          (p/recur (conj steps {:piece x :w w :row row}) (rest todo)))
                        steps))
              _     (keep! id {:revs revs :steps steps})
              rows  (into [] (map-indexed (fn [i s] (cond-> (:row s) (< i n) (assoc :again false :seconds 0)))) steps)
              w     (:w (peek steps))
              bad   (filterv #(not= "good" (:state %)) rows)]
        (if (seq bad)
          (fail (str (count bad) " of " (count rows) " pieces cannot be done: " (str/join ", " (map :piece bad))) {:pieces (clean rows)})
          (p/let [t1    (now)
                  looks (when-not (false? (:verify request)) (p/loop [todo (keys (:first w)) out []] (if-let [f (first todo)] (p/let [v (verify w (str f))] (p/recur (next todo) (conj out v))) out)))
                  odd   (filterv #(not= "RIGHT" (:state %)) looks)
                  t-look (secs t1)
                  short (mapv #(update % :faults (fn [l] {:count (count l) :first (vec (take 40 l))})) looks)
                  _     (when (and (= "must" (:verify request)) (seq odd)) (fail (str "the result would not be right: " (str/join ", " (map #(str (:file %) " " (count (:faults %)) " faults") odd))) {:pieces (clean rows) :verify short}))
                  t2    (now)
                  kept' {:id id :name name' :job true :tries (inc (or tries 0)) :ask ask :pieces (clean rows) :verify short}
                  out   (->> (p/do (end w name' {:dry dry :allow [] :record kept' :kinds-of-pieces (into #{} (mapcat :allow) pieces)}))
                             (p/merr (fn [e] (when-not (or dry (contains? #{"ROLLED BACK" "ROLLBACK FAILED"} (:state (ex-data e)))) (put (assoc kept' :state "NOTHING WRITTEN" :why (ex-message e))))
                                       (p/rejected (ex-info (ex-message e) (merge {:job (when-not dry id) :pieces (clean rows)} (ex-data e)) e)))))
                  _     (when (= "NOTHING TO CHANGE" (:state out)) (put (assoc kept' :state "NOTHING TO CHANGE")))]
            (when-not dry (swap! kept dissoc id))
            (merge out {:job (when-not dry id) :name name' :pieces (clean rows) :verify short :reports (report w) :names (update-vals (or (:names w) {}) str)
                        :look t-look :save (secs t2) :seconds (secs t0)})))))))

;; --- again

(defn- fix-list "`fix`: {\"3\": operation} changes or, with null, takes out the third one; a list is the new whole list." [l fix]
  (if-not (map? fix) fix
          (let [m (into {} (map (fn [[k v]] [(js/Number (name k)) v])) fix)]
            (when-let [odd (first (remove #(<= 1 % (count l)) (keys m)))] (throw (ex-info (str "refused: there is no operation " odd ", there are " (count l)) {})))
            (into [] (keep-indexed (fn [i x] (get m (inc i) x))) l))))

(defn- change [pieces path f]
  (into [] (keep-indexed (fn [i x]
                           (let [p (str (when path (str path "/")) (or (:piece x) (str (inc i)))) x' (f p x)]
                             (cond (nil? x') nil (:pieces x') (let [l (change (:pieces x') p f)] (when (seq l) (assoc x' :pieces l))) :else x'))))
        pieces))

(defn mended
  "The request of a job with only some pieces changed (`fix`: {\"group/piece\": {field: value} or null}) or left out (`without`: paths of pieces or groups)."
  [request fix without]
  (let [all   (atom #{}) _ (change (:pieces request) nil (fn [p x] (swap! all conj p) x))
        path  (fn [k] (let [k (if (keyword? k) (subs (str k) 1) k) l (if (contains? @all k) [k] (filterv #(str/ends-with? % (str "/" k)) @all))]
                        (if (= 1 (count l)) (first l) (throw (ex-info (str "refused: " (if (seq l) "several pieces are called" "there is no piece") " \"" k "\"; there are: " (str/join ", " (sort @all))) {})))))
        fix   (into {} (map (fn [[k v]] [(path k) v])) fix) out (into #{} (map path) without)
        ;; positions name the pieces without a name: they keep the one that they had
        named (fn named [l] (into [] (map-indexed (fn [i x] (cond-> (update x :piece #(or % (str (inc i)))) (:pieces x) (update :pieces named)))) l))]
    (update request :pieces
            (fn [l] (change (named l) nil (fn [p x] (cond (contains? out p) nil
                                                          (not (contains? fix p)) x
                                                          (nil? (get fix p)) nil
                                                          :else (reduce (fn [x [k v]] (if (contains? #{:ops :edits} k) (assoc x k (fix-list (get x k) v)) (if (nil? v) (dissoc x k) (assoc x k v)))) x (get fix p)))))))))

(defn again [{:keys [stop!] :as do'} {:keys [job fix without dry ask]}]
  (let [r (or (history/record job) (stop! "NOTHING WRITTEN" (str "no job " job)))
        request (or (history/request job) (stop! "NOTHING WRITTEN" (str "\"" job "\" is a command alone, not a job: write it again")))]
    (when (and (contains? #{"SAVED" "WRITING"} (:state r)) (not (:undone r))) (stop! "NOTHING WRITTEN" (str "\"" job "\" is saved already; `undo` it first to run it in another way")))
    (when (= "ROLLBACK FAILED" (:state r)) (stop! "NOTHING WRITTEN" (str "\"" job "\" could not be put back: `undo` it first")))
    (let [request' (mended request fix without)]
      (when-not dry (history/put-request! job request'))
      (run do' {:request request' :dry dry :ask ask :id job :tries (:tries r)}))))

;; --- the history

(defn listing [{:keys [last]}]
  {:jobs (into [] (comp (take (or last 20)) (map (fn [{:keys [id name state at seconds files pieces undone why tries]}]
                                                   {:id id :name name :state state :at at :seconds seconds :files (mapv :name files) :pieces (count pieces) :bad (count (remove #(= "good" (:state %)) pieces)) :undone undone :why why :tries tries})))
               (reverse (history/records)))})
(defn one [{:keys [job]}]
  (if-let [r (history/record job)] {:record r :request (some-> (history/request job) (clj->js :keyword-fn history/key-name))} {:error (str "no job " job) :state "NOTHING WRITTEN"}))
(defn after-crash
  "The program ended without an answer: how the command `ask` ended, once its cut write has gone back."
  [{:keys [ask]}]
  (if-let [{:keys [state why id files]} (some #(when (= ask (:ask %)) %) (reverse (history/records)))]
    (if (contains? #{"SAVED" "NOTHING TO CHANGE"} state)
      {:state state :job id :written (mapv (fn [e] {:name (:name e) :revn (:now e) :version (:version e) :read-back (:read-back e) :mb (:mb e) :parts (:parts e)}) files) :crash true}
      {:error (str "the program ended in the middle: " why) :state (if (= state "WRITING") "ROLLBACK FAILED" state) :job id})
    {:error "the program ended before it wrote anything" :state "NOTHING WRITTEN"}))
