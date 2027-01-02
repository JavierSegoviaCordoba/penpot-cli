;; Penpot keeps the date at which a file took a library, and has no way to set it back. A file that an undo or a restore has put back after that date has the
;; changes of the library still to take, whatever the date says: the history of this computer knows it.
(ns penpot-cli.gone-back
  (:require
   [penpot-cli.history :as history]))

(defn- millis [date] (if (string? date) (js/Date.parse date) (inst-ms date)))

(defn since?
  "Whether one of `records` put the file back after `date`."
  [records file-id date]
  (let [id (str file-id)]
    (boolean (and date
                  (some (fn [{:keys [state undoes restored at files back]}]
                          (or (and (= "SAVED" state) (or undoes restored) (some #(= id (:id %)) files) (> (millis at) (millis date)))
                              ;; a write that had marked its libraries already, and went back after it
                              (and back (some #(and (= id (:id %)) (= "as before" (:state %))) files) (> (millis back) (millis date)))))
                        records)))))

(defn taken-at
  "When the file took the library, as far as what it has now says: the beginning of time when it was put back later."
  [file-id synced-at]
  (if (since? (history/records) file-id synced-at) (js/Date. 0) synced-at))
