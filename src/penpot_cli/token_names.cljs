;; A token that gets another name takes its uses with it, as the "remap" of the page: the layers that have it on and the tokens whose value names it.
(ns penpot-cli.token-names
  (:require
   [app.common.files.changes-builder :as pcb]
   [app.common.types.container :refer [shapes-seq]]
   [app.common.types.file :refer [object-containers-seq]]
   [app.common.types.token :as cto]
   [app.common.types.tokens-lib :as ctob]
   [app.main.data.changes :as dch]
   [app.main.data.helpers :as dh]
   [app.main.store :as st]))

(defn- layers-of "`changes` with the layers of a page or a component that have one of the tokens of `renames` on." [changes data renames container]
  (let [ids (into [] (comp (filter #(some (fn [n] (contains? renames n)) (vals (:applied-tokens %)))) (map :id)) (shapes-seq container))]
    (if (empty? ids)
      changes
      (pcb/concat-changes changes
                          (-> (pcb/empty-changes)
                              (pcb/with-container container)
                              (pcb/with-file-data data)
                              ;; a copy that only follows its component stays as one that follows it
                              (pcb/update-shapes ids (fn [s] (update s :applied-tokens update-vals #(get renames % %))) {:ignore-touched true}))))))

(defn- values-of "`changes` with the tokens of this file whose value names one of `renames`." [changes data renames]
  (let [lib (:tokens-lib data)]
    (reduce (fn [changes [set-id token]]
              (let [value (reduce (fn [v [from to]] (cto/update-token-value-references v from to)) (:value token) renames)]
                (if (= value (:value token))
                  changes
                  (pcb/set-token changes set-id (:id token) (assoc token :value value)))))
            changes
            (for [s (when lib (ctob/get-sets lib)) t (vals (ctob/get-tokens lib (ctob/get-id s)))] [(ctob/get-id s) t]))))

(defn repoint!
  "Every use in this file of the old names of `renames` says the new one. The tokens themselves are renamed apart."
  [renames]
  (let [data    (dh/lookup-file-data @st/state)
        changes (reduce #(layers-of %1 data renames %2) (-> (pcb/empty-changes) (pcb/with-library-data data)) (object-containers-seq data))]
    (st/emit! (dch/commit-changes (values-of changes data renames)))))
