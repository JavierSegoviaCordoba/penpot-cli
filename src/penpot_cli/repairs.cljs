;; Faults of the design: found, shown and, the ones with one right answer, mended.
(ns penpot-cli.repairs
  (:require
   ["node:fs" :as fs]
   [app.common.uuid :as uuid]
   [clojure.string :as str]
   [penpot-cli.design :as design]
   [penpot-cli.doors :as doors]
   [penpot-cli.files :as files]
   [penpot-cli.fixes :as fixes]
   [penpot-cli.jobs :as jobs]
   [penpot-cli.log :as log]
   [penpot-cli.looking :as looking]
   [penpot-cli.verify :as verify]
   [penpot-cli.work :as work]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

(defn- one-by-one [f l] (p/loop [l (seq l) out []] (if l (p/let [r (f (first l))] (p/recur (next l) (conj out r))) out)))

(defn- found-in "The faults of a file. `more`: the ones that rules from outside found, of the same form but with `:file-id`." [names more id]
  (p/let [f (files/read-file (uuid/uuid id)) libs (work/libs-of f) {:keys [tokens]} (work/values-or-none f)
          l (:faults (verify/faults f libs tokens {} (work/rules))) called (get names (keyword id) (:name f))]
    (into (fixes/faults f called libs l tokens) (comp (filter #(= id (:file-id %))) (map #(-> % (dissoc :file-id) (assoc :file called)))) more)))
(defn- found-in-all "The faults of several files, with their ids. `from`: only the ones of the rules of that extension." [{:keys [names files more from]}]
  (p/fmap (fn [l] (into [] (filter #(or (nil? from) (= from (:from %)))) (fixes/with-ids (into [] cat l)))) (one-by-one #(found-in names more %) files)))

;; A fault has one fix, or some `:proposals` that a person chooses from: `button-same-text:2` is the second one.
(defn- numbered [{:keys [proposals] :as x}]
  (map-indexed (fn [i o] (let [n (str ":" (inc i))] (-> (dissoc x :proposals) (merge o {:ask true}) (update :id str n) (update :short str n) (update :long str n) (assoc :of (:long x))))) proposals))
(defn- one-by-fix "Every fix alone, also each proposal; what has none stays." [faults] (into [] (mapcat #(if (seq (:proposals %)) (numbered %) [%])) faults))

(defn- as-pieces [faults] (mapv (fn [x] (assoc (:piece x) :piece (:long x))) faults))

(defn- shots
  "Pictures of the boards of those faults: board -> theme -> path. `now`: the files as they are in a job in memory."
  [{:keys [out themes scale back]} dir faults now]
  (p/let [_ (fs/mkdirSync (str out "/" dir) #js {:recursive true})
          l (one-by-one (fn [[id l]] (looking/picture {:file id :what (into [] (comp (map :board-id) (distinct)) l) :themes themes :scale (or scale 2) :out (str out "/" dir) :around 24 :back (or back "#ffffff") :whole true :now-is (get now (uuid/uuid id))}))
                        (group-by (comp :file :piece) faults))]
    (reduce (fn [m {:keys [id theme path]}] (assoc-in m [id theme] path)) {} (mapcat :pictures l))))

(defn- pictures-of "One picture alone is its path; with several themes, one for each." [paths] (if (= 1 (count paths)) (first (vals paths)) paths))

(defn find-fixes
  "The faults of several files. With `out`, a picture of before and after for each one that has a fix. Nothing is written in Penpot. A fix that Penpot
  would not take is said, and is then for a person."
  [{:keys [out] :as asked}]
  (p/let [t0 (log/now) all (found-in-all asked) can (filterv :fix (one-by-fix all))
          {:keys [w rows]} (if (seq can) (doors/work-out (mapv #(assoc % :path (:piece %)) (as-pieces can)) {:dry true :first true :alone true}) {})
          bad    (into {} (keep (fn [x] (when (not= "good" (:state x)) [(:piece x) (:why x)]))) rows)
          can    (into [] (remove (comp bad :long)) can)
          drawn  (filterv :board-id can)
          before (when (and out (seq drawn)) (shots asked "before" drawn {}))
          after  (when (and out (seq drawn)) (shots asked "after" drawn (:now w)))]
    {:seconds (log/secs t0)
     :faults (mapv (fn [{:keys [id long board-id fix proposals] :as x}]
                     (merge (select-keys x [:id :file :page :layer :problem :from]) {:layer-id (:layer-id x) :fix (when-not (bad long) fix)}
                            (when (seq proposals) {:proposals (mapv (fn [o] (merge (select-keys o [:id :fix]) (when-let [why (bad (:long o))] {:why why}))) (numbered x))})
                            (when (and fix (:ask x) (not (bad long))) {:ask true})
                            (when-let [why (bad long)] {:why why})
                            (when (and fix (not (bad long)) (get before board-id)) {:before (pictures-of (get before board-id)) :after (pictures-of (get after board-id))})))
                   all)}))

(defn- same-as-folder!
  "The files are the ones of the folder: what a person looked at there is what will be mended."
  [folder ids]
  (one-by-one (fn [id] (p/let [f (files/read-file (uuid/uuid id)) there (or (design/read-file folder (:id f)) (write/nothing! "\"" (:name f) "\" is not in the folder"))]
                         (when-not (= [(:revn f) (:vern f)] [(:revn there) (:vern there)]) (write/nothing! "\"" (:name f) "\" has changed since it was downloaded: download the design again"))))
              ids))

(defn- one-of "The fault or the proposal that a person named." [all id]
  (let [named (fn [l] (or (seq (filter #(= id (:long %)) l)) (filter #(= id (:short %)) l)))
        alone (named (one-by-fix all)) l (if (seq alone) alone (named (filter (comp seq :proposals) all)))
        of    (when (and (empty? alone) (= 1 (count l))) (numbered (first l)))]
    (cond (empty? l) (write/nothing! "there is no fault \"" id "\" now")
          (next l) (write/nothing! "\"" id "\" can be " (count l) " faults: " (str/join ", " (map #(str (:id %) " (" (:layer %) ")") l)))
          (next of) (write/nothing! "\"" id "\" has " (count of) " proposals, say which one: " (str/join ", " (map #(str (:id %) " (" (:fix %) ")") of)))
          of (first of)
          (nil? (:fix (first l))) (write/nothing! "\"" id "\" has no fix, a person decides: " (:problem (first l)))
          :else (first l))))

(defn same-place! "Two fixes that leave another value in the same data of a plugin: the second one would take away the first one." [l]
  (let [writes (for [x l op (:ops (:piece x)) :when (= "plugin-data" (:op op))] [[(:file (:piece x)) (:id op) (:namespace op) (:key op)] (:value op) (:id x)])]
    (doseq [[[_ _ _ key] rows] (group-by first writes) :when (next (distinct (map second rows)))]
      (write/nothing! "these fixes write another thing in the same place (" key "), so they go one after the other: " (str/join ", " (distinct (map peek rows)))))))

(defn chosen [all only]
  (if (nil? only) (filterv #(and (:fix %) (not (:ask %))) all) ; what a person must choose is only mended when named
      (let [l (into [] (comp (map #(one-of all %)) (distinct)) only)]
        (doseq [[of rows] (group-by :of (filter :of l)) :when (next rows)] (write/nothing! "\"" of "\" takes only one of its proposals"))
        l)))

(defn fix
  "Looks for the faults and writes the fixes as one job, all of them or none; `undo` puts them back. `only`: ids of faults. `design`: a folder with the files as
  somebody downloaded them; if any has changed since, nothing is written."
  [{:keys [files design only dry ask] :as asked}]
  (p/let [_    (when design (same-as-folder! design files))
          all  (found-in-all asked) l (chosen all only)
          _    (same-place! l)
          fixed (mapv #(select-keys % [:id :file :layer :problem :fix]) l)
          left  (when (nil? only) (mapv #(select-keys % [:id :file :layer :problem :fix]) (filter #(and (:fix %) (:ask %)) (one-by-fix all))))]
    (if (empty? l) {:state "NOTHING TO CHANGE" :written [] :fixed [] :left left}
      ;; tried first: a file may have other faults already, and what is asked of a fix is not to add one
      (p/let [request {:name "fix" :first true :pieces (as-pieces l)}
              ids     (into [] (comp (map (comp :file :piece)) (distinct)) l)
              before  (p/fmap #(into {} (map (juxt :file identity)) %) (one-by-one #(looking/verify {:file %}) ids))
              tried   (jobs/run doors/doors {:dry true :request (assoc request :verify true)})
              _       (doseq [{:keys [file faults]} (:verify tried) :let [had (count (:faults (get before file)))]]
                        (when (> (:count faults) had) (write/nothing! "with these fixes \"" file "\" would have " (:count faults) " faults, and it has " had)))]
        (p/fmap #(-> % (assoc :fixed fixed :left left) (dissoc :verify)) (if dry tried (jobs/run doors/doors {:ask ask :request (assoc request :verify false)})))))))
