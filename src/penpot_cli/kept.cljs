;; The tokens that the operations ask for must be there after the last one. Penpot takes the token of a size off when another operation lays its board
;; out again, or combines it in variants, and says nothing.
(ns penpot-cli.kept)

(def ^:private remakes "Operations that make again what is inside the layers they name." #{"reset" "switch" "swap" "replace" "follow-again" "detach" "remove"})
(def ^:private everywhere "Operations that can change the tokens of any layer." #{"token" "token-set" "theme" "tokens-from" "update-main" "remove-page"})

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
