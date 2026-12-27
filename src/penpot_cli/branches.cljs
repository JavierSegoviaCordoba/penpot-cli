;; `"independent": true` in a job: what fails, and everything that needs it, is left out, and the rest is saved as one thing. The pieces of a job are a tree: this
;; says which ones cannot go on when one of them fails. Two pieces are independent only if it can be proved; when it cannot, one needs the other.
(ns penpot-cli.branches
  (:require
   [app.common.uuid :as uuid]
   [clojure.set :as set]
   [clojure.string :as str]
   [penpot-cli.needs :as needs]
   [promesa.core :as p]))

(def ^:private in-place "The operations that change only the layers that they name."
  #{"set" "style" "move" "order" "remove" "follow-again" "detach" "layout" "track" "cell" "link" "unlink" "plugin-data" "reset" "switch" "swap"})
(def ^:private inside "The ones that only put something new inside the layer of their `to`." #{"board" "rectangle" "ellipse" "text" "path" "svg" "copy"})
(defn- where "The layers that an operation changes, or nil if it may change others." [{:keys [op] :as x}]
  (not-empty (needs/layers (cond (in-place op) (select-keys x [:id :ids]) (inside op) (select-keys x [:to])))))

(defn board-of
  "The board of the page where a layer is, or nil if it is not there or if that board has a main component in it: what changes there goes to other places."
  [{:keys [data]} id]
  (when-let [objects (some (fn [{:keys [objects]}] (when (contains? objects id) objects)) (vals (:pages-index data)))]
    (let [top (loop [id id] (let [up (:parent-id (get objects id))] (cond (nil? up) nil (= uuid/zero up) id :else (recur up))))
          main? (fn main? [id] (let [s (get objects id)] (or (:main-instance s) (some main? (:shapes s)))))]
      (when (and top (not (main? top))) top))))

(defn- boards "The boards that a piece changes, or nil if it is not known." [file {:keys [ops edits id] :as piece}]
  (let [each (case (:do piece) "ops" ops "edit" (map #(assoc % :op "set") edits) ("switch" "swap") [{:op (:do piece) :id id}] nil)]
    (when (and (seq each) (empty? (needs/uses piece)) (every? where each))
      (let [l (map #(board-of file (uuid/uuid %)) (needs/layers (dissoc piece :file :path :library)))]
        (when (every? some? l) (set l))))))

(defn- piece-of "The piece of a row; what it changes in a library through \"update main\" is a row of its own." [by-path {:keys [piece own]}]
  (when-not own (get by-path (str/replace (str piece) #"(: update main)+$" ""))))

(defn- reason
  "Why a piece cannot go on without `lost`, or nil. `touched`: path -> the files that it changes; `libraries`: file -> the ones that it uses; `at`: path -> its boards."
  [{:keys [place touched libraries at]} piece lost]
  (let [named (str "\"" (:path lost) "\"") mine (touched (:path piece)) its (touched (:path lost)) here (set/intersection mine its)]
    (cond
      (needs/waits-for piece [{:def lost :piece true}]) (str "it needs " named)
      (and (:group piece) (= (:group piece) (:group lost))) (str "it is in the same group as " named)
      (some its (mapcat libraries mine)) (str "it needs " named ", in a library of its file")
      (empty? here) nil
      ;; what came before in the same file does not need it, if each one is only in that file
      (and (< (place (:path piece)) (place (:path lost))) (= 1 (count mine) (count its))) nil
      (let [a (at (:path piece)) b (at (:path lost))] (and a b (= 1 (count mine) (count its)) (empty? (set/intersection a b)))) nil
      :else (str "it goes after " named " in the same file, and nothing proves that it does not need it"))))

(defn- blamed
  "The pieces that a bad row leaves out. An update that comes by itself fails because of what changed in a library of its file; if nobody knows whose fault it is, it is of all."
  [{:keys [by-path touched libraries]} pieces {:keys [own file] :as row}]
  (let [of (fn [files] (seq (filter #(some files (touched (:path %))) pieces)))]
    (or (some-> (piece-of by-path row) vector) (when own (or (of (set (libraries file))) (of #{file}))) pieces)))

(defn lost
  "The pieces that cannot be saved: path -> why. `rows`: how each one ended; `files`: id -> file as it was; `libraries`: id -> the ids of the ones that it uses, also through others."
  [pieces rows {:keys [files libraries]}]
  (let [by-path (into {} (map (juxt :path identity)) pieces)
        touched (reduce (fn [m row] (if-let [p (piece-of by-path row)] (update m (:path p) conj (:file row)) m)) (into {} (map (fn [p] [(:path p) #{(:file p)}])) pieces) (filter :file rows))
        k       {:by-path by-path :touched touched :libraries libraries
                 :place (into {} (map-indexed (fn [i p] [(:path p) i])) pieces) :at (into {} (map (fn [p] [(:path p) (boards (get files (:file p)) p)])) pieces)}
        first'  (reduce (fn [m {:keys [piece why] :as row}]
                          (reduce (fn [m p] (if (m (:path p)) m (assoc m (:path p) (if (= (:path p) piece) why (str "not written: \"" piece "\" cannot be done")))))
                                  m (blamed k pieces row)))
                        {} (sort-by #(if (= "bad" (:state %)) 0 1) (remove #(= "good" (:state %)) rows)))]
    (loop [out first']
      (let [more (into {} (keep (fn [p] (when-not (out (:path p)) (when-let [why (some #(when (out (:path %)) (reason k p %)) pieces)] [(:path p) (str "not written: " why)])))) pieces)]
        (if (empty? more) out (recur (merge out more)))))))

(defn work-out
  "Works out all the pieces and, while one fails, again without the ones that cannot go on. What `compute` gave for the rest, with :left, the rows of the ones that are not in it."
  [{:keys [compute known]} pieces opts]
  (p/loop [pieces pieces left []]
    (p/let [{:keys [rows] :as out} (if (seq pieces) (compute pieces opts) {:rows []})]
      (if (every? #(= "good" (:state %)) rows) (assoc out :left left)
          (p/let [known (known (into [] (distinct) (keep :file (concat pieces rows)))) lost (lost pieces rows known)
                  mine  (into {} (map (juxt :piece identity)) rows)
                  bad   (filter #(and (= "bad" (:state %)) (not (lost (:piece %)))) rows) ; not a piece of the job: an update that came by itself
                  row   (fn [{:keys [path file] :as piece}] (let [{:keys [state] :as r} (mine path)] (if (= "good" (or state "good")) {:piece path :do (:do piece) :file file :name (:name r) :state "waits" :why (lost path) :seconds (:seconds r)} r)))]
            (p/recur (into [] (remove (comp lost :path)) pieces) (-> left (into bad) (into (comp (filter (comp lost :path)) (map row)) pieces))))))))
