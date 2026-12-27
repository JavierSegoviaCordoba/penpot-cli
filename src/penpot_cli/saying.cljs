;; A picture of a board with other words in its texts, as the ones of another language: nothing is saved. The words come from an extension.
(ns penpot-cli.saying
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.types.text :as txt]
   [app.common.uuid :as uuid]
   [clojure.string :as cstr]
   [penpot-cli.engine :as engine]
   [promesa.core :as p]))

(defn- looks
  "The pieces of a text and the place where each one begins, in order. The end of a paragraph is one letter more."
  [paragraphs]
  (first (reduce (fn [[found at] {:keys [children]}]
                   (let [[found at] (reduce (fn [[found at] piece] [(conj found [at piece]) (+ at (count (:text piece)))]) [found at] children)]
                     [found (inc at)]))
                 [[] 0] paragraphs)))

(defn with-runs
  "The content of a text with other words. Each run has the look of the letter that was in the place `like`, and a paragraph the one of its number."
  [content runs]
  (let [paragraphs (vec (get-in content [:children 0 :children]))
        looks      (looks paragraphs)
        look-at    (fn [like] (second (or (last (take-while #(<= (first %) like) looks)) (first looks))))
        lines      (reduce (fn [lines {:keys [text like]}]
                             (let [[here & more] (map #(assoc (look-at like) :text %) (cstr/split text #"\n" -1))]
                               (into (conj (pop lines) (conj (peek lines) here)) (map vector) more)))
                           [[]] runs)
        full       (fn [pieces] (let [some-words (filterv #(seq (:text %)) pieces)] (if (seq some-words) some-words (vec (take 1 pieces)))))]
    (assoc-in content [:children 0 :children]
              (into [] (map-indexed (fn [i pieces] (-> (get paragraphs i (peek paragraphs)) (dissoc :key) (assoc :children (full pieces))))) lines))))

(defn say
  "The layers of a page with the words of `says`: id -> runs."
  [objects says]
  (reduce-kv (fn [o id runs] (cond-> o (cfh/text-shape? (get o id)) (update id #(-> % (update :content with-runs runs) (dissoc :position-data))))) objects says))

(defn- top-of "The layer of the page where `id` is." [objects id]
  (or (last (remove uuid/zero? (cfh/get-parent-ids objects id))) id))

(defn- lay-out
  "The board `top` laid out again as Penpot's page does when a text changes: the text is measured, its boards make room, and what got another width is
  measured again. Only the texts of `said`, and the ones that this moves: another one that was not right in the file stays as it is."
  [objects top said]
  (let [page (uuid/next) there (engine/only-what-paints objects top)]
    (p/let [_ (engine/stage! there page)]
      (let [inside (cfh/get-children-ids-with-self objects top)
            width  (fn [o id] (get-in o [id :selrect :width]))
            after  (loop [now there times 5]
                     (let [stale (filterv #(or (said %) (not= (width now %) (width there %))) (engine/stale-texts now 0.1))]
                       (if (or (empty? stale) (zero? times)) now
                           (recur (first (engine/apply-modifiers page now (engine/text-modifiers now stale))) (dec times)))))]
        (into objects (map (fn [id] [id (get after id)])) inside)))))

(defn laid-out "Each board of `ids` laid out again, a promise." [objects ids said]
  (p/loop [tops (seq (distinct (map #(top-of objects %) ids))) objects objects]
    (if-not tops objects
      (p/let [objects (lay-out objects (first tops) said)] (p/recur (next tops) objects)))))

(defn- out-by "How much a layer is out of the boards that cut it." [objects id]
  (let [box (fn [i] (let [{:keys [x y width height]} (get-in objects [i :selrect])] [x y (+ x width) (+ y height)]))
        [l t r b] (box id)]
    (reduce max 0 (for [i (cfh/get-parent-ids objects id) :let [s (get objects i)]
                        :when (and (not (uuid/zero? i)) (cfh/frame-shape? s) (not (:show-content s)))
                        :let [[l' t' r' b'] (box i)]]
                    (max (- l' l) (- t' t) (- r r') (- b b'))))))

(defn does-not-fit? "Whether a text is more out of its boards than it was with its own words." [before after id]
  (> (out-by after id) (+ 1 (out-by before id))))

(defn seen? "Whether a layer is seen inside the board `board`." [objects board id]
  (loop [i id] (let [s (get objects i)] (cond (or (nil? s) (:hidden s) (= 0 (:opacity s))) false (= i board) true (uuid/zero? i) false :else (recur (:parent-id s))))))

(defn asked "What the command brings, as [id -> runs, id -> why it stays as it is]." [says]
  (let [by (fn [k] (into {} (keep (fn [x] (when-let [v (get x k)] [(uuid/uuid (:id x)) v]))) says))] [(by :runs) (by :left)]))

(defn words-of [objects id] (txt/content->text (:content (get objects id))))
