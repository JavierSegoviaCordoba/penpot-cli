;; The value that Penpot gives to each token of a case: {"case": {"token.name": ["type", value]}} -> {"case": {"token.name": {"value", "unit", "errors", "warnings"}}}.
(ns penpot-tokens-recorder.values
  (:require
   ["node:fs" :as fs]
   [app.common.types.token :as cto]
   [app.common.types.tokens-lib :as ctob]
   [app.config :as cf]
   [app.main.data.style-dictionary :as sd]
   [beicon.v2.core :as rx]
   [cljs.reader]
   [promesa.core :as p]))

(defn read-json [file] (js/JSON.parse (fs/readFileSync file "utf8")))

(defn tokens-of "A map of tokens in the order of the case." [case]
  (into (array-map) (map (fn [[name [type value]]]
                           [name (assoc (ctob/make-token {:name name :type (keyword type) :value "0"})
                                        :value (js->clj value :keywordize-keys true))]))
        (js/Object.entries case)))

(defn plain "As JSON, with the keywords and the numbers that JSON does not have written as text." [x]
  (cond
    (keyword? x) (str x)
    (number? x) (if (js/Number.isFinite x) x (str "number " x))
    (map? x) (let [o #js {}] (doseq [[k v] x] (unchecked-set o (if (keyword? k) (name k) (str k)) (plain v))) o)
    (coll? x) (to-array (map plain x))
    :else x))

(defn- answer [{:keys [resolved-value unit errors warnings] :as token}]
  (let [o #js {}]
    (when (contains? token :resolved-value) (unchecked-set o "value" (plain resolved-value)))
    (when unit (unchecked-set o "unit" unit))
    (when (seq errors) (unchecked-set o "errors" (to-array (map #(str (:error/code %)) errors))))
    (when (seq warnings) (unchecked-set o "warnings" (to-array (map #(str (:warning/code %)) warnings))))
    o))

(defn resolve! [tokens] (p/create (fn [ok no] (rx/subs! ok no (sd/resolve-tokens tokens)))))

(defn record! [cases-file answers-file]
  (when (contains? cf/flags :tokenscript) (throw (ex-info "this Penpot works out the tokens with tokenscript, not with Style Dictionary" {})))
  (let [answers #js {}]
    (p/loop [l (js/Object.entries (read-json cases-file))]
      (if-let [[name case] (first l)]
        (p/let [got (->> (p/do (resolve! (tokens-of case))) (p/merr (fn [e] (p/resolved {::failed e}))))]
          (unchecked-set answers name
                         (if-let [e (::failed got)] #js {"failed" (ex-message e)}
                                 (let [o #js {}] (doseq [[k t] (sort-by key got)] (unchecked-set o k (answer t))) o)))
          (p/recur (next l)))
        (fs/writeFileSync answers-file (str "{\n" (.join (.map (js/Object.entries answers) (fn [[k v]] (str (js/JSON.stringify k) ": " (js/JSON.stringify v)))) ",\n") "\n}\n"))))))
