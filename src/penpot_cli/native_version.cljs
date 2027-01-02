;; Whether the program in Rust is there and is the one that this one knows how to talk to, made for the same Penpot.
(ns penpot-cli.native-version
  (:require
   ["node:child_process" :as cp]
   ["node:fs" :as fs]
   ["node:path" :as path]
   [promesa.core :as p]))

(def protocol "The form of the jobs and of the answers that is known here." 1)

(defn- ours "The Penpot that this program is made for, or nil where it is not built whole, as in the tests." []
  (let [file (path/join (path/dirname (aget (.-argv js/process) 1)) "penpot.json")]
    (when (fs/existsSync file) (.-version ^js (js/JSON.parse (fs/readFileSync file "utf8"))))))

(defn- says "What the program answers to --version: {:protocol :penpot}, or {:why}." [program]
  (let [end (p/deferred)]
    (cp/execFile program #js ["--version"] #js {:timeout 20000 :windowsHide true}
                 (fn [error out _]
                   (p/resolve! end (if error {:why (str "it does not say its version: " (first (.split (ex-message error) "\n")))}
                                       (try (js->clj (js/JSON.parse out) :keywordize-keys true) (catch :default _ {:why "it does not say its version"}))))))
    end))

(defn other "What is wrong with the version that a program `says`, or nil." [{:keys [why] :as said} penpot]
  (cond why why
        (not= protocol (:protocol said)) (str "it is another build: it talks in the form " (pr-str (:protocol said)) " and here it is " protocol)
        (and penpot (not= penpot (:penpot said))) (str "it is for Penpot " (:penpot said) " and this program for " penpot)))

(defonce ^:private seen (atom {})) ; [path, when it was built] -> a promise
(defn wrong
  "Resolves to why the program cannot be used, in one line, or nil. It is asked once for each build."
  [program]
  (if-not (fs/existsSync program) (p/resolved "it is not there")
          (let [k [program (.-mtimeMs (fs/statSync program))]]
            (or (get @seen k)
                ;; no answer, as with a computer that is busy, is not its version: the next one asks again
                (let [end (p/fmap (fn [said] (when (:why said) (swap! seen dissoc k)) (other said (ours))) (says program))] (swap! seen assoc k end) end)))))
