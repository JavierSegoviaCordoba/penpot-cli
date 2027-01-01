;; Contents of a text, pairs of them that are nearly the same, and the typographies of a library.
(ns penpot-random.texts
  (:require
   [app.common.types.fills :as fills]
   [penpot-random.choose :refer [assets below chance libraries mix mixed one-of shuffled times]]
   [penpot-random.paints :refer [any-fills any-strokes link]]))

(def text-values
  {:font-id ["sourcesanspro" "gfont-inter" nil "" "Infinity" "-Infinityx"] :font-family ["sourcesanspro" "Inter" "1Font" "1.0005Font"]
   :font-variant-id ["regular" "bold" "700" "700italic" nil] :font-size ["14" 14 "14.0004" "14.01" "20" "20px" "20.0009" 20 "" nil "x" "1e1" 10 " 10"]
   :font-weight ["400" 400 "700" "bold" nil false] :font-style ["normal" "italic" nil] :line-height ["1.2" 1.2 "1.33333" "1.3333333333333333" nil [] 1.3333]
   :letter-spacing ["0" 0 "0.0001" "-1" -1 "" nil "-0" 0.5 ".5"] :text-decoration ["none" "underline" nil] :text-transform ["none" "uppercase" {} nil]
   :typography-ref-id (into [nil] assets) :typography-ref-file (into [nil] libraries) :text-align ["left" "right" nil] :text-direction ["ltr" "rtl"] :vertical-align ["top" "center"]
   :key ["a1" "b2"] :grow-type [:fixed :auto-width] :name ["John Doe"]})
(defn attrs [lo hi] (into {} (map (fn [k] [k (one-of (get text-values k))])) (take (+ lo (below (inc (- hi lo)))) (shuffled (keys text-values)))))
(defn with-paint [m] (cond-> m (chance 60) (assoc :fills (any-fills)) (chance 15) (assoc :strokes (any-strokes))))
(defn with-link [m] (cond-> m (chance 50) (link :typography-ref-file :typography-ref-id)))

(defn piece [style]
  (if (chance 3) (one-of [nil {} "John" [] '() 3 {:type "other" :text "John"} {:type nil :text "Doe"} {:text nil}])
      (mix {:text (one-of ["John" "Doe" "" "hello@example.com" "ñ 😀"])} (if (chance 60) style (with-link (with-paint (attrs 0 9)))))))
(defn paragraph [style]
  (if (chance 2) (piece style)
      (let [children (times 0 3 #(piece style))]
        (mix {:type "paragraph"} (when (chance 97) {:children (if (chance 3) (apply list children) children)}) (if (chance 60) style (with-paint (attrs 0 6)))))))
(defn content []
  (let [style (with-link (with-paint (attrs 0 7)))]
    (case (below 30)
      0 (one-of [nil {} "John" [] {:type "root"} {:type "root" :children []} {:type "root" :children nil}])
      1 (let [p (piece style)] (if (map? p) (mix p {:type nil}) p))
      (mix {:type "root"} {:children (times 1 2 #(mix {:type "paragraph-set"} {:children (times 0 3 (fn [] (paragraph style)))}))} (attrs 0 3)))))

(defn changed "The same content with a few things changed somewhere." [v]
  (let [into-children (fn [v] (if (and (vector? (:children v)) (seq (:children v))) (update v :children #(update % (below (count %)) changed)) v))
        again (fn [v] (if (chance 30) (changed v) v))]
    (if-not (map? v) (if (chance 50) v (piece {}))
            (again
             (case (below 10)
               (0 1 2 3) (into-children v)
               4 (let [k (one-of (keys text-values))] (assoc v k (one-of (get text-values k))))
               5 (if-let [k (seq (remove #{:type :children :text} (keys v)))] (dissoc v (one-of (vec k))) v)
               6 (if (contains? v :text) (assoc v :text (one-of ["Jane" "John" nil])) v)
               7 (if (contains? v :fills) (let [f (:fills v)] (assoc v :fills (if (vector? f) (if (every? #(some % [:fill-color :fill-color-gradient :fill-image]) f) (fills/from-plain f) f) (vec f)))) (with-paint v))
               8 (if (and (vector? (:children v)) (chance 40)) (update v :children #(if (and (seq %) (chance 50)) (pop %) (conj % (piece {})))) (into-children v))
               9 (into {} (shuffled v)))))))

(def style-changes [(fn [v] v) changed changed changed (fn [_] (content))])
(defn pair [] (let [a (content) b ((one-of style-changes) a)] (if (chance 50) [a b] [b a])))

(defn library-typography [id]
  (mix {:id id :name "Title"} (dissoc (attrs 0 12) :key :name) (when (chance 50) {:path "Big" :modified-at (js/Date. 1577836800000)})
       (when (chance 20) {:plugin-data {:john {"a" "1"}}}) (when (chance 30) (mixed {}))))
