;; Faults of the design: found, shown and, the ones with one right answer, mended.
(ns penpot-cli.repairs
  (:require
   [app.common.uuid :as uuid]
   [clojure.string :as str]
   [penpot-cli.analysis :as analysis]
   [penpot-cli.design :as design]
   [penpot-cli.doors :as doors]
   [penpot-cli.files :as files]
   [penpot-cli.fixes :as fixes]
   [penpot-cli.jobs :as jobs]
   [penpot-cli.log :as log]
   [penpot-cli.looking :as looking]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

(defn- pictures-of "A board before and after, in each combination of themes; with none it is as it is saved." [before after]
  (mapv (fn [[themes path]] {:themes (not-empty themes) :before path :after (get after themes)}) before))

(defn- found
  "The faults of the files, with their ids. `from`: only the ones of the rules of that extension. A file that could not be looked at is in :failed, with why."
  [{:keys [from] :as asked}]
  (p/let [{:keys [looks failed]} (analysis/of-files asked)]
    {:all (into [] (filter #(or (nil? from) (= from (:from %)))) (fixes/with-ids (into [] (mapcat :faults) looks))) :failed failed
     :bad (into {} (map :bad) looks) :before (into {} (map :before) looks) :after (into {} (map :after) looks)}))

(defn find-fixes
  "The faults of several files. With `out`, a picture of before and after for each one that has a fix. Nothing is written in Penpot. A fix that Penpot
  would not take is said, and is then for a person."
  [asked]
  (p/let [t0 (log/now) {:keys [all failed bad before after]} (found (assoc asked :try true))]
    {:seconds (log/secs t0) :failed failed
     :faults (mapv (fn [{:keys [id long board-id fix proposals] :as x}]
                     (merge (select-keys x [:id :file :page :layer :kind :problem :from]) {:layer-id (:layer-id x) :file-id (:file-id x) :fix (when-not (bad long) fix)}
                            (when (seq proposals) {:proposals (mapv (fn [o] (merge (select-keys o [:id :fix]) (when-let [why (bad (:long o))] {:why why}))) (analysis/numbered x))})
                            (when (and fix (:ask x) (not (bad long))) {:ask true})
                            (when-let [why (bad long)] {:why why :tried fix})
                            (when (and fix (not (bad long)) (get before board-id)) {:pictures (pictures-of (get before board-id) (get after board-id))})))
                   all)}))

(defn- same-as-folder!
  "The files are the ones of the folder: what a person looked at there is what will be mended."
  [folder ids]
  (analysis/one-by-one
   (fn [id] (p/let [f (files/read-file (uuid/uuid id)) there (or (design/read-file folder (:id f)) (write/nothing! "\"" (:name f) "\" is not in the folder"))]
              (when-not (= [(:revn f) (:vern f)] [(:revn there) (:vern there)]) (write/nothing! "\"" (:name f) "\" has changed since it was downloaded: download the design again"))))
   ids))

(defn- one-of "The fault or the proposal that a person named." [all id]
  (let [named (fn [l] (or (seq (filter #(= id (:long %)) l)) (filter #(= id (:short %)) l)))
        alone (named (analysis/one-by-fix all)) l (if (seq alone) alone (named (filter (comp seq :proposals) all)))
        of    (when (and (empty? alone) (= 1 (count l))) (analysis/numbered (first l)))]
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

(defn added
  "The faults of `now` that were not there `before`, by their layer and what is wrong in it: one that goes away does not make room for another one."
  [before now]
  (let [of (juxt (comp str :id) (comp keyword :kind) (comp keyword :attr)) had (into #{} (map of) before)] (filterv (comp not had of) now)))

(defn fix
  "Looks for the faults and writes the fixes as one job, all of them or none; `undo` puts them back. `only`: ids of faults. `design`: a folder with the files as
  somebody downloaded them; if any has changed since, nothing is written."
  [{:keys [files design only dry ask] :as asked}]
  (p/let [_    (when design (same-as-folder! design files))
          {:keys [all failed]} (found asked)
          _    (when (seq failed) (write/nothing! (count failed) " of the files could not be looked at: " (str/join "; " (map #(str (:file %) ": " (:why %)) failed))))
          l    (chosen all only)
          _    (same-place! l)
          fixed (mapv #(select-keys % [:id :file :layer :problem :fix]) l)
          left  (when (nil? only) (mapv #(select-keys % [:id :file :layer :problem :fix]) (filter #(and (:fix %) (:ask %)) (analysis/one-by-fix all))))]
    (if (empty? l) {:state "NOTHING TO CHANGE" :written [] :fixed [] :left left}
      ;; tried first: a file may have other faults already, and what is asked of a fix is not to add one
      (p/let [request {:name "fix" :first true :pieces (analysis/as-pieces l)}
              ids     (into [] (comp (map (comp :file :piece)) (distinct)) l)
              before  (p/fmap #(into {} (map (juxt :file identity)) %) (analysis/one-by-one #(looking/verify {:file %}) ids))
              tried   (jobs/run doors/doors {:dry true :request (assoc request :verify "all")})
              _       (doseq [{:keys [file faults]} (:verify tried) :let [more (added (:faults (get before file)) (:first faults))]]
                        (when (seq more) (write/nothing! "with these fixes \"" file "\" would have " (count more) " faults that it has not: " (str/join "; " (map #(str (:name %) ": " (:what %)) (take 5 more))))))]
        (p/fmap #(-> % (assoc :fixed fixed :left left) (dissoc :verify)) (if dry tried (jobs/run doors/doors {:ask ask :request (assoc request :verify false)})))))))
