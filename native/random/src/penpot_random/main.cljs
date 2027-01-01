;; Asks the functions of Penpot with invented things and writes the questions and the answers. See ../../README.md.
(ns penpot-random.main
  (:require
   ["node:fs" :as fs]
   [app.common.transit :as t]
   [clojure.walk :as walk]
   [cuerdas.core :as str]
   [penpot-random.assets :as assets]
   [penpot-random.boolean :as boolean]
   [penpot-random.choose :as r]
   [penpot-random.geometry :as geometry]))

(def groups "{name [functions round]}" {"assets" [assets/functions assets/ask] "geometry" [geometry/functions geometry/ask] "boolean" [boolean/functions boolean/ask]})

(defn- shrink "Without the keys that begin with zz-, which leaves small maps of the type of the big ones." [v]
  (walk/postwalk (fn [v] (if (and (map? v) (not (record? v))) (reduce (fn [m k] (if (and (keyword? k) (str/starts-with? (name k) "zz-")) (dissoc m k) m)) v (keys v)) v)) v))

(defn- answer [functions f args]
  (try (t/encode-str (apply (get functions f) args))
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
