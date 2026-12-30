;; When the renderer of Penpot no longer works.
(ns penpot-cli.renderer)

(defn broken?
  "Whether an error is of the renderer, or comes from one of them. Penpot gives them the type `:wasm-error`, and what goes through an operation is inside another error."
  [e]
  (boolean (some #(= :wasm-error (:type (ex-data %))) (take-while some? (iterate ex-cause e)))))
