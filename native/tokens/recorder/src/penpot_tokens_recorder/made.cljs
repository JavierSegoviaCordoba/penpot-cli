;; What the cases are made with: files with tokens, and their layers.
(ns penpot-tokens-recorder.made
  (:require
   [app.common.types.tokens-lib :as ctob]
   [app.common.types.tokens-status :as ctos]
   [penpot-oracle.small.base :as base]
   [penpot-oracle.world :as w]))

(defn lib-of "`sets`: [[name on? [[token type value]...]]...]" [sets]
  (let [sets  (mapv (fn [[name on? tokens]]
                      [on? (ctob/make-token-set :name name :tokens (into [] (map (fn [[name type value]] [name (ctob/make-token {:name name :type type :value value})])) tokens))]) sets)]
    {:tokens-lib    (reduce ctob/add-set (ctob/make-tokens-lib) (map second sets))
     :tokens-status (ctos/make-tokens-status {:active-theme-ids #{} :active-set-ids (into #{} (comp (filter first) (map (comp ctob/get-id second))) sets)})}))

(defn file-of "The file of a world, with these tokens." [world tokens]
  {:file (update (get-in world [:files :app]) :data merge (lib-of [["base" true tokens]]))})

(defn draw "Draws these layers one after the other." [world & specs] (reduce (fn [world spec] (w/draw world :app spec)) world specs))

(defn file "A file with these layers and tokens." [tokens & specs] (file-of (apply draw (w/world :app) specs) tokens))

(defn rect [label x applied & {:as more}]
  [:rect label (merge {:x x :y 0 :width 80 :height 60 :fills (base/fill "#cccccc") :applied-tokens applied} more)])

(defn sides [token] {:stroke-width-top token :stroke-width-right token :stroke-width-bottom token :stroke-width-left token})
