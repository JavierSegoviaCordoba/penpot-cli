;; How long the server is waited for, and what counts as an answer of it.
(ns penpot-cli.patience
  (:require
   [promesa.core :as p]))

(def most "How long an answer that does not come is asked for again, in ms." 60000)

(defn later [ms] (js/Promise. (fn [ok] (js/setTimeout ok ms))))

(defn answered? "Whether an error is what the server says. 502, 503 and 504 are of the door before it, when there is nobody behind." [e]
  (let [status (:status (ex-data e))] (and (some? status) (not (contains? #{502 503 504} status)))))

(defn patient
  "Asks again for a minute while the server does not answer. What it does say, also that it is an error, is not asked again."
  [f]
  (let [t (js/Date.now)]
    (p/loop [n 0]
      (p/let [r (p/catch (f) (fn [e] {::error e}))]
        (cond (not (::error r)) r
              (or (answered? (::error r)) (> (- (js/Date.now) t) most)) (throw (::error r))
              :else (p/let [_ (later (min 1000 most))] (p/recur (inc n))))))))
