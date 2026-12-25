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
   [penpot-cli.copies :as copies]))

(def kinds #{:layers :links :order :texts :names :hidden :components :tokens :sizes :outside})

(defn known? "`layers:NAME`: only the layers with that name, and what is inside, may go away. `content:TEXT`: only that text may go with another component." [kind]
  (or (contains? kinds kind) (str/starts-with? (name kind) "layers:") (str/starts-with? (name kind) "content:")))
(defn allowed? [allow {:keys [kind in]}]
  (or (contains? allow kind) (and (= :layers kind) (boolean (some #(contains? allow (keyword (str "layers:" %))) in)))))

(defn- box [s] (:selrect s))
(defn- inside? [a b] (and a b (>= (:x a) (- (:x b) 1)) (>= (:y a) (- (:y b) 1))
                          (<= (+ (:x a) (:width a)) (+ (:x b) (:width b) 1)) (<= (+ (:y a) (:height a)) (+ (:y b) (:height b) 1))))
(defn- hugs?
  "A centred piece of its row, a little taller than it: it goes out the same above and below, as designed."
  [b p]
  (or (and (empty? (:shapes b)) (empty? (:fills b)) (empty? (:strokes b)) (cfh/frame-shape? b)) ; a gap with nothing in it
      (and (= :flex (:layout p)) (= :center (:layout-align-items p)) (#{:row :row-reverse} (:layout-flex-dir p)) (<= (- (:height (box b)) (:height (box p))) 4)
       (>= (:x (box b)) (- (:x (box p)) 1)) (<= (+ (:x (box b)) (:width (box b))) (+ (:x (box p)) (:width (box p)) 1)))))
(defn- brief [v] (let [t (pr-str v)] (if (> (count t) 70) (str (subs t 0 70) "...") t)))
(defn- unseen? [objects id] (boolean (some #(:hidden (get objects %)) (cons id (cfh/get-parent-ids objects id)))))

(defn- own-content?
  "Whether a layer of a copy has something that its component did not give it."
  [s]
  (some #(or (ctk/swap-slot? %) (#{:text-content-text :text-content-structure :name-group :visibility-group} %)) (:touched s)))

(defn problems
  "`asked`: id -> kinds that this command changes there on purpose. A copy may also take what its component has: that is not a loss.
  Returns [{:kind :id :page :name :what}]."
  [before after libs asked]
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
                    (assoc (say s :layers "the layer goes away" (when-let [t (copies/letters s)] (str " " (brief t))))
                           :in (into #{} (keep #(:name (get old %))) (cons id (cfh/get-parent-ids old id)))))
                  (for [[id s] new :when (and (not (contains? old id)) (not (copy? s)) (not (allowed? id :layers)))]
                    (say s :layers "a new layer that nobody asked for"))
                  (mapcat
                   (fn [[id b]]
                     (let [a (get old id)]
                       (when (and a (not (identical? a b)))
                         (let [own?   (or (not (copy? a)) (own-content? a))
                               ta     (copies/letters a) tb (copies/letters b)
                               gone   (remove #(contains? (:applied-tokens b) %) (keys (:applied-tokens a)))
                               common (fn [s other] (filterv (set (:shapes other)) (:shapes s)))
                               seen?  (not (unseen? new id))
                               pa     (get old (:parent-id a)) pb (get new (:parent-id b))]
                           (keep identity
                                 [(when (and (not= ta tb) (not (allowed? id :texts))
                                             (or (not (copy? a)) (some #{:text-content-text :text-content-structure} (:touched a))))
                                    (say a :texts (brief ta) " -> " (brief tb)))
                                  (when (and (not= (:component-id a) (:component-id b)) (not (allowed? id :components)) (or (not (copy? a)) (ctk/get-swap-slot a)))
                                    (say a :components "the swapped piece or variant changes"))
                                  (when (and (not= (:name a) (:name b)) (not (allowed? id :names)) (or (not (copy? a)) (contains? (:touched a) :name-group)))
                                    (say a :names (brief (:name a)) " -> " (brief (:name b))))
                                  (when (and (not= (boolean (:hidden a)) (boolean (:hidden b))) (not (allowed? id :hidden)) (or (not (copy? a)) (contains? (:touched a) :visibility-group)))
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
                                  (when (and seen? (not (allowed? id :outside)) pa pb (= (:id pa) (:id pb)) (cfh/frame-shape? pb) (not= (:id pb) (:frame-id pa))
                                             (not (ctl/position-absolute? b)) (not (re-find #"@scroll" (str (:name pb)))) (not (hugs? b pb)) (inside? (box a) (box pa)) (not (inside? (box b) (box pb))))
                                    (say b :outside "comes out of " (:name pb)))])))))
                   new))))))
          (get-in after [:data :pages-index]))))
