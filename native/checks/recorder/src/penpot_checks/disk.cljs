;; A case on the disk: one document of transit, {:name :input :answers :must}.
(ns penpot-checks.disk
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [app.common.transit :as t]
   [penpot-checks.answers :as answers]
   [penpot-oracle.disk :as oracle]))

(defn- shared
  "The layers of `data` that are as the ones of `before` are the same things in memory, as they are when nothing touched them."
  [data before]
  (update data :pages-index
          (fn [pages] (into {} (map (fn [[id page]] [id (let [old (get-in before [:pages-index id :objects])]
                                                          (update page :objects update-vals (fn [s] (let [o (get old (:id s))] (if (= o s) o s)))))])) pages))))

(defn- plain-data [data] (:data (oracle/plain {:data data})))

(defn- as-read [{:keys [before shared?] :as input}]
  (let [before (plain-data before)]
    (-> input (assoc :before before) (update :file oracle/plain) (update :libs update-vals oracle/plain) (update :was update-vals plain-data)
        (cond-> shared? (update-in [:file :data] shared before)))))

(defn record!
  "Writes a case with what the program says of it once it is read again, and gives the answers."
  [folder {:keys [name input must]}]
  (let [answers (answers/of (as-read (t/decode-str (t/encode-str input)))) file (path/join folder (str name ".transit"))]
    (fs/mkdirSync (path/dirname file) #js {:recursive true})
    (fs/writeFileSync file (t/encode-str {:name name :input input :answers answers :must must}))
    answers))
