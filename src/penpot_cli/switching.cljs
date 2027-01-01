;; Another variant or another component in the place of a copy, with all that the copy says of itself: what Penpot keeps, and what it leaves out.
(ns penpot-cli.switching
  (:require
   [app.common.files.changes-builder :as pcb]
   [app.common.files.helpers :as cfh]
   [app.common.files.variant :as cfv]
   [app.common.types.variant :as ctv]
   [app.main.data.changes :as dch]
   [app.main.data.workspace.shapes :as dwsh]
   [app.main.data.workspace.transforms :as dwt]
   [app.main.store :as st]
   [cuerdas.core :as str]
   [potok.v2.core :as ptk]
   [promesa.core :as p]
   [penpot-cli.copies :refer [token!]]
   [penpot-cli.finding :refer [component-at]]
   [penpot-cli.laying-out :refer [frame-drawings!]]
   [penpot-cli.opened :refer [no data-now file-id id-of page-with layer all-files]]
   [penpot-cli.page :as page]
   [penpot-cli.related :as related]
   [penpot-cli.seen :as seen]))

(defn variant-with
  "The id of the variant that has those `values` {property value} and, of them, the one most like the copy: the one that Penpot takes. Straight to it, and not a
  property after another: what a person wrote in the copy would be lost in a variant in the middle where it does not fit."
  [id values]
  (let [{:keys [variant-id variant-properties main-instance-page]} (component-at id) values (update-keys values str/lower)
        data   (get-in (all-files) [(:component-file (layer id)) :data])
        wanted (mapv (fn [{:keys [name] :as property}] (assoc property :value (get values (str/lower name) (:value property)))) variant-properties)
        fits   (filter (fn [c] (every? (fn [[a b]] (or (not (contains? values (str/lower (:name a)))) (= (:value a) (:value b)))) (map vector wanted (:variant-properties c))))
                       (cfv/find-variant-components data (get-in data [:pages-index main-instance-page :objects]) variant-id))]
    (when-let [odd (first (remove (into #{} (map (comp str/lower :name)) variant-properties) (keys values)))]
      (no "it has no property " odd "; it has " (str/join ", " (map :name variant-properties))))
    (when (empty? fits) (no "there is no variant with " (pr-str values)))
    (:id (apply min-key #(ctv/distance wanted (:variant-properties %)) (reverse fits)))))

(defn- page-of [id] (get-in (data-now) [:pages-index (page-with id)]))
(defn said "The layers of a copy before it changes, for `give-back!`." [id] (related/layers (all-files) (page-of id) id))

(defn- give-data! [lost]
  (when-let [ids (seq (keep (fn [[id {:keys [data]}]] (when (seq data) id)) lost))]
    (st/emit! (dwsh/update-shapes (vec ids) (fn [s] (update s :plugin-data #(merge-with merge % (:data (get lost (:id s)))))) {:ignore-touched true}))))

(defn- give-tokens! "The ones whose value is there already are only written; the page gives the value of the rest." [id tokens]
  (let [{there false gone true} (group-by (comp :put? val) tokens)]
    (when (seq there) (st/emit! (dwsh/update-shapes [id] (fn [s] (update s :applied-tokens merge (into {} (map (fn [[attr {:keys [token]}]] [attr token])) there))))))
    (p/loop [l (seq (group-by (comp :token val) gone))]
      (when-let [[token given] (first l)]
        (p/do (token! id token (mapv name (keys given))) (page/settle!) (p/recur (next l)))))))

(defn- put-in-order!
  "Penpot takes the swapped pieces of a copy to its new variant one by one, and from the second one on it can put them in another place than theirs."
  [id]
  (let [{page-id :id :keys [objects] :as page} (page-of id) libs (all-files) file (get libs (file-id))
        main-of (fn [s] (seen/near-main {:file file :libs libs} {:page-id page-id :objects objects} s))
        odd     (related/out-of-order (related/layers libs page id) objects main-of)]
    (when (seq odd)
      ;; without it, Penpot leaves the pieces of a copy as they are, in silence
      (let [of-a-copy (fn [l] (mapv #(assoc % :allow-altering-copies true) l))]
        (st/emit! (dch/commit-changes (-> (reduce (fn [c [parent kids]] (pcb/reorder-children c parent kids))
                                                  (-> (pcb/empty-changes nil page-id) (pcb/with-page page) (pcb/with-objects objects)) odd)
                                          (update :redo-changes of-a-copy) (update :undo-changes of-a-copy))))
        (st/emit! (ptk/data-event :layout/update {:ids (filterv #(:layout (get objects %)) (keys odd))}))))))

(defn give-back! "`was`: what `said` gave before the copy changed." [was id]
  (let [lost (related/lost was (said id))]
    (p/do (give-data! lost)
          (p/loop [l (seq lost)] (when-let [[id {:keys [tokens]}] (first l)] (p/do (give-tokens! id tokens) (p/recur (next l)))))
          (page/settle!)
          (put-in-order! id)
          (page/settle!)
          ;; Penpot keeps the size that a person gave to a piece, and leaves its drawing with the one of the component
          (frame-drawings! (page-with id) (set (cfh/get-children-ids (:objects (page-of id)) id))))))

(defn given-size
  "The sides of a copy that its place chose, by hand or with a token: {side {:size :token}}. The ones that hug what is inside or fill their place are not."
  [id]
  (let [s (layer id) sizing {:width :layout-item-h-sizing :height :layout-item-v-sizing}]
    (into {} (comp (filter #(contains? #{nil :fix} (get s (sizing %)))) (map (fn [side] [side {:size (get-in s [:selrect side]) :token (get-in s [:applied-tokens side])}])))
          (seen/given-axes (all-files) s))))

(defn give-size! "A side written by hand goes to the new one only if that one does not hug what it has inside." [id given]
  (let [s (layer id) {with-token true by-hand false} (group-by (comp some? :token val) given) hugs? {:width (= :auto (:layout-item-h-sizing s)) :height (= :auto (:layout-item-v-sizing s))}]
    (p/do (doseq [[side {:keys [size]}] by-hand :when (and (not (hugs? side)) (> (abs (- size (get-in s [:selrect side]))) 0.01))] (st/emit! (dwt/update-dimensions [id] side size)))
          (page/settle!)
          (give-tokens! id (into {} (map (fn [[side {:keys [token]}]] [side {:token token :put? true}])) with-token)))))
