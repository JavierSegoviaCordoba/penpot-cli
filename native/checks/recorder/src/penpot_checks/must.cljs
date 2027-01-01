;; What a case that was made for something has to have in the answers of today. Without this, a case that breaks nothing would look right in both.
(ns penpot-checks.must
  (:require [clojure.string :as str]))

(defn wrong
  "Nil, or what is not as it must be. `:guard` and `:verify`: the kinds and the attributes that are said, all of them; `:says`: a part of what one fault says;
  `:finds`: an attribute that is said, among others; `:places` and `:moved`: how many."
  [{:keys [guard verify says finds places moved odd]} answers]
  (let [kinds (sort (map :kind (:guard answers))) faults (:faults (:verify answers)) attrs (sort (map :attr faults)) whats (map :what (concat (:guard answers) faults)) n (count (:places answers)) m (reduce + (map count (vals (:moved answers))))]
    (cond
      (and guard (not= (sort guard) kinds)) (str "guard " (pr-str kinds))
      (and verify (not= (sort verify) attrs)) (str "verify " (pr-str attrs) (pr-str whats))
      (and finds (not (some #{finds} attrs))) (str "verify does not say " finds " but " (pr-str attrs))
      (and says (not-any? #(str/includes? % says) whats)) (str "nobody says " says " but " (pr-str whats))
      (and places (not= places n)) (str "out of place " n)
      (and moved (not= moved m)) (str "moved " m)
      (and odd (not (:odd answers))) "nothing odd")))
