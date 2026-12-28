;; The tokens that the operations ask for must be there after the last one. Penpot takes the token of a size off when another operation lays its board
;; out again, or combines it in variants, and says nothing.
(ns penpot-cli.kept)

(def ^:private remakes "Operations that make again what is inside the layers they name." #{"reset" "switch" "swap" "replace" "follow-again" "detach" "remove"})
(def ^:private everywhere "Operations that can change the tokens of any layer." #{"token" "token-set" "theme" "tokens-from" "repoint-tokens" "rename-tokens" "update-main" "remove-page"})

(defn after
  "{[layer attribute] token} still asked after the operation `e`, given the ones `asked` before it. `named` are the layers that it names, `inside?` says if a layer is in
  one of them, `tokens-of` gives the tokens that a layer has now, and `given` the ones that `e` asks for, as {attribute token}."
  [asked {:keys [op]} {:keys [named inside? tokens-of given]}]
  (let [is?    (fn [[[id attr] token]] (= token (get (tokens-of id) attr)))
        chosen (fn [[[id _] _]] (or (everywhere op) (contains? named id) (and (remakes op) (inside? id))))]
    (into (into {} (filter #(or (is? %) (not (chosen %)))) asked)
          (for [id (when (seq given) named) [attr token] given :when (is? [[id attr] token])] [[id attr] token]))))

(defn lost "[[layer attribute] token] that are not there anymore, of the layers that are." [asked tokens-of]
  (into [] (remove (fn [[[id attr] token]] (let [now (tokens-of id)] (or (nil? now) (= token (get now attr)))))) asked))

;; What Penpot lays out again changes in its last decimals (48.000006 is 48), and for that it takes the token of the size off.
(defn slipped
  "{id {attribute token}} of the sizes that are as they were and that lost their token in the operation `op`, in layers that it does not name.
  `ids` are the layers that it changed; `was` and `now` give the layer of an id, before and after."
  [op named ids was now]
  (if (or (remakes op) (everywhere op)) {}
      (into {} (keep (fn [id]
                       (let [a (was id) b (now id)
                             lost (when (and a b (not (contains? named id)))
                                    (filter (fn [k] (and (get-in a [:applied-tokens k]) (not (get-in b [:applied-tokens k]))
                                                         (< (abs (- (get-in a [:selrect k]) (get-in b [:selrect k]))) 0.02)))
                                            [:width :height]))]
                         (when (seq lost) [id (select-keys (:applied-tokens a) lost)]))))
            ids)))
