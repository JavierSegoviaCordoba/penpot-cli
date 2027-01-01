;; `ctx` of the operations (ops.js): what the plugin API of the page does not have.
(ns penpot-cli.context
  (:require
   [app.common.types.components-list :as ctkl]
   [app.common.uuid :as uuid]
   [app.main.data.plugins :as dp]
   [app.main.data.workspace :as dw]
   [app.main.data.workspace.libraries :as dwl]
   [app.main.data.workspace.shape-layout :as dwsl]
   [app.main.data.workspace.shapes :as dwsh]
   [app.main.data.workspace.tokens.library-edit :as dwtle]
   [app.main.data.workspace.tokens.propagation :as dwtp]
   [app.main.data.workspace.variants :as dwv]
   [app.main.store :as st]
   [app.plugins.library :as library]
   [app.plugins.shape :as shape]
   [app.plugins.tokens :as tokens]
   [promesa.core :as p]
   [penpot-cli.another-page :refer [duplicate!]]
   [penpot-cli.asked :as asked]
   [penpot-cli.copies :refer [keywords layout! resize! assign-cells! token! linked? reset-copies!]]
   [penpot-cli.finding :refer [find-component find-asset component-at props-of]]
   [penpot-cli.fixes :as fixes]
   [penpot-cli.following :refer [redraw! thin-inside!]]
   [penpot-cli.laying-out :refer [lay-out-page!]]
   [penpot-cli.opened :refer [no names data-now goto! file-id me id-of page-with layer the-page]]
   [penpot-cli.page :as page]
   [penpot-cli.related :as related]
   [penpot-cli.seen :as seen]
   [penpot-cli.switching :as switching]
   [penpot-cli.take-places :refer [take-places!]]
   [penpot-cli.token-names :as token-names]))

(def ctx
  (let [clj #(js->clj % :keywordize-keys true)]
    #js {:settle (fn [] (page/settle!))
         :name (fn [as id] (when (and as id) (swap! names assoc as (str id))) nil)
         :id (fn [v] (str (id-of v)))
         :shape (fn [v only?] (p/let [id (if (= v (str uuid/zero)) uuid/zero (id-of v)) page-id (page-with id) _ (when-not only? (goto! page-id))] (shape/shape-proxy me (file-id) page-id id)))
         :samePage (fn [a b] (= (unchecked-get a "$page") (unchecked-get b "$page")))
         :pageOf (fn [v] (goto! (page-with (id-of v))))
         :page (fn [v] (if v (goto! (the-page v)) (when (< 1 (count (:pages (data-now)))) (no "say \"to\", the layer where it goes, or \"page\""))))
         :pageId (fn [v] (str (the-page (or v (no "page is missing")))))
         :component (fn [v opts] (let [[f c] (find-component v (clj opts))] (library/lib-component-proxy me (:id f) (:id c))))
         :componentOf (fn [v] (let [s (layer (id-of v)) c (or (:component-id s) (some #(when (and (:variant-id %) (= (:id s) (:variant-id %))) (:id %)) (vals (:components (data-now)))))] (str (or c (no (:name s) " is not a component")))))
         :variant (fn [v] (let [c (component-at (id-of v))] (when (:variant-id c) (props-of (id-of v)))))
         :properties (fn [id] (clj->js (mapv :name (:variant-properties (ctkl/get-component (data-now) (uuid/uuid id))))))
         :rename (fn [id n] (st/emit! (dwv/rename-comp-or-variant-and-main (uuid/uuid id) n)))
         :color (fn [v lib] (let [[f id] (find-asset :colors v lib "colour")] (library/lib-color-proxy me (:id f) id)))
         :typography (fn [v lib] (let [[f id] (find-asset :typographies v lib "typography")] (library/lib-typography-proxy me (:id f) id)))
         :renameAsset (fn [x n] (let [id (unchecked-get x "$id")] (st/emit! (if (library/lib-color-proxy? x) (dwl/rename-color (file-id) id n) (dwl/rename-typography (file-id) id n)))))
         :token token!
         :resize (fn [id size] (resize! (id-of id) (select-keys (clj size) [:width :height])))
         :dropTokens (fn [id attrs] (let [l (tokens/expand-token-attrs attrs)] (st/emit! (dwsh/update-shapes [(id-of id)] (fn [s] (update s :applied-tokens #(apply dissoc % l)))))))
         :ignored (fn [id asked layout] ; the tokens and the values of the layout that Penpot has not put where they were asked; the last one of a place wins
                    (let [now (layer (id-of id)) has (:applied-tokens now) values (keywords (update-keys (or (clj layout) {}) asked/kebab)) same? (fn [a b] (or (= a b) (and (number? a) (number? b) (< (abs (- a b)) 0.02)))) want (reduce (fn [m [n attrs]] (reduce #(assoc %1 %2 n) m (tokens/expand-token-attrs (js->clj (if (array? attrs) attrs #js [attrs]))))) {} (map vec (js/Object.entries asked)))]
                      (clj->js (into (into [] (keep (fn [[k n]] (when (not= n (get has k)) (str (name k) " does not take the token " n)))) want)
                                     (keep (fn [[k v]] (let [is (get now k)] (when-not (if (and (map? v) (map? is)) (every? (fn [[q x]] (same? x (get is q))) v) (same? v is)) (str (name k) " is " (pr-str is) " and not " (pr-str v)))))) values))))
         :repointTokens (fn [renames] (token-names/repoint! (js->clj renames)))
         :tokensFrom (fn [lib]
                       (let [f (when lib (or (some (fn [[_ f]] (when (or (= lib (str (:id f))) (= lib (:name f))) f)) (:files (page/state))) (no "the file does not use the library " lib)))]
                         (st/emit! (dwtle/set-tokens-source (if f (:id f) (file-id))))))
         :layout (fn [id values] (layout! id (clj values)))
         :moveTrack (fn [id kind from to content?] (st/emit! (dwsl/reorder-layout-track [(id-of id)] (keyword kind) from to content?)))
         :reset (fn [ids keep] (reset-copies! ids keep))
         :layOut (fn [v] (p/let [id (the-page v) _ (goto! id)] (st/emit! (dwtp/propagate-workspace-tokens)) (p/do (page/settle!) (lay-out-page! id) (page/settle!))))
         :redraw (fn [ids] (redraw! (mapv id-of (js->clj ids))))
         :thinInside (fn [id] (thin-inside! (id-of id)))
         :placeTokens (fn [id] (select-keys (:applied-tokens (layer (id-of id))) seen/place-tokens))
         :givePlaceTokens (fn [id given] (when (seq given) (st/emit! (dwsh/update-shapes [(id-of id)] #(seen/with-place-tokens % given) {:ignore-touched true}))) nil)
         :placeCorners (fn [id] (seen/place-corners (:files (page/state)) (layer (id-of id))))
         :giveCorners (fn [id given] (when (seq given) (st/emit! (dwsh/update-shapes [(id-of id)] #(seen/with-corners % given)))) nil)
         :givenName (fn [id] (related/given-name (:files (page/state)) (layer (id-of id))))
         :givenSize (fn [id] (switching/given-size (id-of id)))
         :giveSize (fn [id given] (switching/give-size! (id-of id) given))
         :said (fn [id] (switching/said (id-of id)))
         :giveBack (fn [was id] (switching/give-back! was (id-of id)))
         :variantWith (fn [id values] (let [id (id-of id)] (library/lib-component-proxy me (:component-file (layer id)) (switching/variant-with id (js->clj values)))))
         :assignCells (fn [id] (assign-cells! (id-of id)))
         :followAgain (fn [id] (let [id (id-of id) objects (:objects (get-in (data-now) [:pages-index (page-with id)])) s (get objects id)
                                     to (or (fixes/follow-again (:files (page/state)) objects s) (no (:name s) " is not made as its component, or its component is not there: swap the whole copy"))]
                                 (st/emit! (dwsh/update-shapes (vec (keys to)) (fn [x] (assoc x :shape-ref (get to (:id x)))) {:ignore-touched true})) nil))
         :takePlaces take-places!
         :linked (fn [id e] (linked? id (js->clj e)))
         :renamePage (fn [id n] (st/emit! (dw/rename-page (uuid/uuid id) n)))
         :background (fn [id c] (when-not (re-matches #"#[0-9a-fA-F]{6}" (str c)) (no "background is a colour, #rrggbb")) (st/emit! (dw/change-canvas-color (uuid/uuid id) {:color c})))
         :movePage (fn [id i] (when-not (< -1 i (count (:pages (data-now)))) (no "index is the place of the page, from 0 to " (dec (count (:pages (data-now)))))) (st/emit! (dw/relocate-page (uuid/uuid id) i)))
         :removePage (fn [id] (p/let [id (uuid/uuid id) others (remove #{id} (:pages (data-now))) _ (when (empty? others) (no "a file keeps at least one page")) _ (when (= id (:page-id (page/state))) (goto! (first others)))]
                                (st/emit! (dw/delete-page id)) (page/settle!)))
         :duplicatePage (fn [id] (let [new (duplicate! (uuid/uuid id))] (p/let [_ (page/settle!)] (str new))))
         :pluginData (fn [id page comp kind space key value was]
                       (let [space (keyword kind space) fid (file-id) data (data-now)
                             saved (cond id (layer (uuid/uuid id)) page (get-in data [:pages-index (uuid/uuid page)]) comp (get-in data [:components (uuid/uuid comp)]) :else data)]
                         (when-not (or (undefined? was) (= (not-empty (get-in saved [:plugin-data space key])) (not-empty was)))
                           (no "`" key "` has another value than the one that was read: something changed it, so read it again"))
                         (st/emit! (cond id (dp/set-plugin-data fid :shape (uuid/uuid id) (page-with (uuid/uuid id)) space key value) page (dp/set-plugin-data fid :page (uuid/uuid page) space key value)
                                         comp (dp/set-plugin-data fid :component (uuid/uuid comp) space key value) :else (dp/set-plugin-data fid :file space key value)))
                         ;; Without its last key, Penpot keeps an empty space, that in JSON hides the one whose name is written the same there, as `my-plugin` and `myPlugin`
                         (when (and id (nil? value) (empty? (get-in (layer (uuid/uuid id)) [:plugin-data space])))
                           (st/emit! (dwsh/update-shapes [(uuid/uuid id)]
                                                         (fn [x] (let [kept (dissoc (:plugin-data x) space)] (if (seq kept) (assoc x :plugin-data kept) (dissoc x :plugin-data))))
                                                         {:page-id (page-with (uuid/uuid id)) :ignore-touched true})))))}))
