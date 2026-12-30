;; The faults of a design, each one with an id that can be read and, when there is one right answer, the change that mends it. Reads only. It never decides
;; how something looks: what could be mended in two ways is said with `:fix nil`, for a person.
(ns penpot-cli.fixes
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.types.component :as ctk]
   [app.common.types.components-list :as ctkl]
   [app.common.types.container :as ctn]
   [app.common.types.file :as ctf]
   [app.common.uuid :as uuid]
   [clojure.string :as str]
   [penpot-cli.raw-numbers :as raw-numbers]
   [penpot-page.values :as penpot]))

(defn- near [v] (/ (js/Math.round (* 1000 v)) 1000))
(defn- flat? "A line that is straight: one of its sides has nothing." [{:keys [width height]}] (or (< width 0.05) (< height 0.05)))

(defn- shown-scale
  "How much Penpot's painter thins the line already: a straight one keeps the change of size in its transform, across it."
  [{:keys [transform selrect]}]
  (if (or (nil? transform) (not (flat? selrect))) 1
      (let [{:keys [a b c d]} transform] (if (< (:height selrect) 0.05) (js/Math.hypot c d) (js/Math.hypot a b)))))

(defn- line-width
  "The thickness that the line of a layer needs to look as in its drawing, `m`, which has another size. Nil when it has it, when a token gives it or when
  the drawing is stretched, as then no thickness is the right one."
  [s m scale]
  (let [[a b] [(first (:strokes s)) (first (:strokes m))] now (:stroke-width a) from (:stroke-width b)]
    (when (and scale a b (= 1 (count (:strokes s)) (count (:strokes m))) (number? now) (number? from) (pos? from)
               (not-any? #(str/starts-with? (name %) "stroke-width") (concat (keys (:applied-tokens s)) (keys (:applied-tokens m)))))
      (let [want (near (/ (* from scale (shown-scale m)) (shown-scale s)))]
        (when (> (abs (- now want)) (max 0.02 (* 0.01 want))) want)))))

(defn- top "The board of the page where a layer is." [objects s]
  (loop [p s] (if (or (nil? p) (= uuid/zero (:parent-id p))) p (recur (get objects (:parent-id p))))))

(defn- drawing "The whole drawing that a line is a part of." [objects s]
  (loop [s s] (let [p (get objects (:parent-id s))] (if (= :group (:type p)) (recur p) s))))

(defn lines
  "The lines of the drawings that a copy has at another size: Penpot changes the drawing and not its lines. `shapes`: only of those layers of the page."
  [file libs {:keys [objects] :as page} & [shapes]]
  (let [c    (ctn/make-container page :page)
        ref  (fn [s] (try (ctf/find-ref-shape file c libs s :include-deleted? true :with-context? true) (catch :default _ nil)))
        from (memoize (fn [id] (loop [s (get objects id) n 0] (if-let [m (when (and (:shape-ref s) (< n 20)) (if (zero? n) (ref s) (or (get objects (:shape-ref s)) (some #(get-in % [:objects (:shape-ref s)]) (mapcat #(vals (get-in % [:data :pages-index])) (vals libs))))))] (recur m (inc n)) (when (pos? n) s)))))
        ;; how much smaller the whole drawing is, from the group that it is in: the only thing that says it for a line
        scale (memoize (fn [id] (loop [p (get objects id) out nil]
                                  (if (or (nil? p) (not= :group (:type p))) out
                                      (recur (get objects (:parent-id p))
                                             (let [a (:selrect p) b (:selrect (from (:id p)))]
                                               (if (or (nil? b) (flat? a) (flat? b)) out
                                                   (let [x (/ (:width a) (:width b)) y (/ (:height a) (:height b))] (if (< (abs (- x y)) (* 0.02 x)) x out)))))))))]
    (keep (fn [s] (when (and (= :path (:type s)) (:shape-ref s) (seq (:strokes s)))
                    (when-let [m (from (:id s))]
                      (when-let [w (line-width s m (scale (:parent-id s)))]
                        {:rule :lines :page page :shape s :of (drawing objects s) :property "line-width" :is (near (:stroke-width (first (:strokes s)))) :to w}))))
          (or shapes (vals objects)))))

(def ^:private property-of
  "The name of an attribute as a person says it."
  (merge {:fill "color" :stroke-color "line-color" :width "width" :height "height" :row-gap "gap" :column-gap "gap"}
         (zipmap [:r1 :r2 :r3 :r4] (repeat "corners")) (zipmap [:p1 :p2 :p3 :p4] (repeat "padding")) (zipmap [:m1 :m2 :m3 :m4] (repeat "margin"))))
(defn- property [attr] (get property-of attr (name attr)))

(defn- number [v] (let [n (js/parseFloat v)] (when-not (js/isNaN n) n)))
(defn- lost-token?
  "A copy lost the token of its component and kept its value: with the token nothing changes on the screen, and the next change of the token reaches it."
  [tokens s attr want is]
  (and (some? want) (nil? is)
       (let [now (if (#{:width :height} attr) (get-in s [:selrect attr]) (get s attr)) to (number (:resolved-value (get tokens want)))]
         (and (number? now) (some? to) (< (abs (- now to)) 0.05)))))

(defn- seen-by-check
  "What `check` finds, but not what a copy inside of a main component has of its own: a component is made of others that it changes. A number that is not the one of its token has one right answer, the token; what a copy has of its own is for a person: it can be
  its component that is wrong, or be so on purpose (`@own` says it)."
  [file faults tokens]
  (let [pages (vals (get-in file [:data :pages-index]))]
    (keep (fn [{:keys [kind attr id what copy want]}]
            (let [id (uuid/uuid id) {:keys [objects] :as page} (first (filter #(contains? (:objects %) id) pages)) s (get objects id) token (get-in s [:applied-tokens attr])]
              (when s
                (if (= :value kind) (when token {:rule :value :page page :shape s :of s :property (property attr) :attr attr :token token :what what})
                    (when-not (and (not (#{:lost :drawing :scale} attr)) (some #(:main-instance (get objects %)) (cfh/get-parent-ids objects id)))
                      (let [on (when (str/starts-with? (name attr) "token-") (keyword (subs (name attr) 6)))]
                        (merge {:rule :own :page page :shape s :of s :property (property attr) :attr attr :copy copy :what what}
                               (cond (= :drawing attr) {:rule :drawing}
                                     (and on (lost-token? tokens s on want (get-in s [:applied-tokens on]))) {:rule :token :attr on :property (property on) :token want}))))))))
          faults)))

(defn- in-drawing? "Whether it is a part of a drawing: something in a group." [objects s] (some #(= :group (:type (get objects %))) (cfh/get-parent-ids objects (:id s))))

(defn- paints
  "The colour that a layer has by hand, whole and alone: [attribute colour]. A colour of a library is not by hand, and what a copy has is of its component."
  [s]
  (when-not (or (:shape-ref s) (:hidden s) (:is-variant-container s)) ; the line of a group of variants is of Penpot
    (let [plain (fn [m color opacity] (when (and (get m color) (= 1 (get m opacity 1)) (nil? (:fill-color-ref-id m)) (nil? (:stroke-color-ref-id m)) (nil? (:fill-color-gradient m)) (nil? (:stroke-color-gradient m)))
                                        (str/upper-case (get m color))))
          fills (if (= :text (:type s)) (into #{} (map :fills) (filter :text (tree-seq :children :children (:content s)))) #{(:fills s)})
          tokens (:applied-tokens s) fill (first fills)]
      (cond-> []
        (and (= 1 (count fills)) (= 1 (count fill)) (nil? (:fill tokens)) (nil? (:typography-ref-id s))) (conj [:fill (plain (first fill) :fill-color :fill-opacity)])
        (and (= 1 (count (:strokes s))) (nil? (:stroke-color tokens))) (conj [:stroke-color (plain (first (:strokes s)) :stroke-color :stroke-opacity)])
        true (->> (filterv second))))))

(def ^:private drawn #{:path :bool :svg-raw :group :circle})
(defn- without-token
  "Colours by hand in a design that has tokens. When exactly one token has that colour it is the one. With several or
  none a person decides. The inside of a drawing is left alone: its colours are its own, also when one is by chance the one of a token."
  [tokens {:keys [objects] :as page}]
  (let [by-color (reduce (fn [m [n t]] (if-let [c (when (= :color (:type t)) (penpot/value->color (:resolved-value t)))]
                                         (cond-> m (= 1 (:opacity c 1)) (update (str/upper-case (:color c)) (fnil conj (sorted-set)) n)) m)) {} tokens)]
    (when (seq by-color)
      (for [s (vals objects) :when (not (or (= uuid/zero (:id s)) (drawn (:type s)) (in-drawing? objects s))) [attr color] (paints s) :let [l (get by-color color)]]
        {:rule :color :page page :shape s :of s :property (property attr) :attr attr :color color :tokens (vec l)}))))

;; Penpot cannot swap such a piece: it takes it away. So it follows its component again, layer by layer, and nothing of what it has is touched.
(defn- alike "{id: id of the one of the main} of a layer and what it has inside, when both are made of the same." [objects main s m]
  (when (and s m (= (:type s) (:type m)) (= (count (:shapes s)) (count (:shapes m))))
    (reduce (fn [out [a b]] (if-let [l (alike objects main (get objects a) (get main b))] (into out l) (reduced nil))) {(:id s) (:id m)} (map vector (:shapes s) (:shapes m)))))
(defn follow-again
  "{id of the layer: id of the layer of its component} for a piece and all that it has inside, when it is made as its component; nil when it is not and there is no one answer."
  [libs objects s]
  (let [data (get-in libs [(:component-file s) :data])]
    (when-let [comp (when (ctk/instance-head? s) (ctkl/get-component data (:component-id s)))]
      (alike objects (:objects (ctf/get-component-page data comp)) s (ctf/get-component-root data comp)))))

;; A layer of a copy follows one of its component. When the component made that one again, the copy is left with a layer that follows nothing: no change reaches
;; it anymore, and an update of the library does not see it.
(defn- orphans
  "The layers of the copies that follow a layer that their component does not have anymore; not what is inside of another one of them."
  [file libs {:keys [objects] :as page}]
  (let [c     (ctn/make-container page :page)
        lost? (memoize (fn [id] (let [s (get objects id)] (and (some? (:shape-ref s)) (nil? (try (ctf/find-ref-shape file c libs s :include-deleted? true) (catch :default _ s)))))))]
    (for [s (vals objects) :when (and (lost? (:id s)) (not (lost? (:parent-id s))))
          :let [again (follow-again libs objects s)]]
      {:rule :orphan :page page :shape s :of s :property "piece" :again again})))

;; --- as they are said
;; `:ask` is for a fix that nothing but an equal value proposes: a colour by hand that is, by chance or on purpose, the one of a token. A person says it is that token.

(defn- slug [s] (-> (str s) (str/replace #"@[a-z-]+(:[^@]*)?" "") (.normalize "NFD") (str/replace #"[\u0300-\u036f]" "") str/lower-case (str/replace #"[^a-z0-9]+" "-") (str/replace #"^-+|-+$" "")))
(defn- way "The names from its board to the layer." [objects s]
  (loop [p s out ()] (if (or (nil? p) (= uuid/zero (:id p))) (vec out) (recur (get objects (:parent-id p)) (cons (:name p) out)))))

(defn- kind
  "What a fault is, for a program: a value has its property too."
  [{:keys [rule property]}]
  (let [of (fn [type] {:type type :property property})]
    (case rule
      (:color :number) (of "without-token")
      :value           (of "token-value")
      :token           (of "lost-token")
      :own             (of "own-value")
      :lines           {:type "line-width"}
      :drawing         {:type "out-of-box"}
      :orphan          {:type "lost-piece"})))

(defn- said
  "A fault as people and programs read it: what is wrong in one layer with one property. `rows`: its attributes, or the lines of its drawing."
  [file-name rows]
  (let [{:keys [rule page of token tokens color copy]} (first rows) objects (:objects page) b (top objects of) names (way objects of)
        whats (str/join "; " (distinct (map :what rows))) sizes (fn [k] (str/join ", " (sort (distinct (map k rows)))))
        short (cond-> [(slug (first names))] (next names) (conj (slug (peek names))) true (conj (:property (first rows))))
        used  (distinct (map :token rows))]
    (merge {:base (str/join "-" (remove str/blank? short)) :file file-name :page (:name page) :layer (str/join " > " names) :board (:name b) :board-id (str (:id b)) :layer-id (str (:id of)) :kind (kind (first rows))}
           (case rule
             :lines {:problem (str "The drawing has another size here and its lines did not go with it: " (sizes :is)) :fix (str "Use a line of " (sizes :to))}
             :value {:problem (str "The value is not the one of its token: " whats) :fix (str "Use " (str/join ", " used))}
             :own   {:problem (str "Not as its component" (when copy (str " \"" copy "\"")) ": " whats) :fix nil}
             :orphan {:problem "Its component does not have this piece anymore: no change of the component reaches it" :fix (when (:again (first rows)) "Make it follow its component again")}
             :drawing {:problem (str "Its drawing is out of its box: " whats) :fix "Put the drawing back in its box"}
             :token {:problem (str "It lost the token of its component" (when copy (str " \"" copy "\"")) ": " whats) :fix (str "Use " (str/join ", " used))}
             :number (let [sure (every? #(= 1 (count (:tokens %))) rows)]
                       {:problem (str "A number without a token: " (str/join ", " (sort (distinct (map #(str (:value %)) rows))))
                                      (when (some (comp next :tokens) rows) "; several tokens have it") (when (some (comp empty? :tokens) rows) "; no token has it"))
                        :fix (when sure (str "Use " (str/join ", " (sort (distinct (mapcat :tokens rows)))))) :ask sure})
             :color {:problem (str (if (= :fill (:attr (first rows))) "Colour " "Line of colour ") color " without a token" (when (next tokens) (str "; it is the one of " (str/join ", " tokens)))) :fix (when (= 1 (count tokens)) (str "Use " (first tokens))) :ask (= 1 (count tokens))}))))

;; The token of the colour of a line is given again after its thickness, as Penpot takes it off.
(defn- thinned "The operations that give a line its thickness." [{:keys [shape to]}]
  (let [id (str (:id shape))]
    (cond-> [{:op "line-width" :id id :width to}]
      (:stroke-color (:applied-tokens shape)) (conj {:op "set" :id id :tokens {(:stroke-color (:applied-tokens shape)) [:stroke-color]}}))))

(defn- piece "The change of a fix, as a piece of a job." [file rows]
  (let [{:keys [rule shape token tokens]} (first rows) id (str (:id shape)) base {:file (str (:id file))}]
    (case rule
      :lines (merge base {:do "ops" :ops (into [] (mapcat thinned) rows)})
      ;; a token that a layer has already is not applied again by the page: it is taken off and put on, and the value is the one of the token
      :value (merge base {:do "ops" :ops (into [] (mapcat (fn [[token rows]] (let [attrs (mapv :attr rows)] [{:op "set" :id id :dropTokens (mapv name attrs)} {:op "set" :id id :tokens {token attrs}}]))) (group-by :token rows))})
      :color (when (= 1 (count tokens)) (merge base {:do "ops" :ops [{:op "set" :id id :tokens {(first tokens) (mapv :attr rows)}}]}))
      :orphan (when (:again (first rows)) (merge base {:do "ops" :ops [{:op "follow-again" :id id}]}))
      :drawing (merge base {:do "ops" :ops [{:op "redraw" :id id}]})
      :number (when (every? #(= 1 (count (:tokens %))) rows)
                (merge base {:do "ops" :ops (mapv (fn [[token rows]] {:op "set" :id id :tokens {token (mapv :attr rows)}}) (group-by (comp first :tokens) rows))}))
      :token (merge base {:do "ops" :ops (mapv (fn [r] {:op "set" :id id :tokens {(:token r) [(:attr r)]}}) rows)})
      nil)))

(defn with-ids
  "Gives each fault its id: the board, the layer and what is wrong in it, `button-primary-color`. When several would have the same one, each takes the end of the
  id of its layer too, `button-primary-color-1a2b3c`, that is always `:long`: it is the same whatever else is in the design."
  [faults]
  (let [n (frequencies (map :base faults))]
    (mapv (fn [{:keys [base layer-id] :as x}] (let [long (str base "-" (subs layer-id 30))] (-> x (dissoc :base) (assoc :id (if (= 1 (n base)) base long) :short base :long long)))) faults)))

(defn no-theme "What `fixes` could not look at in a file, said as a fault for a person." [file file-name]
  {:base "no-theme" :file file-name :page "" :layer "" :layer-id (str (:id file)) :kind {:type "no-theme"} :problem "No theme is on, so the values of its tokens were not looked at" :fix nil :piece nil})

(defn faults
  "The faults of a file. `found`: the ones of `check`; `tokens`: the values of its tokens, or nil."
  [file file-name libs found tokens]
  (let [pages (vals (get-in file [:data :pages-index]))
        rows  (concat (mapcat #(lines file libs %) pages) (seen-by-check file found tokens) (mapcat #(orphans file (assoc libs (:id file) file) %) pages) (mapcat #(without-token tokens %) pages) (mapcat #(raw-numbers/without-token tokens %) pages))]
    (->> (group-by (juxt :rule (comp :id :of) :property) rows) vals
         (map (fn [rows] (assoc (said file-name rows) :piece (piece file rows))))
         (sort-by (juxt :page :board :layer :base)) vec)))
