;; `run job.json`: many changes of several files as one thing, and its history. All the pieces are worked out in memory, one after the other, before
;; anything is written; one that cannot be done does not stop the ones that do not need it, so that all the bad ones are known at once, and the ones that need it are
;; not tried. Any bad: NOTHING WRITTEN, the job is kept and `resume` runs it again with only that piece changed or left out. With `independent`, what does not need
;; the bad ones is saved (branches.cljs), as one thing too.
;;   {"name": "till chips", "allow": ["texts"], "verify": true | false | "must" | "all" (true, and says every fault),
;;    "independent": true  (saves what does not need the pieces that fail)
;;    "first": true  (a library is saved with the files that the job names; the others that use it are said, to be updated right behind)
;;    "pieces": [{"piece": "library", "file": "07", "do": "accept"},
;;               {"piece": "header", "file": "07", "pieces": [{"piece": "title", "do": "edit", "edits": [...]}, {"piece": "row", "do": "ops", "ops": [...]}]}]}
;; Names ("as": "$row") go from one piece to the next ones.
(ns penpot-cli.jobs
  (:require
   [clojure.string :as str]
   [penpot-cli.branches :as branches]
   [penpot-cli.guard :as guard]
   [penpot-cli.history :as history]
   [penpot-cli.turn :as turn]
   [promesa.core :as p]))

(def ^:private fields
  "What each kind of piece takes, apart from piece, file, do, allow and note."
  {"accept" #{:library} "script" #{:code} "reset" #{:resets :keep} "switch" #{:id :values} "swap" #{:id :component :values :library} "ops" #{:ops} "edit" #{:edits} "update" #{:keep :all :follow}
   "themes" #{:themes :sets} "mend" #{:pages}})
(def ^:private needed {"accept" [:library] "reset" [:resets] "switch" [:id :values] "swap" [:id :component] "ops" [:ops] "script" [:code] "edit" [:edits] "themes" [:themes]})

(defn flat
  "The pieces one after the other, each with its path (group/piece), the file and the permissions of its group, and which group of the first ones it is in."
  [pieces & [{:keys [path file allow group]}]]
  (into [] (mapcat (fn [i {:keys [piece pieces] :as x}]
                     (let [path (str (when path (str path "/")) (or piece (str (inc i)))) up {:path path :file (or (:file x) file) :allow (into (vec allow) (:allow x)) :group group}]
                       (if pieces (flat pieces (update up :group #(or % path))) [(-> x (merge up) (dissoc :piece))])))
                   (range) pieces)))

(defn- wrong-in [{:keys [file path] :as piece}]
  (let [kind (:do piece) odd (remove (into #{:path :file :do :allow :note :group} (get fields kind)) (keys piece))
        unknown (remove #(guard/known? (keyword %)) (:allow piece))]
    (cond (not (contains? fields kind)) (str "\"do\" is " (pr-str kind) "; it can be " (str/join ", " (sort (keys fields))))
          (not (and (string? file) (re-matches #"[0-9a-f-]{36}" file))) "it has no file"
          (seq unknown) (str "\"allow\" does not know " (str/join ", " (map pr-str unknown)) "; it can be " (str/join ", " (sort (map name guard/kinds))))
          (seq odd) (str "a piece " kind " does not take " (str/join ", " (map name odd)))
          :else (when-let [k (seq (remove #(let [v (get piece %)] (and (some? v) (not (and (#{:ops :edits :resets} %) (coll? v) (empty? v))))) (get needed kind)))] (str "a piece " kind " needs " (str/join ", " (map name k)))))))

(defn failure "Which pieces failed, and which were not tried, or were `left` out, because of them." [rows & [left]]
  (let [named (fn [state] (map :piece (filter #(= state (:state %)) rows))) bad (named "bad") waits (named "waits")]
    (str (count bad) " of " (count rows) " pieces cannot be done: " (str/join ", " bad)
         (when (seq waits) (str "; " (count waits) (if (next waits) " were" " was") (if left " left out because of that: " " not tried because of that: ") (str/join ", " waits))))))

;; --- running

(defn run
  "Runs a job, or runs one of the history again (`:resume` id, with `:fix` and `:without` already in it)."
  [{:keys [open compute verify end report stop! secs now] :as doors} {:keys [request dry ask id tries independent]}]
  (p/let [t0     (now)
          pieces (mapv #(update % :allow into (:allow request)) (flat (:pieces request)))
          name'  (or (:name request) "job")
          alone? (boolean (or independent (:independent request)))
          id     (or id (when-not dry (history/new-id name')))
          _      (when-not (or dry (history/request id)) (history/put-request! id request))
          put    (fn [m] (when-not dry
                           (history/put-record! (merge {:id id :name name' :job true :at (.toISOString (js/Date.)) :tries (inc (or tries 0)) :ask ask} m))))
          fail   (fn [why m] (put (merge {:state "NOTHING WRITTEN" :why why} m)) (stop! "NOTHING WRITTEN" why (merge {:job (when-not dry id)} m)))
          clean  (fn [rows] (mapv #(dissoc % :def) rows))
          twice  (into #{} (comp (filter #(> (val %) 1)) (map key)) (frequencies (map :path pieces)))
          wrong  (into [] (keep (fn [x] (when-let [w (if (twice (:path x)) "two pieces have this name" (wrong-in x))] {:piece (:path x) :do (:do x) :state "bad" :why w}))) pieces)]
    (cond
      (empty? pieces) (fail "the job has no pieces" {})
      (seq wrong) (fail (str (count wrong) " of " (count pieces) " pieces are not well written") {:pieces wrong})
      :else
      (p/let [ids   (into [] (distinct) (map :file pieces))
              open' (p/merr #(p/resolved {:closed (ex-message %)}) (p/do (open ids dry)))
              _     (when (:closed open') (fail (str/replace (:closed open') #"^refused: " "") {}))
              opts  {:dry dry :first (:first request) :verify (not (false? (:verify request)))}
              {:keys [w rows later left refused lacks]} (->> (p/do (if alone? (branches/work-out doors pieces opts) (compute pieces opts)))
                                                       ;; a file that cannot be read, or that somebody has open
                                                       (p/merr (fn [e] (if (str/starts-with? (str (ex-message e)) "refused: ") (p/resolved {:refused (ex-message e) :lacks (:lacks (ex-data e))}) (p/rejected e)))))
              _     (when refused (fail (str/replace refused #"^refused: " "") (if lacks {:lacks lacks} {})))
              without (when (seq left) (failure (concat rows left) true))
              place (into {} (map-indexed (fn [i p] [(:path p) i])) pieces)
              all   (if (seq left) (vec (sort-by #(get place (:piece %) 1e9) (concat rows left))) rows)
              ;; what the engine should know how to do is not left out, as a piece that is wrong: nothing is saved until it is mended, or until a page is asked for
              lacks (some (comp :lacks :engine) all)]
        (if (or lacks (empty? rows) (some #(not= "good" (:state %)) rows))
          (fail (failure all (boolean (seq left))) (cond-> {:pieces (clean all)} lacks (assoc :lacks lacks)))
          (p/let [t1    (now)
                  looks (when-not (false? (:verify request)) (p/loop [todo (keys (:first w)) out []] (if-let [f (first todo)] (p/let [v (verify w (str f))] (p/recur (next todo) (conj out v))) out)))
                  odd   (filterv #(not= "RIGHT" (:state %)) looks)
                  t-look (secs t1)
                  short (mapv #(update % :faults (fn [l] {:count (count l) :kinds (frequencies (map (comp name :attr) l)) :first (cond->> l (not= "all" (:verify request)) (take 40) true vec)})) looks)
                  _     (when (and (= "must" (:verify request)) (seq odd)) (fail (str "the result would not be right: " (str/join ", " (map #(str (:file %) " " (count (:faults %)) " faults") odd))) {:pieces (clean all) :verify short}))
                  t2    (now)
                  kept' {:id id :name name' :job true :tries (inc (or tries 0)) :ask ask :pieces (clean all) :left-out without :verify short}
                  out   (->> (p/do (end w name' {:dry dry :allow [] :record kept' :kinds-of-pieces (into #{} (comp (remove (comp (set (map :piece left)) :path)) (mapcat :allow)) pieces)}))
                             ;; Once something was sent, what the write keeps of it is what puts it back: it is not written over.
                             (p/merr (fn [e] (when (and (not dry) (= "NOTHING WRITTEN" (:state (turn/last-word e)))) (put (assoc kept' :state "NOTHING WRITTEN" :why (ex-message e))))
                                       (p/rejected (ex-info (ex-message e) (merge {:job (when-not dry id) :pieces (clean all)} (ex-data e)) e)))))
                  _     (when (= "NOTHING TO CHANGE" (:state out)) (put (assoc kept' :state "NOTHING TO CHANGE")))]
            (merge out {:left-out without :later later :job (when-not dry id) :name name' :pieces (clean all) :verify short :reports (report w) :names (or (:names w) {})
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

(defn again [{:keys [stop!] :as do'} {:keys [job fix without dry ask independent]}]
  (let [r (or (history/record job) (stop! "NOTHING WRITTEN" (str "no job " job)))
        request (or (history/request job) (stop! "NOTHING WRITTEN" (str "\"" job "\" is a command alone, not a job: write it again")))]
    (when (and (contains? #{"SAVED" "WRITING"} (:state r)) (not (:undone r))) (stop! "NOTHING WRITTEN" (str "\"" job "\" is saved already; `undo` it first to run it in another way")))
    (when (= "ROLLBACK FAILED" (:state r)) (stop! "NOTHING WRITTEN" (str "\"" job "\" could not be put back: `undo` it first")))
    (let [request' (mended request fix without)]
      (when-not dry (history/put-request! job request'))
      (run do' {:request request' :dry dry :ask ask :id job :tries (:tries r) :independent independent}))))

;; --- the history

(defn listing [{:keys [last]}]
  {:jobs (into [] (comp (take (or last 20)) (map (fn [{:keys [id name state at seconds files pieces verify undone why tries]}]
                                                   {:id id :name name :state state :at at :seconds seconds :files (mapv #(select-keys % [:id :name :layers :version]) files) :rows pieces :verify verify :pieces (count pieces) :bad (count (remove #(= "good" (:state %)) pieces)) :undone undone :why why :tries tries})))
               (reverse (history/records)))})
(defn one [{:keys [job]}]
  (if-let [r (history/record job)] {:record r :request (some-> (history/request job) (clj->js :keyword-fn history/key-name))} {:error (str "no job " job) :state "NOTHING WRITTEN"}))
(defn after-crash
  "The program ended without an answer: how the command `ask` ended, once its cut write has gone back."
  [{:keys [ask]}]
  (if-let [{:keys [state why id files]} (some #(when (= ask (:ask %)) %) (reverse (history/records)))]
    (if (contains? #{"SAVED" "NOTHING TO CHANGE"} state)
      {:state state :job id :written (mapv (fn [e] {:id (:id e) :name (:name e) :revn (:now e) :version (:version e) :read-back (:read-back e) :mb (:mb e)}) files) :crash true}
      {:error (str "the program ended in the middle: " why) :state (if (= state "WRITING") "ROLLBACK FAILED" state) :job id})
    {:error "the program ended before it wrote anything" :state "NOTHING WRITTEN"}))
