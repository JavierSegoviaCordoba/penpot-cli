;; The layout of a whole page, with the renderer that a person sees.
(ns penpot-cli.laying-out
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.types.shape.layout :as ctl]
   [app.common.uuid :as uuid]
   [app.main.data.workspace.wasm-text :as dwwt]
   [app.common.geom.point :as gpt]
   [app.common.types.modifiers :as ctm]
   [app.main.data.workspace.modifiers :as dwm]
   [app.main.data.workspace.shapes :as dwsh]
   [app.main.store :as st]
   [potok.v2.core :as ptk]
   [promesa.core :as p]
   [penpot-cli.numbers :as numbers]
   [penpot-cli.opened :refer [beat! done take! data-now goto! file-id all-files]]
   [penpot-cli.own-places :as own-places]
   [penpot-cli.page :as page]
   [penpot-cli.seen :as seen]))

;; In an update a layer whose place was touched stays where it is, and what it has inside goes where it would be in the component: the drawing of an icon
;; is left out of its frame. Each one goes back to the place that its frame gives it, with the renderer of the page, the outer ones first.
(defn- put-in-place!
  "`odd`: layers of the page -> {layer {:x :y :width :height}}, where each one has to be. What is inside of another one waits for it."
  [page-id odd]
  (p/loop [left 4]
    (let [objects (get-in (data-now) [:pages-index page-id :objects]) odd' (odd objects)
          tree    (into {} (comp (remove (fn [[id _]] (some odd' (cfh/get-parent-ids objects id))))
                                 (map (fn [[id to]] (let [b (:selrect (get objects id)) by (fn [k] (if (> (k b) 0.01) (/ (k to) (k b)) 1)) x (by :width) y (by :height)]
                                                      [id {:modifiers (cond-> (ctm/empty)
                                                                        (or (> (abs (- 1 x)) 0.0001) (> (abs (- 1 y)) 0.0001)) (ctm/resize (gpt/point x y) (gpt/point (:x b) (:y b)))
                                                                        true (ctm/move (gpt/point (- (:x to) (:x b)) (- (:y to) (:y b)))))}]))))
                        odd')]
      (when (and (seq tree) (pos? left))
        (p/do (st/emit! (dwm/apply-wasm-modifiers tree :ignore-touched true :ignore-constraints true :ignore-snap-pixel true :skip-component-sync? true))
              (->> (page/end!) (p/fmap take!))
              (p/recur (dec left)))))))

(defn- main-of "A layer of the page -> the one of its component that it follows." [page-id objects]
  (let [libs (all-files) file (get libs (file-id))]
    (fn [s] (try (seen/near-main {:file file :libs libs} {:page-id page-id :objects objects} s) (catch :default _ nil)))))

(defn frame-drawings! "All the ones of a page, or only the ones of `ids`." [page-id & [ids]]
  (put-in-place! page-id
                 (fn [objects]
                   (let [follows (main-of page-id objects)]
                     (into {} (keep (fn [s] (when-let [to (seen/out-of-scale objects s follows)] [(:id s) to]))) (if ids (keep #(get objects %) ids) (vals objects)))))))

(defn keep-own-places!
  "The pieces that following a component moved in their frames are where they go. `before`: the data of the file before it. `asked`: the layers whose place somebody
  chose since then."
  [before asked]
  (let [odd (fn [id was] (fn [objects] (own-places/moved was objects (main-of id objects) asked)))]
    (p/loop [l (for [[id {:keys [objects]}] (:pages-index (data-now)) :let [was (get-in before [:pages-index id :objects])] :when (and was (not (identical? was objects)) (seq ((odd id was) objects)))] [id was])]
      (when-let [[id was] (first l)]
        (p/do (goto! id) (put-in-place! id (odd id was)) (p/recur (next l)))))))

;; An update lays out the page that is open with the renderer, and every other page of the file with the old engine of the browser, that knows less
;; of texts and of boxes that hug: its heights are not the ones that a person sees when that page is touched. So each one is opened and laid out again.
;; A paragraph is broken into lines in the whole part of its width: in a box of 144.99998 a title that needs 145 has two lines. The layout leaves such numbers.
(defn- hairs "The texts of a page whose width is a hair under a whole number." [objects]
  (filter (fn [t] (and (= :auto-height (:grow-type t)) (let [w (get-in t [:selrect :width] 0) r (js/Math.round w)] (and (< w r) (< (- r w) 0.001))))) (vals objects)))

(defn lay-out-page!
  "Measures the texts and lays out the boards of a page. A text that has another width after it, or a hair less than a whole one, is measured again, a few times at most."
  [p]
  (p/loop [left 4]
    (let [objects #(get-in (data-now) [:pages-index p :objects]) all (vals (objects)) texts (filter #(and (cfh/text-shape? %) (not= :fixed (:grow-type %))) all)
          boards (into #{} (comp (filter ctl/any-layout?) (map :id)) all)]
      (when-let [l (seq (hairs (objects)))]
        (st/emit! (dwsh/update-shapes (into [] (comp (mapcat #(cons (:id %) (cfh/get-parent-ids (objects) (:id %)))) (distinct) (remove #{uuid/zero})) l) numbers/clean-shape {:ignore-touched true})))
      (when (seq texts) (st/emit! (dwwt/resize-wasm-text-all (mapv :id texts) {:skip-component-sync? true})))
      (when (seq boards) (st/emit! (ptk/data-event :layout/update {:page-id p :ids boards :skip-component-sync? true})))
      (p/do (->> (page/end!) (p/fmap take!))
            (let [now (objects)]
              (when (and (> left 1) (or (and (= left 4) (seq (hairs now))) (some (fn [t] (> (abs (- (get-in t [:selrect :width]) (get-in now [(:id t) :selrect :width] 0))) 0.1)) (filter #(= :auto-height (:grow-type %)) texts))))
                (p/recur (dec left))))))))

(defn lay-out-again! [n drawings?]
  (p/loop [l (into [] (comp (filter #(= (file-id) (:file-id %))) (mapcat :pages) (distinct) (filter (set (:pages (data-now))))) (subvec (:commits @done) n))]
    (when-let [p (first l)]
      (p/do (beat! "laying out the pages") (goto! p) (lay-out-page! p) (when drawings? (frame-drawings! p)) (p/recur (next l))))))
