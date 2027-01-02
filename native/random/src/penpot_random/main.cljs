;; Asks the functions of Penpot with invented things and writes the questions and the answers. See ../../README.md.
(ns penpot-random.main
  (:require
   ["node:fs" :as fs]
   ["node:vm" :as vm]
   [app.common.transit :as t]
   [clojure.walk :as walk]
   [cuerdas.core :as str]
   [penpot-random.applied :as applied]
   [penpot-random.assets :as assets]
   [penpot-random.boolean :as boolean]
   [penpot-random.cells :as cells]
   [penpot-random.choose :as r]
   [penpot-random.geometry :as geometry]
   [penpot-random.layout :as layout]
   [penpot-random.lines :as lines]))

(def groups "{name [functions round]}" {"applied" [applied/functions applied/ask] "assets" [assets/functions assets/ask] "geometry" [geometry/functions geometry/ask] "boolean" [boolean/functions boolean/ask] "cells" [cells/functions cells/ask] "layout" [layout/functions layout/ask] "lines" [lines/functions lines/ask]})

(defn- shrink "Without the keys that begin with zz-, which leaves small maps of the type of the big ones." [v]
  (walk/postwalk (fn [v] (if (and (map? v) (not (record? v))) (reduce (fn [m k] (if (and (keyword? k) (str/starts-with? (name k) "zz-")) (dissoc m k) m)) v (keys v)) v)) v))

(defn- in-time "Penpot never ends with some layouts: after five seconds that is an error like the others." [f]
  (set! (.-penpotRandomAsked js/globalThis) f)
  (vm/runInThisContext "penpotRandomAsked()" #js {:timeout 5000}))

(defn- answer [functions f args]
  (try (t/encode-str (in-time #(apply (get functions f) args)))
       (catch :default e (str "threw " (str/replace (or (ex-message e) (str e)) #"\s+" " ")))))

(defn main []
  (let [[group seed rounds out] (drop 2 (.-argv js/process)) [functions ask] (get groups group) fd (fs/openSync out "w")]
    (r/seed! (js/parseInt seed))
    (dotimes [_ (js/parseInt rounds)]
      (doseq [[f args] (ask)]
        (let [grown (r/chance 50) asked (t/encode-str [f args grown])
              [_ args] (t/decode-str asked) args (if grown (shrink args) args)]
          (fs/writeSync fd (str asked "\n" (answer functions f args) "\n")))))
    (fs/closeSync fd)))
