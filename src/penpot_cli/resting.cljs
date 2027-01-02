;; A file of a job that is done and waits for the others: some dozens of MB on disk are hundreds in memory, and a job can have a hundred files. It is as any other file,
;; but what it has inside, `:data`, is made again when somebody looks at it, and it is let go when nobody does.
(ns penpot-cli.resting)

(defonce ^:private last-used (volatile! nil)) ; the two last ones, how a file was and how it is, so that looking at each layer does not make it again

(deftype Resting [fields make ^:mutable ref]
  ILookup
  (-lookup [this k] (-lookup this k nil))
  (-lookup [_ k none]
    (if (not= :data k) (get fields k none)
        (let [data (or (some-> ^js ref .deref) (make))]
          (set! ref (js/WeakRef. data))
          (vswap! last-used (fn [l] (into [data] (comp (remove #(identical? data %)) (take 1)) l)))
          data)))
  IAssociative
  (-contains-key? [_ k] (or (= :data k) (contains? fields k)))
  (-assoc [_ k v] (if (= :data k) (assoc fields :data v) (Resting. (assoc fields k v) make ref))))

(defn resting "`file` with what it has inside made by `make` each time that it is needed." [file make] (Resting. (dissoc file :data) make (js/WeakRef. (:data file))))
(defn resting? [file] (instance? Resting file))
(defn whole "The file as plain data, to be written." [^Resting file] (if (resting? file) (assoc (.-fields file) :data (:data file)) file))
(defn forget! "Nobody looks at any of them any more." [] (vreset! last-used nil))
