;; Two saves of the same file at the same time. The file of the server is not ours alone then, and cannot be compared whole with what was worked out: what is
;; looked at is whether it has all that our write changed, also what is of no layer, as the tokens, the colours and the pages.
(ns penpot-cli.together
  (:require
   [app.common.types.tokens-lib :as ctob]
   [clojure.datafy :refer [datafy]]
   [clojure.set :as set]
   [penpot-cli.history :as history]))

(defn- changed "The keys that have another value in `b`, but for the dates." [a b]
  (remove #(or (= % :modified-at) (= (get a %) (get b %))) (into (set (keys a)) (keys b))))

(defn- set-in? "What came is there, and what went is not." [a b c]
  (and (set/subset? (set/difference b a) c) (empty? (set/intersection (set/difference a b) c))))

(defn- list-in? "The same of a list, and its order when we changed it." [a b c]
  (let [[sa sb sc] (map set [a b c])]
    (and (set-in? sa sb sc)
         (or (= (filterv sb a) (filterv sa b)) (= (filterv sc b) (filterv sb c))))))

(defn- in?
  "Whether `c` has what went from `a` to `b`. Of a map only the keys that changed count, and of a set what came and what went: the rest is of somebody else."
  [a b c]
  (let [all? (fn [kind?] (every? #(or (nil? %) (kind? %)) [a b c])) [x y z] (map datafy [a b c])]
    (cond (history/as-saved? b c) true
          (all? ctob/tokens-lib?) (and (every? true? (apply map list-in? (map #(or (history/in-order %) [nil nil]) [a b c]))) (in? x y z))
          (every? #(or (nil? %) (set? %)) [x y z]) (set-in? (set x) (set y) (set z))
          (every? #(or (nil? %) (map? %)) [x y z]) (every? #(in? (get x %) (get y %) (get z %)) (changed x y))
          :else false)))

(defn- layer-missing "What a layer does not have of ours, as [id name attributes]." [id a b c]
  (cond (nil? b) (when c [id (:name c) :extra])
        (nil? c) [id (:name b) :missing]
        :else (let [has? (fn [k] (or (= k :position-data) ((if (= k :shapes) list-in? in?) (get a k) (get b k) (get c k))))
                    odd  (into [] (remove has?) (changed a b))]
                (when (seq odd) [id (:name b) odd]))))

(defn- page-missing "The same of a page: its layers, and what is of the page itself." [id {:keys [name objects] [a b :as own] :page} c]
  (cond-> (into [] (keep (fn [[id [a b]]] (layer-missing id a b (get-in c [:objects id])))) objects)
    (and own (not (in? a b (select-keys c (keys (merge a b)))))) (conj [id name :page])))

(defn missing
  "What the file `there` does not have of what the write of `delta` changed: [[id name what]], empty when all of it is there."
  [{:keys [pages new gone order] :as delta} there]
  (let [page (fn [id] (get-in there [:pages-index id]))]
    (-> []
        (into (mapcat (fn [[id p]] (page-missing id p (page id)))) pages)
        (into (mapcat (fn [[id p]] (if-let [c (page id)] (page-missing id {:objects (update-vals (:objects p) #(vector nil %))} c) [[id (:name p) :page]]))) new)
        (into (keep (fn [[id p]] (when (page id) [id (:name p) :page]))) gone)
        (into (when (and order (not (list-in? (first order) (second order) (:pages there)))) [[nil "file" :order-of-pages]]))
        (into (mapcat (fn [k] (keep (fn [[id [a b]]] (when-not (in? a b (get-in there [k id])) [id (:name (or b a)) k])) (get delta k)))) history/by-id)
        (into (keep (fn [k] (when-let [[a b] (get delta k)] (when-not (in? a b (get there k)) [nil "file" k])))) history/whole))))
