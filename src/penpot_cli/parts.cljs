;; A save that is too big goes in parts. Each part is a set of whole boards (a board and everything inside), small enough, and leaves a file that is
;; right for Penpot by itself. The parts one after another give exactly what the whole gives.
(ns penpot-cli.parts
  (:require
   [app.common.files.changes :as ch]
   [app.common.files.validate :as cfv]
   [app.common.transit :as t]
   [app.common.uuid :as uuid]
   [clojure.string :as str]))

(defn- board-of "The board of the page where a layer is, or :page for the page's own root." [objs id]
  (when (contains? objs id)
    (if (= id uuid/zero) :page
        (loop [id id n 0] (let [p (:parent-id (get objs id))] (cond (or (= p uuid/zero) (nil? p) (> n 500)) id :else (recur p (inc n))))))))

(defn- find-root [up k] (if-let [p (get up k)] (if (= p k) k (recur up p)) k))
(defn- join [up ks] (let [r (find-root up (first ks))] (reduce (fn [up k] (assoc up (find-root up k) r)) (assoc up r r) (rest ks))))

(defn- places
  "Where a change belongs: the boards it touches, before and after; [page :page] is the page itself, :file the file itself, :first what others need."
  [before after {:keys [type page-id id] :as change}]
  (let [ob (get-in before [:pages-index page-id :objects]) oa (get-in after [:pages-index page-id :objects])
        in (fn [page-id id] (into [] (comp (map #(board-of (get-in % [:pages-index page-id :objects]) id)) (remove nil?) (distinct) (map #(vector page-id %))) [before after]))]
    (case type
      (:mod-obj :add-obj :del-obj) (into [] (comp (map #(board-of % id)) (remove nil?) (distinct) (map #(vector page-id %))) [ob oa])
      :add-page [:first]
      (:add-component :mod-component :del-component :restore-component :purge-component)
      (or (some (fn [data] (let [c (get-in data [:components id])] (not-empty (in (:main-instance-page c) (:main-instance-id c))))) [after before]) [:file])
      (if page-id [[page-id :page]] [:file]))))

(defn- in-order "The units of a page in the order of its boards; the page itself after them." [before after units]
  (let [pages (into {} (map-indexed (fn [i p] [p i])) (distinct (concat (:pages before) (:pages after))))
        at    (memoize (fn [page] (into {} (map-indexed (fn [i id] [id i])) (distinct (mapcat #(get-in % [:pages-index page :objects uuid/zero :shapes]) [after before])))))]
    (sort-by (fn [[k _]] (cond (= k :first) [-1 0] (= k :file) [1e9 0] :else (let [[page b] k] [(get pages page 1e8) (if (= b :page) 1e9 (get (at page) b 1e8))]))) units)))

(defn units
  "The changes in pieces that cannot be cut: [{:changes :size}], in the order they are sent."
  [before after changes]
  (let [rows (mapv (fn [c] (let [p (places before after c)] {:c c :in (if (seq p) p [:file])})) changes)
        up   (reduce (fn [up {:keys [in]}] (join up in)) {} rows)]
    (->> (group-by #(find-root up (first (:in %))) rows)
         (in-order before after)
         (mapv (fn [[_ rows]] (let [l (mapv :c rows)] {:changes l :size (js/Buffer.byteLength (t/encode-str l))}))))))

(defn split
  "Lists of changes, none bigger than `most` bytes unless one piece alone is."
  [before after changes most]
  (let [[out now] (reduce (fn [[out now] u]
                            (if (and now (> (+ (:size now) (:size u)) most)) [(conj out now) u]
                                [out (if now {:changes (into (:changes now) (:changes u)) :size (+ (:size now) (:size u))} u)]))
                          [[] nil] (units before after changes))]
    (mapv :changes (cond-> out now (conj now)))))

(defn- faults [file libs changes] (into {} (map (fn [e] [[(:code e) (:page-id e) (:shape-id e)] e])) (cfv/validate-file-affected file libs changes)))
(defn check
  "Looks at the file after each part with Penpot's own validator. What is wrong in the middle and neither before nor after is a fault of the cut.
  {:data (after all the parts) :bad [text]}."
  [file after parts libs]
  (let [known (into (set (keys (faults file libs (into [] cat parts)))) (keys (faults (assoc file :data after) libs (into [] cat parts))))]
    (reduce (fn [{:keys [data bad]} [i part]]
              (let [data (ch/process-changes data part false) f (assoc file :data data)
                    odd  (remove #(known (key %)) (faults f (assoc libs (:id file) f) part))]
                {:data data :bad (cond-> bad (seq odd) (conj (str "after part " (inc i) ": " (count odd) " faults (" (str/join ", " (map (fn [[[code] e]] (str (name code) " in " (:name (:shape e)))) (take 3 odd))) ")")))}))
            {:data (:data file) :bad []} (map-indexed vector parts))))
