;; A piece drawn by hand that is a component: a copy of it takes its place, with all that the piece has.
(ns penpot-cli.take-places
  (:require
   [app.common.data :as d]
   [app.common.files.changes-builder :as pcb]
   [app.common.files.helpers :as cfh]
   [app.common.logic.shapes :as cls]
   [app.common.types.component :as ctk]
   [app.common.types.file :as ctf]
   [app.common.types.container :as ctn]
   [app.main.data.changes :as dch]
   [app.main.data.helpers :as dsh]
   [app.main.data.workspace.shape-layout :as dwsl]
   [app.main.data.workspace.shapes :as dwsh]
   [app.main.store :as st]
   [app.plugins.shape :as shape]
   [cuerdas.core :as str]
   [potok.v2.core :as ptk]
   [promesa.core :as p]
   [penpot-cli.finding :refer [component-at]]
   [penpot-cli.opened :refer [no data-now file-id me whole-key id-of page-with words-of base-name]]
   [penpot-cli.page :as page]))

(defn- wrapped "The layers of a piece down to the copies in it, them too, in their order as they are seen: [heads others]." [objects id]
  (let [walk (fn walk [id] (mapcat (fn [i] (let [s (get objects i)] (if (ctk/instance-head? s) [s] (cons s (walk i))))) (reverse (:shapes (get objects id)))))]
    ((juxt filter remove) ctk/instance-head? (walk id))))

(defn- family "Variants of one component go in the place of one another." [s]
  (let [c (component-at (:id s))] (or (:variant-id c) (:component-id s))))

(defn- in-order "[[of the piece, of the copy]] by `key-of`, the first with the first. What the piece has and the copy has no place for is an error, and nothing is lost in silence."
  [what key-of mine places]
  (first (reduce (fn [[out free] s] (let [k (key-of s) to (first (filter #(= k (key-of %)) free))]
                                      (when-not to (no "the component has no place for " what " \"" (:name s) "\"" (when-let [n (seq (filter #(= k (key-of %)) places))] (str ": it has " (count n) " of them"))))
                                      [(conj out [s to]) (remove #(= (:id to) (:id %)) free)])) [[] places] mine)))

(defn take-places!
  "What is in the piece `id` goes to the copy `copy-id`: each copy that it has to the next place of the same component, as a swap does, so it keeps everything
  of its own; its words to the text with the same name; its name, links and place to the copy. A place that is left over is hidden, and one that has a size
  of its own, as the one of an icon, gives it to what comes. `into`: id of a copy of the piece -> name of the place where it goes, when the first one is not it."
  [id copy-id into']
  (let [id (id-of id) copy-id (id-of copy-id) page-id (page-with copy-id) page (get-in (data-now) [:pages-index page-id]) objects (:objects page) piece (get objects id) copy (get objects copy-id)
        [mine others] (wrapped objects id) [places inside] (wrapped objects copy-id)
        chosen (into {} (map (fn [[i n]] [(id-of (whole-key i)) n])) (js->clj into'))
        _      (when-let [i (first (remove (set (map :id mine)) (keys chosen)))] (no "\"into\" says " i ", that is not a copy of the piece"))
        given  (into [] (comp (filter #(chosen (:id %))) (map (fn [s] (let [n (chosen (:id s)) l (filter #(= n (base-name %)) places)] (if (= 1 (count l)) [s (first l)] (no "the component has " (count l) " places called " n)))))) mine)
        _      (when-not (= (count given) (count (distinct (map (comp :id second) given)))) (no "\"into\" gives one place twice"))
        pairs  (into given (in-order "the copy" family (remove #(chosen (:id %)) mine) (remove (set (map second given)) places)))
        texts  (in-order "the text" base-name (filter cfh/text-shape? others) (filter cfh/text-shape? inside))
        drawn  (remove #(or (cfh/text-shape? %) (cfh/frame-shape? %)) others)
        _      (when-let [s (first drawn)] (no "the component has no place for \"" (:name s) "\", that is drawn by hand too"))
        frames (for [s others :when (and (cfh/frame-shape? s) (or (seq (:interactions s)) (str/includes? (:name s) "@")))]
                 (let [l (filter #(and (cfh/frame-shape? %) (= (base-name s) (base-name %))) inside)] (if (= 1 (count l)) [s (first l)] (no "the component has no board \"" (base-name s) "\", and the one of the piece has marks or links"))))
        libs   (dsh/lookup-libraries @st/state) file {:id (file-id) :data (data-now)} cont (ctn/make-container page :page)
        slots  (into {} (map (fn [[s to]] [(:id s) (ctf/find-swap-slot to cont file libs)])) pairs)
        at     (fn [now i] (let [p (get now (:parent-id (get now i)))] [(:id p) (d/index-of (:shapes p) i)]))
        base   (-> (pcb/empty-changes nil page-id) (pcb/with-page page) (pcb/with-objects objects))
        moved  (reduce (fn [c [s to]]
                         (let [[parent index] (at (pcb/get-objects c) (:id to))
                               c (pcb/update-shapes c [(:id s)] #(-> % (dissoc :component-root) (ctk/set-swap-slot (get slots (:id s)))) {:ignore-touched true})
                               c (second (cls/generate-delete-shapes c (:data file) page (pcb/get-objects c) (d/ordered-set (:id to)) {:allow-altering-copies true :ignore-touched true}))]
                           (pcb/change-parent c parent [(get (pcb/get-objects c) (:id s))] index {:allow-altering-copies true :ignore-touched true})))
                       base pairs)
        tokens (select-keys (:applied-tokens piece) [:m1 :m2 :m3 :m4])
        keep'  (cond-> (select-keys piece [:layout-item-h-sizing :layout-item-margin :layout-item-margin-type :layout-item-absolute :layout-item-align-self :layout-item-z-index :constraints-h :constraints-v :interactions :hidden])
                 (= :fill (:layout-item-v-sizing piece)) (assoc :layout-item-v-sizing :fill))]
    (st/emit! (dch/commit-changes moved))
    (st/emit! (dwsh/update-shapes [copy-id] (fn [s] (cond-> (merge s keep') (seq tokens) (update :applied-tokens merge tokens)))))
    (p/do (page/settle!)
          ;; the width of its place; it is given before anything is hidden, as the height that goes with it is the one of now
          (when (and (not (#{:fill :auto} (:layout-item-h-sizing piece))) (> (abs (- (:width piece) (:width copy))) 0.01))
            (p/do (let [^js c (shape/shape-proxy me (file-id) page-id copy-id)] (.resize c (:width piece) (.-height c)))
                  (page/settle!)
                  (when-let [v (:layout-item-v-sizing copy)] (st/emit! (dwsl/update-layout-child [copy-id] {:layout-item-v-sizing v})))))
          (page/settle!)
          (let [proxy (fn [i] (shape/shape-proxy me (file-id) page-id i)) ^js c (proxy copy-id) used (into #{} (map (comp :id second)) pairs)]
            (when (not= (:name piece) (:name copy)) (set! (.-name c) (:name piece)))
            (doseq [[s to] pairs :let [size (select-keys (:applied-tokens to) [:width :height]) sizing (select-keys to [:layout-item-h-sizing :layout-item-v-sizing])]
                    :when (every? #(contains? #{nil :fix} %) (vals (merge {:h (:layout-item-h-sizing to) :v (:layout-item-v-sizing to)} sizing)))
                    :when (or (not= size (select-keys (:applied-tokens s) [:width :height])) (> (abs (- (:width s) (:width to))) 0.01) (> (abs (- (:height s) (:height to))) 0.01))]
              (.resize ^js (proxy (:id s)) (:width to) (:height to))
              (st/emit! (dwsh/update-shapes [(:id s)] (fn [x] (update x :applied-tokens #(merge (dissoc % :width :height) size))))))
            (doseq [[s to] frames] (let [^js x (proxy (:id to))] (when (not= (:name s) (:name to)) (set! (.-name x) (:name s))) (when (seq (:interactions s)) (st/emit! (dwsh/update-shapes [(:id to)] #(assoc % :interactions (:interactions s)))))))
            (doseq [[s to] texts] (let [^js x (proxy (:id to))]
                                    (when (not= (words-of (:content s)) (words-of (:content to))) (set! (.-characters x) (words-of (:content s))))
                                    (when (not= (:name s) (:name to)) (set! (.-name x) (:name s)))
                                    (when (not= (boolean (:hidden s)) (boolean (:hidden to))) (set! (.-hidden x) (boolean (:hidden s))))))
            (doseq [to places :when (not (or (used (:id to)) (:hidden to)))] (set! (.-hidden (proxy (:id to))) true))
            (let [with-text (into #{} (map (comp :id second)) texts)]
              (doseq [to inside :when (and (cfh/text-shape? to) (not (with-text (:id to))) (not (:hidden to)))] (set! (.-hidden (proxy (:id to))) true)))
            (page/settle!))
          ;; what was hidden or came in changes the height of the copy, and so of everything around it
          (st/emit! (ptk/data-event :layout/update {:ids (let [now (get-in (data-now) [:pages-index page-id :objects])] (into [] (filter #(:layout (get now %))) (concat (cfh/get-children-ids-with-self now copy-id) (cfh/get-parent-ids now copy-id))))}))
          (page/settle!))))
