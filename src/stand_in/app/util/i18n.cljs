;; Stand-in: no translations here, the key is enough.
(ns app.util.i18n)
(defn tr [& args] (apply str (interpose " " args)))
