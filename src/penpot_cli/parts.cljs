;; A save that is too big goes in parts. Each part is a set of whole boards (a board and everything inside), small enough, and leaves a file that is
;; right for Penpot by itself. The parts one after another give exactly what the whole gives.
;; A board that alone is bigger than that is cut inside, by its sections. One change that is bigger goes alone.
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

(defn- unit-of [rows] (let [l (mapv :c (sort-by :n rows))] {:changes l :size (js/Buffer.byteLength (t/encode-str l))}))

(defn units
  "The changes in pieces that cannot be cut: [{:changes :size}], in the order they are sent."
  [before after changes]
  (let [rows (into [] (map-indexed (fn [n c] (let [p (places before after c)] {:n n :c c :in (if (seq p) p [:file])}))) changes)
        up   (reduce (fn [up {:keys [in]}] (join up in)) {} rows)]
    (->> (group-by #(find-root up (first (:in %))) rows)
         (in-order before after)
         (mapv (fn [[_ rows]] (unit-of rows))))))

(defn- way "The layers from the board of the page down to this one, both counted." [objs id]
  (loop [id id out () n 0]
    (if (or (= id uuid/zero) (not (contains? objs id)) (> n 500)) (vec out) (recur (:parent-id (get objs id)) (cons id out) (inc n)))))

(defn- section-places
  "Where a change belongs inside a board that is cut: the layer at `depth` that has it inside or, for the layers above, :start (they are made before
  what goes inside) and :end (their size and the order of what they have, when it is all there)."
  [before after depth {:keys [type page-id id] :as change}]
  (let [objs  (fn [data page-id] (get-in data [:pages-index page-id :objects]))
        above (if (contains? #{:add-obj :add-component} type) :start :end)
        of    (fn [page-id id]
                (into [] (comp (mapcat (fn [data]
                                         (let [o (objs data page-id) l (way o id)]
                                           (cond (empty? l) nil
                                                 (<= (count l) depth) [above]
                                                 :else (let [top (nth l depth) p (get o (:parent-id (get o top)))]
                                                         ;; in a copy, the layer that goes and the one that comes in its place are one thing
                                                         (cond-> [top] (and (:shape-ref p) (not= (contains? (objs before page-id) top) (contains? (objs after page-id) top))) (conj [:swap (:id p)])))))))
                               (distinct))
                      [before after]))]
    (case type
      (:mod-obj :add-obj :del-obj) (of page-id id)
      (:add-component :mod-component :del-component :restore-component :purge-component)
      (some (fn [data] (let [c (get-in data [:components id])] (not-empty (of (:main-instance-page c) (:main-instance-id c))))) [after before])
      nil)))

(defn- sections "The changes of a board that is too big, section by section." [before after changes depth]
  (let [rows (into [] (map-indexed (fn [n c] {:n n :c c :in (or (seq (section-places before after depth c)) [:end])})) changes)
        up   (reduce (fn [up {:keys [in]}] (join up in)) {} rows)
        root #(find-root up (first (:in %))) start (find-root up :start) end (find-root up :end)]
    (->> (group-by root rows)
         (sort-by (fn [[k rows]] [(cond (= k start) 0 (= k end) 2 :else 1) (:n (first rows))]))
         (mapv (fn [[_ rows]] (unit-of rows))))))

(defn- small-enough [before after limit depth u]
  (if (or (<= (:size u) limit) (> depth 40) (= 1 (count (:changes u)))) [u]
      (into [] (mapcat #(small-enough before after limit (inc depth) %)) (sections before after (:changes u) depth))))

(defn split
  "Lists of changes, none bigger than `most` bytes unless one change alone is. A board bigger than that is cut into its sections."
  [before after changes most & [limit]]
  (let [[out now] (reduce (fn [[out now] u]
                            (if (and now (> (+ (:size now) (:size u)) most)) [(conj out now) u]
                                [out (if now {:changes (into (:changes now) (:changes u)) :size (+ (:size now) (:size u))} u)]))
                          [[] nil] (into [] (mapcat #(small-enough before after (or limit most) 1 %)) (units before after changes)))]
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
