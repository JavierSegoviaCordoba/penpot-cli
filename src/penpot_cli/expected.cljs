;; What a person says that is going to look different, `--expect`, and what of a board is not that. The layers say it, attribute by attribute: a layer that
;; something else pushed, resized or painted is a surprise, however the pictures look.
(ns penpot-cli.expected
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.types.component :as ctk]
   [app.common.types.components-list :as ctkl]
   [app.common.uuid :as uuid]
   [clojure.string :as str]
   [penpot-cli.history :as history]
   [penpot-cli.named :as named]))

(defn rule
  "One rule of `--expect`: `images`, `library`, `board:<name>`, `layer:<name>` or `component:<name>`, a name or an id, each one with `+box` if those may also
  move, be resized, appear or go. A `library` rule gets in `:components` the [file id] of each component that changed."
  [text]
  (let [typed (str/trim text) box (str/ends-with? typed "+box")
        said (cond-> typed box (subs 0 (- (count typed) 4)))
        [_ kind called] (re-matches #"(images|library|board|layer|component)(?::(.+))?" said)]
    (when-not (and kind (= (contains? #{"images" "library"} kind) (nil? called)))
      (throw (ex-info (str "refused: --expect \"" text "\" is not images, library, board:<name>, layer:<name> or component:<name>, with +box or without") {})))
    {:text typed :kind (keyword kind) :called (some-> called str/trim) :box box}))

;; --- which layers a rule is about

(defn picture?
  "Whether the layer shows a picture: it is one, or one fills it or draws its line."
  [s]
  (boolean (or (= :image (:type s)) (some :fill-image (:fills s)) (some :stroke-image (:strokes s)))))

(defn- component? [{:keys [objects libs]} id called]
  (let [s (get objects id)]
    (boolean (when (:component-id s)
               (or (= called (str (:component-id s)))
                   (when-let [{:keys [path name]} (ctkl/get-component (get-in libs [(:component-file s) :data]) (:component-id s) true)]
                     (= called (if (str/blank? path) name (str path " / " name)))))))))

(defn- about?
  "Whether the rule is about that layer itself, in one state: {:page :objects :libs}."
  [{:keys [kind called components]} {:keys [objects] :as state} id]
  (let [s (get objects id)]
    (case kind
      :images (picture? s)
      :library (contains? components [(:component-file s) (:component-id s)])
      :board (and (= uuid/zero (:parent-id s)) (named/called? state id called))
      :layer (named/called? state id called)
      :component (component? state id called))))

(defn- states "The states where the layer is." [was now id] (filterv #(contains? (:objects %) id) [was now]))

(defn roots
  "The rules that are about this layer itself, in every state where it is."
  [rules was now id]
  (let [there (states was now id)]
    (filterv (fn [r] (and (seq there) (every? #(about? r % id) there))) rules)))

(defn holder
  "The layer around this one that a rule is about, with everything inside: its id, or nil. In every state where the layer is."
  [rules was now id]
  (let [whole (remove #(= :images (:kind %)) rules)
        of (fn [{:keys [objects] :as state}]
             (first (filter (fn [p] (and (not= uuid/zero p) (some #(about? % state p) whole))) (cfh/get-parent-ids objects id))))
        found (mapv of (states was now id))]
    (when (and (seq found) (every? some? found)) (first found))))

;; --- what of a change nobody said

(def ^:private boxes [:x :y :width :height :selrect :points :transform :transform-inverse])
(def ^:private paint "What may change in a picture layer: how it is painted, never where it is." #{"fills" "strokes" "metadata" "r1" "r2" "r3" "r4" "shadow" "blur" "background-blur" "opacity" "blend-mode"})

(defn- moved? [a b] (boolean (some #(not (history/same? (get a %) (get b %))) boxes)))

(defn- not-said
  "Of what is different in the layer `id`, what no rule says; nil or empty when it is all said. `inside`: it is in a layer that a rule is about."
  [rules was now {:keys [id what]} inside]
  (let [id (uuid/uuid id) a (get (:objects was) id) b (get (:objects now) id)
        own (roots rules was now id)
        box (some :box own)
        look (some #(not= :images (:kind %)) own)
        presence #{"new" "gone" "hidden"}]
    (cond
      inside []
      (empty? own) what
      :else (into [] (remove (fn [w]
                               (cond (presence w) box
                                     (= "place and size" w) (or box (and look (not (moved? a b)))) ; the letters laid out again in the same box
                                     :else (or look (paint w)))))
                  what))))

(defn- same-but
  "Whether two lists of layers inside are the same without the ones that may come and go."
  [a b excused]
  (= (remove excused a) (remove excused b)))

(defn surprises
  "Of the `layers` that are different in a board (`changed/layers`), what nobody said: [{:id :name :what}]. `was` and `now`: {:page :objects :libs}."
  [rules was now layers]
  (let [judged (mapv (fn [x] (assoc x :left (not-said rules was now x (holder rules was now (uuid/uuid (:id x)))))) layers)
        excused (into #{} (comp (filter (fn [x] (and (some #{"new" "gone"} (:what x)) (empty? (:left x))))) (map #(uuid/uuid (:id %)))) judged)]
    (into [] (keep (fn [{:keys [id name left]}]
                     (let [i (uuid/uuid id)
                           left (cond->> left (same-but (:shapes (get (:objects was) i)) (:shapes (get (:objects now) i)) excused) (remove #{"shapes"}))]
                       (when (seq left) {:id id :name name :what (vec left)}))))
          judged)))

(defn expected-layers
  "The layers that a rule is about and that have some change, in them or inside: where the pictures may be different."
  [rules was now layers]
  (into #{} (keep (fn [{:keys [id]}]
                    (let [i (uuid/uuid id)]
                      (or (holder rules was now i) (when (seq (roots rules was now i)) i)))))
        layers))

(defn matched
  "Which layers each rule is about, on the boards of both states, {id {:page :name :objects :libs}}: [{:rule :layers how many :found {id way}}]. A rule about none
  is most likely a name that was not written right; one that a name makes about several is refused, so some are said with their way."
  [rules was now]
  (mapv (fn [r]
          (let [found (into {} (for [boards [was now]
                                     [board state] boards
                                     id (cfh/get-children-ids-with-self (:objects state) board)
                                     :when (about? r state id)]
                                 [(str id) (delay (named/way state id))]))]
            {:rule (:text r) :layers (count found) :found (into {} (map (fn [[id way]] [id @way])) (take 12 found))}))
        rules))
