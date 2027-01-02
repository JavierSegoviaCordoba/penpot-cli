;; Two values that are the same, with no tolerance. A drawing is its points: Penpot compares its bytes, and a line has some that nobody reads and that keep what was there before.
(ns penpot-cli.exactly
  (:require
   [app.common.types.path :as path]))

(defn exactly? [a b]
  (or (= a b) (and (path/content? a) (path/content? b) (= (vec a) (vec b)))))

(defn unlike "The attributes of `x` that are not the same in `y`." [x y]
  (remove #(exactly? (get x %) (get y %)) (keys x)))

(defn alike? "Two layers with the same attributes, and each one the same." [x y]
  (and (= (count x) (count y)) (empty? (unlike x y))))

(defn not-given
  "The layers of the pages of `end` that are not so in `here`: [[name attributes]], the first ones. Where the letters are is measured again by who opens the file."
  [here end]
  (into [] (comp (mapcat (fn [[id page]] (map (fn [s] [s (get-in here [id :objects (:id s)])]) (vals (:objects page)))))
                 (remove (fn [[s was]] (identical? s was)))
                 (keep (fn [[s was]] (when-let [odd (seq (remove #{:position-data} (unlike s was)))] [(:name s) (vec odd)])))
                 (take 5))
        end))
