;; What a write may never do without being asked: lose a text, a token, a layer, a swapped piece or its order; leave a layer without size
;; or outside its board. Looks at the file as it was and as it would be, before anything is sent.
(ns penpot-cli.guard
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.types.component :as ctk]
   [app.common.types.container :as ctn]
   [app.common.types.file :as ctf]
   [app.common.types.shape.layout :as ctl]
   [clojure.string :as str]
   [penpot-cli.seen :as seen]))

(def kinds #{:content :layers :links :order :texts :names :hidden :components :tokens :sizes :outside})

(defn known? "`layers:NAME`: only the layers with that name, and what is inside, may go away. `content:TEXT`: only that text may go with another component." [kind]
  (or (contains? kinds kind) (str/starts-with? (name kind) "layers:") (str/starts-with? (name kind) "content:")))
(defn allowed? [allow {:keys [kind in gone]}]
  (or (contains? allow kind) (and (= :content kind) (contains? allow (keyword (str "content:" gone)))) (and (= :layers kind) (boolean (some #(contains? allow (keyword (str "layers:" %))) in)))))

(defn- box [s] (:selrect s))
(defn- inside? [a b] (and a b (>= (:x a) (- (:x b) 1)) (>= (:y a) (- (:y b) 1))
                          (<= (+ (:x a) (:width a)) (+ (:x b) (:width b) 1)) (<= (+ (:y a) (:height a)) (+ (:y b) (:height b) 1))))
(defn- apart? "Of another size." [a b] (some (fn [k] (> (abs (- (k a) (k b))) (max 0.6 (* 0.02 (k b))))) [:width :height]))
(defn- hugs?
  "A centred piece of its row, a little taller than it: it goes out the same above and below, as designed."
  [b p]
  (or (and (empty? (:shapes b)) (empty? (:fills b)) (empty? (:strokes b)) (cfh/frame-shape? b)) ; a gap with nothing in it
      (and (= :flex (:layout p)) (= :center (:layout-align-items p)) (#{:row :row-reverse} (:layout-flex-dir p)) (<= (- (:height (box b)) (:height (box p))) 4)
       (>= (:x (box b)) (- (:x (box p)) 1)) (<= (+ (:x (box b)) (:width (box b))) (+ (:x (box p)) (:width (box p)) 1)))))
(defn- brief [v] (let [t (pr-str v)] (if (> (count t) 70) (str (subs t 0 70) "...") t)))
(defn- size "With two decimals, as less than a whole point is a fault too." [{:keys [width height]}] (let [n #(/ (js/Math.round (* 100 %)) 100)] (str (n width) "x" (n height))))
(defn- place "Its size and where it is: either may be the wrong one." [{:keys [x y] :as box}] (str (size box) " at " (js/Math.round x) "," (js/Math.round y)))
(defn- unseen? [objects id] (boolean (some #(:hidden (get objects %)) (cons id (cfh/get-parent-ids objects id)))))

(defn- by-hand?
  "Whether a layer of a copy had (`a`) or has now (`b`) one of these things written in the copy itself, and not taken from its component."
  [a b & groups]
  (some (fn [s] (some (set groups) (:touched s))) [a b]))
(defn- own-content?
  "Whether a layer of a copy has something that its component did not give it."
  [s]
  (some #(or (ctk/swap-slot? %) (#{:text-content-text :text-content-structure :name-group :visibility-group} %)) (:touched s)))

(defn problems
  "`asked`: id -> kinds that this command changes there on purpose. A copy may also take what its component has: that is not a loss.
  `was`: file id -> data before the job, to know what changed in a library. Returns [{:kind :id :page :name :what}]."
  [before after libs asked & [was]]
  (let [allowed? (fn [id kind] (contains? (get asked id) kind))
        file     (get libs (:id after))]
    (into []
          (mapcat
           (fn [[page-id {name' :name new :objects :as page}]]
             (let [old  (get-in before [:data :pages-index page-id :objects])
                   cont (delay (ctn/make-container page :page))
                   main (fn [s] (try (ctf/find-ref-shape file @cont libs s :include-deleted? true) (catch :default _ nil)))
                   copy? (fn [s] (some? (:shape-ref s)))
                   say  (fn [s kind & what] {:kind kind :id (str (:id s)) :page name' :name (:name s) :what (apply str what)})]
               (when-not (or (nil? old) (identical? old new)) ; a new page has nothing to lose
                 (concat
                  ;; layers that go or come
                  (for [[id s] old :when (and (not (contains? new id)) (not (allowed? id :layers))
                                              (not (allowed? (:parent-id s) :layers))
                                              (or (not (copy? s)) (own-content? s))
                                              ;; the pieces of a component that was changed for another on purpose
                                              (not (some #(allowed? % :components) (cfh/get-parent-ids old id))))]
                    (assoc (say s :layers "the layer goes away" (when-let [t (seen/letters s)] (str " " (brief t))))
                           :in (into #{} (keep #(:name (get old %))) (cons id (cfh/get-parent-ids old id)))))
                  (for [[id s] new :when (and (not (contains? old id)) (not (copy? s)) (not (allowed? id :layers)))]
                    (say s :layers "a new layer that nobody asked for"))
                  ;; another component in the same place: the words written by hand that were seen must still be there
                  (for [[id s] old :when (and (not (contains? new id)) (some #{:text-content-text :text-content-structure} (:touched s)) (not (unseen? old id)))
                        :let [t (seen/letters s) near (some #(when (contains? new %) %) (cfh/get-parent-ids old id))
                              there (when near (into #{} (comp (map #(get new %)) (keep seen/letters)) (cfh/get-children-ids-with-self new near)))]
                        :when (and (seq t) (some #(allowed? % :components) (cfh/get-parent-ids old id)) (not (contains? there t)))]
                    (assoc (say s :content "its words go with the new component: " (brief t)) :gone t))
                  (mapcat
                   (fn [[id b]]
                     (let [a (get old id)]
                       (when (and a (not (identical? a b)))
                         (let [own?   (or (not (copy? a)) (own-content? a))
                               ta     (seen/letters a) tb (seen/letters b)
                               gone   (remove #(contains? (:applied-tokens b) %) (keys (:applied-tokens a)))
                               common (fn [s other] (filterv (set (:shapes other)) (:shapes s)))
                               seen?  (not (unseen? new id))
                               pa     (get old (:parent-id a)) pb (get new (:parent-id b))]
                           (keep identity
                                 [(when (and (not= ta tb) (not (allowed? id :texts))
                                             (or (not (copy? a)) (by-hand? a b :text-content-text :text-content-structure)))
                                    (say a :texts (brief ta) " -> " (brief tb)))
                                  (when (and (not= (:component-id a) (:component-id b)) (not (allowed? id :components)) (or (not (copy? a)) (ctk/get-swap-slot a) (ctk/get-swap-slot b)))
                                    (say a :components "the swapped piece or variant changes"))
                                  (when (and (not= (:name a) (:name b)) (not (allowed? id :names)) (or (not (copy? a)) (by-hand? a b :name-group)))
                                    (say a :names (brief (:name a)) " -> " (brief (:name b))))
                                  (when (and (not= (boolean (:hidden a)) (boolean (:hidden b))) (not (allowed? id :hidden)) (or (not (copy? a)) (by-hand? a b :visibility-group)
                                                 ;; a swapped piece has no mark of its own for this: it may only change with the layer of its place
                                                 (and (ctk/get-swap-slot a) (= (:component-id a) (:component-id b))
                                                      (let [m (try (seen/near-main {:file file :libs libs} {:page-id page-id :objects new} b) (catch :default _ nil))]
                                                        (or (nil? m) (not= (boolean (:hidden m)) (boolean (:hidden b))))))))
                                    (say a :hidden (if (:hidden b) "it is hidden" "it is shown")))
                                  (when (and (seq gone) (not (allowed? id :tokens)) own?)
                                    (let [m (when (copy? b) (main b)) lost (remove #(and m (not (contains? (:applied-tokens m) %))) gone)]
                                      (when (seq lost) (say a :tokens "loses " (brief (select-keys (:applied-tokens a) lost))))))
                                  (when (and (seq gone) (not (allowed? id :tokens)) (not own?))
                                    (let [m (main b) lost (filter #(contains? (:applied-tokens m) %) gone)]
                                      (when (seq lost) (say a :tokens "loses " (brief (select-keys (:applied-tokens a) lost)) ", its component has it"))))
                                  (when (and (< (count (:interactions b)) (count (:interactions a))) (not (allowed? id :links)))
                                    (say a :links "loses a link"))
                                  (when (and (not= (common a b) (common b a)) (not (allowed? id :order)) (or (not (copy? a)) (contains? (:touched a) :shapes-group)))
                                    (say a :order "its layers change their order"))
                                  (when (and seen? (not (allowed? id :sizes)) (contains? #{:frame :text :rect :image} (:type b)) (box a) (box b)
                                             (or (and (> (:width (box a)) 1.5) (< (:width (box b)) 1.5)) (and (> (:height (box a)) 1.5) (< (:height (box b)) 1.5))))
                                    (say b :sizes "is left without size: " (js/Math.round (:width (box b))) "x" (js/Math.round (:height (box b)))))
                                  ;; a drawing that went with the size of its frame and does not any more
                                  (when (and (copy? b) (not (allowed? id :sizes)) (not= (box a) (box b)))
                                    (let [of (fn [f objects] (seen/out-of-scale objects f (fn [s] (try (seen/near-main {:file file :libs libs} {:page-id page-id :objects objects} s) (catch :default _ nil)))))]
                                      (when-let [to (of b new)]
                                        (when-not (of a old)
                                          (say b :sizes "does not go with the size of its frame: " (place (box b)) ", it should be " (place to))))))
                                  ;; a size that no component changed, no layout gives and no mark says: it may not go in silence
                                  (when (and (copy? b) (= (:shape-ref a) (:shape-ref b)) (not (allowed? id :sizes)) (not= :text (:type b)) (box a) (box b) pa pb (box pa) (box pb)
                                             (not (contains? (:touched b) :geometry-group)) (not (:component-root b)) (not (:layout b)) (or (not (:layout pb)) (:layout-item-absolute b))
                                             (apart? (box a) (box b)) (not (apart? (box pa) (box pb))))
                                    (when-let [m (main b)]
                                      (let [m0 (some (fn [data] (some #(get-in % [:objects (:id m)]) (vals (:pages-index data)))) (vals was))]
                                        (when-not (and m0 (box m0) (box m) (apart? (box m0) (box m)))
                                          (say b :sizes "a size of its own goes away, and its component did not change: " (js/Math.round (:width (box a))) "x" (js/Math.round (:height (box a)))
                                               " -> " (js/Math.round (:width (box b))) "x" (js/Math.round (:height (box b))))))))
                                  (when (and seen? (not (allowed? id :outside)) pa pb (= (:id pa) (:id pb)) (cfh/frame-shape? pb) (not= (:id pb) (:frame-id pa))
                                             (not (ctl/position-absolute? b)) (not (hugs? b pb)) (inside? (box a) (box pa)) (not (inside? (box b) (box pb))))
                                    (say b :outside "comes out of " (:name pb)))])))))
                   new))))))
          (get-in after [:data :pages-index]))))
