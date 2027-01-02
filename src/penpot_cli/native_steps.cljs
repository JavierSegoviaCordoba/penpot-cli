;; A task that takes libraries and does more things, in order: each update is for one engine and what is between two of them for the other one. Each part gets the file as
;; the one before left it. The program in Rust only takes libraries; the operations are still of a page process, and that is nobody's fallback: it is who does them.
(ns penpot-cli.native-steps
  (:refer-clojure :exclude [run!])
  (:require
   [app.common.files.changes :as ch]
   [penpot-cli.disk :as disk]
   [promesa.core :as p]))

(defn update? [step] (= "update" (:do step)))

(defn parts "The steps cut where who does them changes, each part with the number of its first one: [[from [step]]]. Each update goes alone." [steps]
  (let [l (reduce (fn [out step] (if (or (empty? out) (update? step) (update? (peek (peek out)))) (conj out [step]) (conj (pop out) (conj (peek out) step)))) [] steps)]
    (map vector (reductions + 0 (map count l)) l)))

(defn- near "The numbers of the steps of a part, that begins in `from`, as if it were alone. What it needs of the parts before is done." [steps from]
  (mapv (fn [step] (cond-> step (:after step) (update :after (fn [l] (into [] (comp (filter #(>= % from)) (map #(- % from))) l))))) steps))

(defn- with-declared "What the steps before say that is right on purpose counts when the faults are looked at." [verify rows]
  (when verify (update verify :declared (fn [l] (reduce (fn [m r] (merge-with into m (update-keys (:declared r) str))) l rows)))))

(defn- rest-of "The steps that were not reached, because of the one that failed." [rows steps]
  (let [bad (first (keep-indexed (fn [i r] (when (:failed r) i)) rows))] (into rows (map (fn [i] {:step i :skipped bad})) (range (count rows) (count steps)))))

(defn- task-of [{:keys [steps verify] :as task} {:keys [names rows path]} [from part]]
  (let [id (:file task) last? (= (count steps) (+ from (count part)))]
    (cond-> (assoc task :steps (near part from) :names (merge (:names task) names) :verify (when last? (with-declared verify rows)))
      ;; what was wrong before is looked for in the file as it was before the first part
      (and path last? verify) (update :was #(merge {id (get-in task [:given id])} %))
      path (assoc-in [:given id] path))))

(defn run!
  "All the parts, as the answer of one page process. `do!`: does one, from its task and the file as it is then. It stops in the first part where something fails."
  [{:keys [steps] :as task} file do!]
  (p/loop [todo (parts steps) st {:rows [] :now file :seconds 0}]
    (let [[from part] (first todo) {:keys [rows now path seconds]} st task' (task-of task st (first todo))]
      (p/let [answer (p/fnly (fn [_ _] (disk/drop! path)) (p/do (do! task' now)))]
        (if (:failed answer) (assoc answer :rows nil)
            (let [rows (into rows (map (fn [r] (cond-> (update r :step + from) (:skipped r) (update :skipped + from)))) (:rows answer))
                  end  (assoc answer :rows rows :names (merge (:names st) (:names answer)) :seconds (+ seconds (or (:seconds answer) 0)))]
              (cond (:broken answer) end
                    (some :failed rows) (assoc end :rows (rest-of rows steps))
                    (nil? (next todo)) end
                    :else (let [now (update now :data ch/process-changes (into [] (mapcat :redo) (:rows answer)) false)]
                            (p/recur (next todo) {:rows rows :names (:names end) :seconds (:seconds end) :now now :path (disk/write! "part" now)})))))))))
