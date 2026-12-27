;; What a person had put in a layer that its component has made again.
(ns penpot-cli.carrying
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.types.component :as ctk]
   [app.common.uuid :as uuid]
   [app.plugins.library :as library]
   [app.plugins.shape :as shape]
   [promesa.core :as p]
   [penpot-cli.opened :refer [data-now goto! file-id me words-of base-name]]
   [penpot-cli.page :as page]))

(defn- held "What a person chose in a copy: its words, which component goes in that place, or only if it is seen." [s]
  (cond (and (cfh/text-shape? s) (some (set (:touched s)) [:text-content-text :text-content-structure])) :text
        (and (:component-id s) (ctk/get-swap-slot s)) :swap
        (contains? (:touched s) :visibility-group) :hidden))

(defn- place-for
  "The new layer that has taken the place of `s`, that is not there any more: of the same kind and name, inside of the nearest parent that is still there.
  With several, the one with more parents of the same names. nil when it is not clear: nobody guesses."
  [old new s kind claimed]
  (let [near (some #(when (contains? new %) %) (cfh/get-parent-ids old (:id s)))
        path (fn [objs id] (map #(base-name (get objs %)) (take-while #(not= near %) (cfh/get-parent-ids objs id))))
        mine (path old (:id s))
        same (fn [id] (count (take-while true? (map = mine (path new id)))))
        l    (when (and near (not= near uuid/zero))
               (filter (fn [id] (let [x (get new id)] (and (not (contains? old id)) (not (claimed id)) (= (base-name x) (base-name s)) (case kind :text (cfh/text-shape? x) :swap (ctk/instance-head? x) (= (:type x) (:type s))))))
                       (cfh/get-children-ids new near)))
        most (when (seq l) (apply max (map same l))) l (filter #(= most (same %)) l)]
    (when (= 1 (count l)) (first l))))

(defn carry!
  "An update of the page throws away what a person had put in a layer when its component has another one in its place. With `keep` it goes to the new one:
  first the components chosen, then the words, then what is only seen or hidden. {id of the old layer #{:layers}} of the ones that have their place."
  [before kinds]
  (p/loop [todo (for [kind [:swap :swap :text :hidden] :when (contains? kinds kind) [page-id p] (:pages-index before)] [kind page-id (:objects p)]) done {} claimed #{}]
    (if-let [[kind page-id old] (first todo)]
      (let [new  (get-in (data-now) [:pages-index page-id :objects])
            lost (when (and new (not (identical? new old)))
                   (filter (fn [s] (and (not (contains? new (:id s))) (not (done (:id s))) (= kind (held s)))) (vals old)))
            [pairs claimed] (reduce (fn [[l used] s] (if-let [id (place-for old new s kind used)] [(conj l [s id]) (conj used id)] [l used])) [[] claimed] lost)]
        (if (empty? pairs) (p/recur (next todo) done claimed)
          (p/do (goto! page-id)
                (doseq [[s id] pairs]
                  (let [^js x (shape/shape-proxy me (file-id) page-id id) now (get new id)
                        inside (take-while #(contains? new %) (cfh/get-parent-ids new id))
                        covered? (some #(and (not (contains? old %)) (:hidden (get new %))) inside)]
                    (when (and (contains? kinds :hidden) (contains? (:touched s) :visibility-group) (not covered?) (not= (boolean (:hidden s)) (boolean (:hidden now)))) (set! (.-hidden x) (boolean (:hidden s))))
                    (case kind
                      :text (let [w (words-of (:content s))] (when (not= w (words-of (:content now))) (set! (.-characters x) w)))
                      :swap (when (not= (:component-id s) (:component-id now)) (.swapComponent x (library/lib-component-proxy me (:component-file s) (:component-id s))))
                      nil)))
                (page/settle!)
                (p/recur (next todo) (into done (map (fn [[s _]] [(:id s) #{:layers}])) pairs) claimed))))
      done)))

(defn- align-of "The alignment of all the paragraphs of a text; nil if it has several." [s]
  (let [l (into #{} (comp (filter #(= "paragraph" (:type %))) (map #(or (:text-align %) "left"))) (tree-seq :children :children (:content s)))]
    (when (= 1 (count l)) (first l))))

(defn carry-align!
  "Penpot does not write down that a person aligned a text of a copy, so an update gives it the alignment of its component without a word. A text goes back
  to the one that it had when another copy of the same layer already had the one of now: the component is the same, so a person chose it."
  [before]
  (let [seen (into #{} (for [[_ {:keys [objects]}] (:pages-index before) [_ s] objects :when (and (cfh/text-shape? s) (:shape-ref s))] [(:shape-ref s) (align-of s)]))]
    (p/loop [todo (seq (:pages-index before)) done {}]
      (if-let [[page-id {old :objects}] (first todo)]
        (let [new  (get-in (data-now) [:pages-index page-id :objects])
              lost (when-not (identical? new old)
                     (for [[id s] new :when (and (cfh/text-shape? s) (:shape-ref s))
                           :let [was (align-of (get old id)) now (align-of s)] :when (and was (not= was now) (seen [(:shape-ref s) now]))] [id was]))]
          (if (empty? lost) (p/recur (next todo) done)
            (p/do (goto! page-id)
                  (doseq [[id was] lost] (let [^js x (shape/shape-proxy me (file-id) page-id id)] (set! (.-align x) was)))
                  (page/settle!)
                  (p/recur (next todo) (into done (map (fn [[id _]] [id #{:text-style}])) lost)))))
        done))))
