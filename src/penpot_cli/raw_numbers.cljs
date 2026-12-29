;; The numbers written by hand in a design that has tokens for them: gaps, paddings, margins and corners. A copy has the ones of its component, so only what
;; is not a copy is looked at. An equal value does not say which token was meant, so a fix is only proposed.
(ns penpot-cli.raw-numbers
  (:require
   [app.common.files.helpers :as cfh]
   [app.common.uuid :as uuid]))

(def ^:private corners [:r1 :r2 :r3 :r4])
(def ^:private drawn #{:path :bool :svg-raw :group :circle})

(defn- gaps "The gaps that move something: a row has no gap between rows." [{:keys [layout layout-flex-dir layout-wrap-type]}]
  (cond (or (= :grid layout) (= :wrap layout-wrap-type)) [:row-gap :column-gap]
        (#{:row :row-reverse} layout-flex-dir) [:column-gap]
        :else [:row-gap]))

(defn- written
  "[property attribute number] of each number that a layer has and that shows: nothing of a layout that it does not have."
  [objects s]
  (let [parent (get objects (:parent-id s))]
    (filter (fn [[_ _ v]] (and (number? v) (pos? v)))
            (concat
             (when (:layout s) (concat (for [k (gaps s)] ["gap" k (get-in s [:layout-gap k])]) (for [k [:p1 :p2 :p3 :p4]] ["padding" k (get-in s [:layout-padding k])])))
             (when (:layout parent) (for [k [:m1 :m2 :m3 :m4]] ["margin" k (get-in s [:layout-item-margin k])]))
             (for [k corners] ["corners" k (get s k)])))))

(defn- family "The type of the tokens of an attribute." [attr] (if (some #{attr} corners) :border-radius :spacing))

(defn- by-value "{type {number names}} of the tokens." [tokens]
  (reduce (fn [m [n {:keys [type resolved-value]}]] (let [v (js/parseFloat resolved-value)] (if (js/isNaN v) m (update-in m [type v] (fnil conj (sorted-set)) n)))) {} tokens))

(defn without-token
  "One row for each number by hand of the page, with the tokens of its family that have that value. Nothing is said of a family that the design has no tokens of."
  [tokens {:keys [objects] :as page}]
  (let [known (by-value tokens)]
    (for [s (vals objects)
          :when (not (or (= uuid/zero (:id s)) (:shape-ref s) (:is-variant-container s) (drawn (:type s)) (some #(= :group (:type (get objects %))) (cfh/get-parent-ids objects (:id s)))))
          [property attr v] (written objects s)
          :let [values (get known (family attr))]
          :when (and values (not (get (:applied-tokens s) attr)))]
      {:rule :number :page page :shape s :of s :property property :attr attr :value v :tokens (vec (get values v))})))
