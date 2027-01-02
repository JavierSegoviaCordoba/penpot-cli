;; The lines that the page of Penpot gives to invented booleans, with its renderer, for native/renderer/tests/page/booleans.transit: [[layers lines]].
;; The layers are the ones that native/random asks to `update-bool-shape`, whose files it reads. The boolean is the first one.
(ns penpot-tokens-recorder.booleans
  (:require
   ["node:fs" :as fs]
   [app.common.transit :as t]
   [app.render-wasm.api :as wasm.api]
   [penpot-cli.page :as page]
   [promesa.core :as p]))

(defn- asked [file]
  (->> (.split (fs/readFileSync file "utf8") "\n") (partition-all 2) (map first) (remove empty?) (map t/decode-str)
       (keep (fn [[function [layers] grown]] (when (and (= function "update-bool-shape") (not grown)) layers)))))

(defn record! [questions to]
  (p/do (page/start!)
        (fs/writeFileSync to (t/encode-str (mapv (fn [layers] [layers (wasm.api/calculate-bool (first layers) (into {} (map (juxt :id identity)) layers))]) (asked questions))))))
