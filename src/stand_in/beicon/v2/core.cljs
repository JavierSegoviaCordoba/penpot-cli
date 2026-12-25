;; Stand-in with promises for the two functions that style_dictionary.cljs uses.
(ns beicon.v2.core (:refer-clojure :exclude [map]) (:require [promesa.core :as p]))
(defn from [x] x)
(defn map [f x] (p/fmap f x))
