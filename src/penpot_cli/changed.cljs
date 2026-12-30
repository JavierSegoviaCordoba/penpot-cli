;; Which boards of a file look different from the ones of a version of it: the pixels say it, not the layers. A board is painted in both unless nothing that a
;; picture has can be different in it.
(ns penpot-cli.changed
  (:require
   ["./pixels.js" :refer [compare outside]]
   ["node:fs" :as fs]
   [app.common.files.helpers :as cfh]
   [app.common.geom.point :as gpt]
   [app.common.geom.shapes :as gsh]
   [app.common.uuid :as uuid]
   [penpot-cli.areas :as areas]
   [penpot-cli.expected :as expected]
   [penpot-cli.files :as files]
   [penpot-cli.history :as history]
   [penpot-cli.log :as log]
   [penpot-cli.named :as named]
   [penpot-cli.looking :as looking]
   [penpot-cli.server :as server]
   [penpot-cli.updates :as updates]
   [penpot-cli.work :as work]
   [promesa.core :as p]))

;; --- what the layers say

(def ^:private unseen
  "What a layer has for the page and for its component, that the renderer never gets. All the rest is taken for something that is seen."
  #{:name :modified-at :plugin-data :interactions :applied-tokens :touched :shape-ref :component-id :component-file :component-root :main-instance :variant-id :variant-name :variant-error})
(def ^:private place #{:x :y :width :height :selrect :points :transform :transform-inverse :position-data})

(defn boards "What is seen on the pages of a file, each board or loose layer on its own: id -> where it is." [data]
  (into {} (for [{:keys [name objects]} (vals (:pages-index data)) id (:shapes (get objects uuid/zero)) :let [s (get objects id)] :when (and s (not (:hidden s)))]
             [id {:page name :name (:name s) :objects objects}])))
(defn- painted-of "The layers of a board without what is never painted." [id {:keys [objects]}]
  (into {} (map (fn [i] [i (reduce dissoc (into {} (get objects i)) unseen)])) (cfh/get-children-ids-with-self objects id)))

(defn- attributes "The names of what is different in a layer, its place and its size as one thing. The last decimals are no change." [a b]
  (let [l (into #{} (remove #(history/same? (get a %) (get b %))) (into (set (keys a)) (keys b)))]
    (vec (sort (cond-> (into #{} (comp (remove place) (map name)) l) (some place l) (conj "place and size"))))))
(defn layers "The layers of a board that may be seen different: what each one has, or that it is new or gone. One that only has another name is not here." [id was now]
  (let [a (painted-of id was) b (painted-of id now)]
    (into [] (keep (fn [i] (let [x (get a i) y (get b i) what (cond (nil? x) ["new"] (nil? y) ["gone"] :else (attributes x y))]
                             (when (seq what) {:id (str i) :name (:name (get (:objects (if y now was)) i)) :type (:type (or y x)) :what what}))))
          (distinct (concat (cfh/get-children-ids-with-self (:objects now) id) (cfh/get-children-ids-with-self (:objects was) id))))))

(defn sorted "The boards of both: {:new :gone, only in one, :same, that cannot look different, and :look, that have to be painted}." [was now]
  (merge {:new [] :gone [] :same [] :look []}
         (group-by #(cond (nil? (was %)) :new (nil? (now %)) :gone (= (painted-of % (was %)) (painted-of % (now %))) :same :else :look)
                   (distinct (concat (keys now) (keys was))))))

;; --- the pictures

(defn- paint "id -> its picture, in that folder. With `space`, the board has that much room at each side, see `areas/space`." [file ids out scale & [space]]
  (if (empty? ids) {}
      (p/let [_ (fs/mkdirSync out #js {:recursive true})
              {:keys [pictures]} (looking/picture {:now-is file :what (mapv str ids) :combinations [[]] :scale scale :out out :around space})]
        (into {} (map (juxt (comp uuid/uuid :id) identity)) pictures))))

;; --- what of it was not expected

(defn- beyond
  "The different pixels of a board that are out of the expected layers: {:pixels :box} or nil. The board is painted again in both states with room around it,
  so that each pixel has a known place."
  [id was now rules layers {:keys [before after out scale]}]
  (let [was-board (get was id) now-board (get now id)
        roots (expected/expected-layers rules was-board now-board layers)]
    (when-not (contains? roots id) ; all of the board may be different
      (let [space (areas/space (:objects was-board) (:objects now-board) id)
            folder (str out "/.whole")
            corner (let [c (- (* space scale))] [c c])]
        (p/let [a (paint before [id] (str folder "/before") scale space)
                b (paint after [id] (str folder "/after") scale space)
                found (outside (fs/readFileSync (:path (a id))) (fs/readFileSync (:path (b id)))
                               (clj->js {:beforeAt corner :afterAt corner :areas (areas/of (:objects was-board) (:objects now-board) id roots scale)}))]
          (fs/rmSync folder #js {:recursive true :force true})
          (js->clj found :keywordize-keys true))))))

(defn- judged
  "A different board with what nobody said of it: :expected, :surprises [layers] and :why, the reasons that are of the board as a whole. `pictures`: the files to
  paint it again from."
  [id was now d {:keys [expect] :as pictures}]
  (let [layers (:layers d)
        left (expected/surprises expect (get was id) (get now id) layers)]
    (p/let [beyond-them (when (and (empty? left) (not (:incomplete d)) (seq layers) (:pixels d)) (beyond id was now expect layers pictures))]
      (let [why (cond-> []
                  (empty? layers) (conj "it looks different and no layer says why")
                  (:incomplete d) (conj "it has a kind of drawing that is not painted, so it cannot be compared whole")
                  beyond-them (conj (let [[x y w h] (:box beyond-them)] (str (:pixels beyond-them) " pixels are different out of the expected layers, in " w "x" h " at " x "," y " of the board"))))]
        (assoc d :expected (and (empty? left) (empty? why)) :surprises left :why why)))))

(defn judged-alone "A board that is in only one of both: expected when a rule with +box is about it." [id was now d {:keys [expect]}]
  (let [said (some :box (expected/roots expect (get was id) (get now id) id))]
    (assoc d :expected (boolean said) :surprises [] :why (if said [] [(str "the board is " (:is d))]))))

;; --- what the pictures say

(defn- in-the-corner "The place of a board on its page is not its look, but the renderer paints a side a bit out of its pixel far from the corner of the page: one
  that is in another place is painted at the corner in both." [file was now ids]
  (let [at (fn [m id] (select-keys (:selrect (get-in m [id :objects id])) [:x :y])) moved (into #{} (remove #(= (at was %) (at now %))) ids)]
    (update-in file [:data :pages-index] update-vals
               (fn [{:keys [objects] :as page}]
                 (assoc page :objects (reduce (fn [o id] (let [{:keys [x y]} (:selrect (get o id)) by (gpt/point (- x) (- y))] (reduce (fn [o i] (update o i #(gsh/move % by))) o (cfh/get-children-ids-with-self o id))))
                                              objects (filter moved (:shapes (get objects uuid/zero)))))))))
(defn- against "What is different in a board that was painted in both, or nil. A kind of drawing that is not painted cannot be said to be equal when it is another one." [id was now a b]
  (let [seen     (js->clj (compare (fs/readFileSync (:path a)) (fs/readFileSync (:path b))) :keywordize-keys true)
        ls       (layers id was now)
        unsure   (and (or (:incomplete a) (:incomplete b)) (some #(= :svg-raw (:type %)) ls))]
    (when (or seen unsure)
      (cond-> (merge {:is "changed" :layers ls} (dissoc seen :before :after)) seen (assoc :sizes [(:before seen) (:after seen)]) unsure (assoc :incomplete true)))))

(defn- hidden "The boards that are hidden in both, or in the only one where they are: they are not looked at." [was now]
  (let [of (fn [data] (into {} (for [{:keys [objects]} (vals (:pages-index data)) id (:shapes (get objects uuid/zero))] [id (boolean (:hidden (get objects id)))])))
        a (of was) b (of now)]
    (count (filter #(and (get a % true) (get b % true)) (into (set (keys a)) (keys b))))))

(defn- chosen
  "The boards, of both, that `--board` names: {what was written {id way}}."
  [was now typed]
  (into {} (for [t typed]
             [t (into {} (for [boards [was now] [id b] boards :when (named/called? b id t)] [(str id) (str (:page b) " > " (:name b))]))])))

(defn compared
  "What is different between two states of a file: {:boards how many :painted :equal :changed [boards]}. The pictures of the ones that are different stay
  in `out`. With `expect`, rules of `expected/rule`, the second mode: each board says whether it is :expected, :expect how many layers each rule is about, and
  :hidden how many boards were not looked at. With `board`, names or ids, only those are compared: :chosen {name {id way}} and :others how many are not."
  [before after {:keys [out scale expect libs board] :as asked}]
  (let [all-was (boards (:data before)) all-now (boards (:data after))
        picked (when (seq board) (chosen all-was all-now board))
        ids (when picked (into #{} (comp (mapcat keys) (map uuid/uuid)) (vals picked)))
        only (fn [m] (cond-> m ids (select-keys ids)))
        was (only all-was) now (only all-now) {:keys [new gone same look]} (sorted was now)
        ready (fn [f] (in-the-corner f was now look))
        ;; what a layer says, without the place of its board on the page
        states (fn [f] (let [f' (ready f) of (boards (:data f'))]
                         (into {} (map (fn [[id b]] [id (assoc b :libs (assoc libs (:id f) f))])) (only of))))
        stood (states before) stands (states after)]
    (doseq [d ["/before" "/after"]] (fs/rmSync (str out d) #js {:recursive true :force true})) ; the pictures of another time are of no board of now
    (p/let [a (paint (ready before) (into look gone) (str out "/before") scale)
            b (paint (ready after) (into look new) (str out "/after") scale)]
      (p/let [of      (fn [id] (merge {:id (str id)} (select-keys (or (now id) (was id)) [:page :name])))
              files   {:before (ready before) :after (ready after) :out out :scale (or scale 1) :expect expect}
              changed (p/loop [todo (seq look) changed []]
                        (if-not todo changed
                          (let [id (first todo)]
                            (p/let [d (against id (stood id) (stands id) (a id) (b id))
                                    d (when d (if expect (judged id stood stands d files) d))]
                              (when-not d (doseq [x [(a id) (b id)]] (fs/rmSync (:path x))))
                              (p/recur (next todo) (cond-> changed d (conj (merge (of id) d {:before (:path (a id)) :after (:path (b id))}))))))))]
        (cond-> {:boards (count (into (set (keys was)) (keys now))) :painted (count look) :equal (- (+ (count same) (count look)) (count changed))
                 :changed (-> changed
                              (into (map (fn [id] (cond->> (assoc (of id) :is "new" :after (:path (b id))) expect (#(judged-alone id stood stands % asked))))) new)
                              (into (map (fn [id] (cond->> (assoc (of id) :is "gone" :before (:path (a id))) expect (#(judged-alone id stood stands % asked))))) gone))}
          picked (assoc :chosen picked :others (count (remove ids (into (set (keys all-was)) (keys all-now)))))
          expect (assoc :hidden (hidden (:data before) (:data after)) :expect (expected/matched expect stood stands)))))))

(defn- with-updates
  "The `library` rules with the components that changed, and what is said of them: {:rules :library}."
  [rules file at]
  (if-not (some #(= :library (:kind %)) rules)
    (p/resolved {:rules rules})
    (p/let [{:keys [components] :as found} (updates/of-file file at)
            ids (into #{} (map (juxt :file :id)) components)]
      {:rules (mapv #(cond-> % (= :library (:kind %)) (assoc :components ids)) rules)
       :library (update found :components (partial mapv #(select-keys % [:library :name])))})))

(defn look-at
  "The difference of a file with its version `since`: {:id :label :at}. `expect`: the rules as they were written. `board`: the only boards to compare."
  [{:keys [file since out scale expect board]}]
  (p/let [t0    (log/now)
          rules (some->> (seq expect) (mapv expected/rule))
          now   (files/read-file (uuid/uuid file))
          old   (server/rpc "get-file-snapshot" {:file-id (:id now) :id (uuid/uuid (:id since))})
          libs  (when (some #(= :component (:kind %)) rules) (work/libs-of now)) ; the names of the components
          {:keys [rules library]} (with-updates rules now (:at since))
          r     (compared (assoc (files/plain old) :id (:id now)) now {:out (str out "/" file) :scale (or scale 1) :expect rules :libs libs :board board})]
    (assoc (cond-> r library (assoc :library library)) :id file :file (:name now) :since since :seconds (log/secs t0))))
