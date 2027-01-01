;; The functions of Penpot that are asked, and the rounds that ask them.
(ns penpot-random.assets
  (:require
   [app.common.logic.libraries :as cll]
   [app.common.types.fills :as fills]
   [app.common.types.library :as ctl]
   [app.common.types.shape :as cts]
   [app.common.types.text :as txt]
   [app.common.types.typography :as cty]
   [penpot-random.choose :as r]
   [penpot-random.layers :as layers]
   [penpot-random.paints :as paints]
   [penpot-random.texts :as texts]))

(def parts [:fills :strokes :shadow :grids :content])
(defn- codes "The opacities as the bytes have them, that are lost when they are written." [fills]
  (when (fills/fills? fills)
    (let [b (.-dbuffer ^js fills)]
      (mapv (fn [i] (let [o (+ 4 (* i 160)) kind (.getUint8 b o)]
                      (case kind 0 [(.getUint8 b (+ o 7))] 3 [(.getUint8 b (+ o 20))]
                            (into [(.getUint8 b (+ o 20))] (map #(.getUint8 b (+ o 35 (* 8 %)))) (range (.getUint8 b (+ o 28)))))))
            (range (count fills))))))
(defn- seen "What of a layer can change, and whether anything else did." [before after]
  [(mapv #(get after %) parts) (mapv #(contains? after %) parts) (= (apply dissoc before parts) (apply dissoc after parts)) (codes (:fills after))])
(defn- names [s] (vec (sort (map name s))))

(defn- sync-typographies "The private part of generate-sync-shape, by its own door: a file with one page that has the layer." [shape library typographies]
  (let [page {:id (r/id 1) :objects {(:id shape) shape}}
        changes (cll/generate-sync-shape
                 :typographies (-> {:redo-changes [] :undo-changes []} (with-meta {:app.common.files.changes-builder/file-data {}}))
                 library (assoc page :type :page) shape {library {:data {:typographies typographies}}} nil)]
    (if-let [change (first (:redo-changes changes))] (:val (first (:operations change))) "same")))

(def functions
  {"node-seq" (fn [a] (vec (txt/node-seq a)))
   "transform-nodes" (fn [a] (txt/transform-nodes #(assoc % :seen (count (:children %))) a))
   "transform-texts" (fn [a] (txt/transform-nodes txt/is-text-node? #(dissoc % :text :fills) a))
   "get-diff-type" (fn [a b] (names (txt/get-diff-type a b)))
   "get-diff-attrs" (fn [a b] (names (txt/get-diff-attrs a b)))
   "equal-structure?" txt/equal-structure?
   "equal" (fn [a b] (= a b))
   "copy-text-keys" txt/copy-text-keys
   "copy-attrs-keys" (fn [a b] (txt/copy-attrs-keys a (txt/get-first-paragraph-text-attrs b)))
   "equal-attrs?" (fn [a b] (txt/equal-attrs? a (txt/get-first-paragraph-text-attrs b)))
   "get-first-paragraph-text-attrs" txt/get-first-paragraph-text-attrs
   "uses-library-colors?" (fn [s l _] (boolean (cts/uses-library-colors? s l)))
   "uses-library-color?" (fn [s l c] (boolean (cts/uses-library-color? s l c)))
   "sync-colors" (fn [s l c] (seen s (ctl/sync-colors s l c)))
   "uses-library-typographies?" (fn [s l _] (boolean (cty/uses-library-typographies? s l)))
   "uses-library-typography?" (fn [s l c] (boolean (cty/uses-library-typography? s l c)))
   "sync-typographies" sync-typographies})

(def one ["node-seq" "transform-nodes" "transform-texts" "get-first-paragraph-text-attrs"])
(def two ["get-diff-type" "get-diff-attrs" "equal-structure?" "equal" "copy-text-keys" "copy-attrs-keys" "equal-attrs?"])

(defn ask "[function arguments] of one round." []
  (let [[a b] (texts/pair) s (layers/shape) l (r/one-of r/libraries) c (r/one-of r/assets)]
    (concat (for [f one] [f [a]]) (for [f two] [f [a b]])
            (for [f ["uses-library-colors?" "uses-library-color?" "uses-library-typographies?" "uses-library-typography?"]] [f [s l c]])
            [["sync-colors" [s l (r/library paints/library-color)]] ["sync-typographies" [(assoc s :type :text) l (r/library texts/library-typography)]]])))
