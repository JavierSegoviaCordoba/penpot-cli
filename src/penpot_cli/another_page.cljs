;; Duplicates a page as Penpot does, with the ids of its layers changed before anything is written: Penpot leaves the ones of the first page in both, and
;; then an id says two layers.
(ns penpot-cli.another-page
  (:require
   [app.main.data.changes :as dch]
   [app.main.data.workspace :as dw]
   [app.main.store :as st]
   [beicon.v2.core :as rx]
   [potok.v2.core :as ptk]
   [penpot-cli.opened :refer [no data-now]]
   [penpot-cli.page-ids :as page-ids]))

(defn- commit-of "What an event of the page would write, without writing it." [event]
  (let [found (atom nil)]
    (rx/subs! #(reset! found %) (fn [cause] (throw cause)) (->> (ptk/watch event @st/state nil) (rx/mapcat #(ptk/watch % @st/state nil)) (rx/filter dch/commit?)))
    (some-> @found deref)))

(defn duplicate! "The id of the new page." [id]
  (let [from (get-in (data-now) [:pages-index id]) {:keys [redo-changes] :as commit} (commit-of (dw/duplicate-page id))
        page (some #(when (= :add-page (:type %)) (:id %)) redo-changes)]
    (when-not page (no "the page was not duplicated"))
    (st/emit! (dch/commit-changes (assoc (select-keys commit [:undo-changes :origin])
                                         :redo-changes (mapv (fn [change] (cond-> change (= :add-page (:type change)) (update :page #(page-ids/with-new-ids from %)))) redo-changes))))
    page))
