;; "Update" of the page, for each library.
(ns penpot-cli.updating
  (:require
   [app.common.uuid :as uuid]
   [app.main.data.workspace.libraries :as dwl]
   [app.main.data.workspace.tokens.propagation :as dwtp]
   [promesa.core :as p]
   [penpot-cli.carrying :refer [carry! carry-align!]]
   [penpot-cli.following :refer [follow! in-their-place! thin-new!]]
   [penpot-cli.laying-out :refer [keep-own-places! lay-out-again!]]
   [penpot-cli.opened :refer [beat! done take! data-now file-id]]
   [penpot-cli.page :as page]))

(defn run-update! "\"Update\" of the page, for each library, and then the values of the tokens, as its button does. `keep`: see `carry!`; `follow`: see `follow!`." [{:keys [libraries keep follow]}]
  (p/loop [l libraries before (data-now) n (count (:commits @done))]
    (if-let [lib (first l)]
      (p/do (beat! "taking a library") (->> (page/event! (dwl/sync-file (file-id) (uuid/uuid lib))) (p/fmap take!)) (p/recur (next l) before n))
      (p/let [_ (in-their-place! before) followed (when follow (follow!)) _ (->> (page/event! (dwtp/propagate-workspace-tokens)) (p/fmap take!))]
            (p/let [asked (when (seq keep) (carry! before (into #{} (map {"text" :text "component" :swap "hidden" :hidden}) keep)))
                    lined (carry-align! before) _ (->> (page/end!) (p/fmap take!))
                    _     (lay-out-again! n true)
                    ;; a piece that was just put in its place has the size of its component on its own, and a frame of another size leaves its drawing as it was
                    more  (p/loop [left 3 got {}]
                            (p/let [now (when (and follow (pos? left)) (follow!))]
                              (if (empty? now) got
                                (p/do (->> (page/end!) (p/fmap take!)) (lay-out-again! n true) (p/recur (if (= now got) 0 (dec left)) (merge got now))))))
                    _     (keep-own-places! before #{}) _ (thin-new! before) _ (->> (page/end!) (p/fmap take!))]
              {:asked (merge-with into {} asked lined followed more) :carried (count asked) :followed (count followed)})))))
