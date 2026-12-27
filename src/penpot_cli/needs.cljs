;; What a piece of a job needs of another one: the name of a layer that it makes, a layer that both change, a library of its file. When one fails, the ones that
;; need it are not tried.
(ns penpot-cli.needs
  (:require
   [app.common.uuid :as uuid]
   [clojure.set :as set]
   [clojure.string :as str]))

;; --- names: `"as": "$row"` of one piece is used by others

(defn gives [piece] (into #{} (keep :as) (:ops piece)))
(defn uses [piece] (into #{} (filter #(and (string? %) (str/starts-with? % "$"))) (tree-seq coll? seq (update piece :ops (partial mapv #(dissoc % :as))))))
(defn from? "Whether the name `u` is one of `names`, or hangs from one ($row.main)." [names u] (some #(or (= u %) (str/starts-with? u (str % "."))) names))
(defn waits-for "The bad piece whose name this one uses." [piece bad] (some (fn [b] (when (some #(from? (gives (:def b)) %) (uses piece)) (:piece b))) bad))

;; --- a piece that needs another one is not tried when that one fails

(defn layers "The layers that a piece names by their id." [x]
  (cond (map? x) (into #{} (mapcat (fn [[k v]] (when-not (#{:file :library :component :values :def} k) (layers v)))) x)
        (sequential? x) (into #{} (mapcat layers) x)
        (and (string? x) (re-matches uuid/regex x)) #{x}))
(defn needs? "Whether a piece needs an earlier one of the same file: it uses a name that it gives, it goes after an update, or both are for the same layer."
  [piece earlier]
  (boolean (or (waits-for piece [{:def earlier :piece true}]) (#{"update" "accept"} (:do earlier)) (seq (set/intersection (layers piece) (layers earlier))))))
(defn in-order
  "The steps of a file, each one that goes to the page with the numbers of the ones that it needs, `:after`: the page does not try it if one of them fails. One
  that needs a piece that cannot even be asked for is not asked for either, `:waits`."
  [steps]
  (loop [todo (seq steps) out [] asked [] failed []]
    (if-let [{:keys [piece step bad own] :as s} (first todo)]
      (let [wait (when piece (some #(when (needs? piece %) (:path %)) failed))]
        (cond (or bad wait) (recur (next todo) (conj out (cond-> s (not bad) (-> (dissoc :step) (assoc :waits wait)))) asked (conj failed piece))
              step (recur (next todo) (conj out (assoc-in s [:step :after] (into [] (keep-indexed (fn [i p] (when (and piece (or (= :own p) (needs? piece p))) i))) asked))) (conj asked (if own :own piece)) failed)
              :else (recur (next todo) (conj out s) asked failed)))
      out)))

(defn not-tried [piece why] {:state "waits" :why (str "not tried: it needs \"" why "\"") :seconds 0 :def piece})
(defn blocked
  "The piece that failed and that this one needs: one that gives it a name or, unless each file is looked at `alone`, one of a library of its file."
  [{:keys [rows links-of alone]} file piece]
  (let [bad (filter :def rows) libs (into #{} (map str) (get links-of file))]
    (or (waits-for piece bad) (when-not alone (some #(when (libs (str (:file %))) (:piece %)) bad)))))
