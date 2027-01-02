;; A save that was sent and that nobody saw there can still be on its way. It may not arrive once all was said to be as before, and what closes the way to it may
;; not take away what somebody else saves at the same moment.
(ns penpot-cli.late
  (:require
   [cuerdas.core :as str]
   [penpot-cli.files :as files]
   [penpot-cli.patience :as patience :refer [patient]]
   [penpot-cli.server :as server]
   [promesa.core :as p]))

(def ^:private tries 10)
(defn- again [] (patience/later (min 2000 patience/most)))

(defn- versions [id] (patient #(server/rpc "get-file-snapshots" {:file-id id})))

(defn- copy?
  "Whether Penpot made this version by itself before it put another one back. The other ones that it makes are of a save."
  [{:keys [created-by label]}]
  (and (= "system" (some-> created-by name)) (not (str/starts-with? (or label "") "internal/"))))

(defn- numbers [file] (p/let [row (patient #(files/row-of file))] (or row (throw (ex-info "the file is not there any more" {})))))

(defn- put-once!
  "Asks for it once. Resolves to the copy that Penpot made just before, or to nil when it did not put the version."
  [{:keys [id] :as file} version vern]
  (p/let [known (versions id)
          ;; what it says is of no use: the file is looked at after it
          _     (p/catch (server/rpc "restore-file-snapshot" {:file-id id :id version}) (fn [_] nil))
          row   (numbers file)]
    (when (not= vern (:vern row))
      (p/let [l (versions id)]
        (or (first (filter #(and (copy? %) (not-any? (fn [k] (= (:id k) (:id %))) known)) l))
            (throw (ex-info "its version of before is back, and the server does not say whether somebody had saved the file just before" {})))))))

(defn put!
  "Puts a version over the file, that had `revn`. Penpot first makes a copy of the file as it is then, whatever it has, and refuses only what is saved after that
  copy. So a save that came between our last look and its copy would be lost, and only the number of the copy says it: then the copy is put back.
  Resolves to how many saves came so, that are there again, or to nil when the server did not put it."
  [file version revn]
  (p/let [copy (put-once! file version (:vern file))]
    (when copy
      (if (<= (:revn copy) revn) 0
          (let [lost (fn [why] (throw (ex-info (str "somebody saved the file at the same moment, and " why ": what the first one did is in the version " (:id copy)) {})))]
            (p/loop [n 0]
              (p/let [row    (numbers file)
                      _      (when (= n tries) (lost "the server does not put it back"))
                      _      (when (not= (:revn row) (inc (:revn copy))) (lost "again after it"))
                      second (p/catch (put-once! file (:id copy) (:vern row)) (fn [e] (lost (ex-message e))))]
                (cond (nil? second) (p/let [_ (again)] (p/recur (inc n)))
                      (= (:revn second) (:revn row)) (- (:revn copy) revn)
                      ;; that one was before its own copy too, and is only in it
                      :else (lost (str "again after it, which is in the version " (:id second)))))))))))

(defn- version-of-now "A version of the file as it is now: a save may have come since it was read, and it is in the version, with its number." [id]
  (p/let [{made :id} (server/rpc "create-file-snapshot" {:file-id id :label "before penpot-cli closes the way to a save"})
          l (versions id)]
    (or (first (filter #(= made (:id %)) l)) (throw (ex-info "the server does not say the version that it made" {})))))

(defn close!
  "The server gives the file another `vern` when it puts a version back, and refuses every save that was made for the one of before. So a version of the file as it
  is now is put over itself, and what was on its way is there already, or refused. `before`: the {:version :revn} of before the write, the same file while nobody
  saved. `look` reads the file again. Resolves to how many saves came meanwhile."
  [file before look]
  (p/loop [n 0 file file]
    (let [own? (and (:version before) (= (:revn before) (:revn file))) id (:id file)]
      (p/let [{version :id at :revn} (if own? {:id (:version before) :revn (:revn before)} (version-of-now id))
              put (p/fnly (fn [_ _] (when-not own? (p/catch (server/rpc "delete-file-snapshot" {:file-id id :id version}) (fn [_] nil)))) (put! file version at))]
        (cond put (+ put (max 0 (- at (:revn file))))
              (= n tries) (throw (ex-info "its save may still be on its way, and the server does not close the way to it" {}))
              :else (p/let [_ (again) file (look)] (p/recur (inc n) file)))))))
