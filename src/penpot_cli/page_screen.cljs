;; What the page of Penpot takes from a screen, answered without one. Nothing here changes what an event does to a file: it only
;; says "painted" where the page would wait for the canvas.
(ns penpot-cli.page-screen
  (:require
   [app.common.render-wasm.wasm :as rw]
   [app.main.data.workspace.thumbnails-wasm :as thumbnails]
   [app.render-wasm.api :as wasm.api]
   [potok.v2.core :as ptk]))

(def ^:private painting
  "Functions of the renderer that need the canvas; without one they stop the renderer."
  ["_set_view_end" "_set_view_start" "_set_view" "_render" "_render_sync"])

(defn replace!
  "`reload!` puts the shapes of the open page in the renderer again, if a page is open."
  [reload!]
  (set! wasm.api/request-render (fn [_] nil))
  ;; "The first paint is done", at once.
  (set! wasm.api/listen-tiles-render-complete-once! (fn [f] (f) nil))
  (set! (.-cljs$core$IFn$_invoke$arity$variadic ^js thumbnails/render-thumbnail) (fn [& _] (ptk/data-event ::no-thumbnail)))
  (let [module rw/internal-module]
    (doseq [f painting] (unchecked-set module f (fn [] 0)))
    ;; The editor of texts, the box where a person writes, does not exist without a screen: nobody has it open and it has nothing selected.
    (doseq [f (js/Object.keys module) :when (.startsWith f "_text_editor_")] (unchecked-set module f (fn [] false)))
    ;; `clean_modifiers` also cleans what is painted, so it stops without a canvas. The transforms are forgotten by `propagate_modifiers`
    ;; itself; only what `set_structure_modifiers` left has to go, and loading the shapes again does it.
    (let [set-structure (unchecked-get module "_set_structure_modifiers") dirty (volatile! false)]
      (unchecked-set module "_set_structure_modifiers" (fn [] (vreset! dirty true) (set-structure)))
      (unchecked-set module "_clean_modifiers" (fn [] (when @dirty (vreset! dirty false) (reload!)) 0)))))
