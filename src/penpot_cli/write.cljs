;; The one door to write: guard, version, history, write, read back, and everything back to how it was if anything is not as it must be.
;; Every command ends in: SAVED (read back and equal), NOTHING TO CHANGE, NOTHING WRITTEN, ROLLED BACK (all as before), ROLLBACK FAILED or, when it fails with
;; something sent and without a last word, NOT KNOWN (turn.cljs).
;; What each write changes is on disk before it is sent (history.cljs), so a write that is cut in the middle goes back at the next start.
(ns penpot-cli.write
  (:require
   ["node:fs" :as fs]
   [app.common.files.changes :as ch]
   [app.common.transit :as t]
   [app.common.uuid :as uuid]
   [cuerdas.core :as str]
   [penpot-cli.files :as files]
   [penpot-cli.guard :as guard]
   [penpot-cli.history :as history]
   [penpot-cli.late :as late]
   [penpot-cli.log :as log]
   [penpot-cli.parts :as parts]
   [penpot-cli.patience :as patience :refer [answered? later patient]]
   [penpot-cli.resting :as resting]
   [penpot-cli.server :as server]
   [penpot-cli.together :as together]
   [penpot-cli.turn :as turn]
   [penpot-cli.work :as work]
   [promesa.core :as p]))

(declare mb part-mb)
(defn- hears? "Whether the server still says who has a file open. After a save too big for it, it does not: it is given most of a minute.
  With an access token alone nobody can be seen, before a save or after it, and that is not a server that does not hear." [id tries]
  (if-not (server/session?) (p/resolved true)
    (->> (files/present id tries) (p/fmap (fn [_] true)) (p/merr (fn [_] (p/resolved false))))))

(defonce ^:private saving (atom (p/resolved nil)))

(defn- save!
  "The only way changes go to the server: one save at a time in the whole program, and the next one waits until the server has shown that it still hears.
  Resolves to {:answer :error :hears}."
  [id body & [tries]]
  (let [run (->> @saving
                 (p/fmap (fn [_] (let [t (log/now)] (->> (server/post "update-file" body) (p/fmap (fn [r] {:answer r})) (p/merr (fn [e] (p/resolved {:error e}))) (p/fmap #(assoc % :saved (log/secs t)))))))
                 (p/mcat identity)
                 (p/mcat (fn [r] (let [t (log/now)] (p/fmap (fn [ok] (when-not ok (log/log! "the server does not hear" id)) (assoc r :hears ok :heard (log/secs t))) (hears? id (or tries (if (> (mb body) part-mb) 120 20))))))))]
    (reset! saving (p/catch run (fn [_] nil)))
    run))

(defn- body-of [{:keys [id revn vern]} changes] (t/encode-str {:id id :session-id files/my-session :revn revn :vern vern :changes changes}))

(defn- mb "Of a text that is sent." [body] (/ (js/Buffer.byteLength body) 1e6))

(defonce versioned (atom {}))

;; Only for the proofs: PENPOT_CLI_TEST=what:n,what:n breaks the n-th file of a write. die-before-write, die-while-write (work/sent, not answered), die-after-write,
;; die-while-return, lose-answer, refuse (the server gets a change it cannot take), wait-after-write (until there is a file `go`).
(def ^:private tests (into #{} (.split (or (.. js/process -env -PENPOT_CLI_TEST) "") ",")))

(defn- test? [what n] (contains? tests (str (name what) ":" n)))

(defn- test-hook! [what n] (when (test? what n) (js/process.exit 9)))

(defn stop! [state text & [more]] (throw (ex-info text (merge {:state state} more))))

(defn nothing! [& xs] (stop! "NOTHING WRITTEN" (apply str xs)))

(defn- row-after
  "The file as the list of its project has it, after a message that ended in `error`. Without an answer the server may be saving it still: it is looked at until it
  is saved or a minute goes by, and only then it was not taken."
  [file revn error]
  (let [t (js/Date.now)]
    (p/loop [n 0]
      (p/let [row (p/catch (patient #(files/row-of file)) (fn [_] nil))]
        (if (or (nil? row) (not= revn (:revn row)) (answered? error) (> (- (js/Date.now) t) patience/most)) row
            (p/let [_ (later (min 2000 patience/most))] (p/recur (inc n))))))))

(defn- unlike
  "Layers that are not equal in two states of a page: order, parents and every attribute."
  [a b]
  (into []
        (keep (fn [id]
                (let [x (get a id) y (get b id)
                      odd (when (and x y (not= x y)) (into [] (remove #(history/as-saved? (get x %) (get y %))) (into (set (keys x)) (keys y))))]
                  (cond (nil? y) [id (:name x) :missing] (nil? x) [id (:name y) :extra] (seq odd) [id (:name x) odd]))))
        (into (set (keys a)) (keys b))))

(defn- differences
  "What two states of a file have different, whole: pages, layers, components, colours, typographies and tokens."
  [a b]
  (let [but #(dissoc % :modified-at) pages (into (set (keys (:pages-index a))) (keys (:pages-index b)))]
    (-> []
        (into (mapcat (fn [p] (unlike (get-in a [:pages-index p :objects]) (get-in b [:pages-index p :objects])))) pages)
        (into (keep (fn [p] (when-not (history/same? (dissoc (get-in a [:pages-index p]) :objects) (dissoc (get-in b [:pages-index p]) :objects)) [p (get-in a [:pages-index p :name]) :page]))) pages)
        (into (when (not= (:pages a) (:pages b)) [[nil "file" :order-of-pages]]))
        (into (mapcat (fn [k] (keep (fn [id] (when-not (history/same? (but (get-in a [k id])) (but (get-in b [k id]))) [id (:name (or (get-in a [k id]) (get-in b [k id]))) k])) (into (set (keys (k a))) (keys (k b)))))) [:components :colors :typographies])
        (into (keep (fn [k] (when-not (history/same? (k a) (k b)) [nil "file" k]))) [:tokens-lib :tokens-status :tokens-source]))))

(defn- read-whole "The file as the server has it now." [id] (->> (patient #(server/rpc "get-file" {:id id})) (p/fmap files/plain)))

(defn- read-back
  "What the server has against what was sent, `data`, a function, where `delta` changed something: only the pages, when nothing else did. Both are made at the same time."
  [id data delta]
  (if (and (= [:pages] (keys (dissoc delta :components))) (every? nil? (map :page (vals (:pages delta)))) (empty? (:components delta)))
    (let [pages (mapv (fn [page] [page (patient #(server/rpc "get-page" {:file-id id :page-id page}))]) (keys (:pages delta))) data (data)]
      (p/fmap #(into [] (mapcat identity) %)
              (p/all (mapv (fn [[page there]] (p/fmap (fn [{:keys [objects]}] (unlike (get-in data [:pages-index page :objects]) (into {} objects))) there)) pages))))
    (let [there (read-whole id) data (data)] (p/fmap #(differences data (:data %)) there))))

(defn- few [bad] (apply str (interpose ", " (map (fn [[_ n k]] (str n " " (pr-str k))) (take 5 bad)))))

(defn undated "The data without when each colour and typography changed the last time: the server writes its own time." [data]
  (reduce (fn [data k] (cond-> data (get data k) (update k update-vals #(dissoc % :modified-at)))) data [:colors :typographies]))

(defn- there-already?
  "Whether changes that say how something ends, as the order of the pages or a colour, leave the file as it is. `as-it-was?`: how two states are compared."
  [as-it-was? now' changes]
  (and (seq changes) (not-any? #(= :mod-obj (:type %)) changes) (as-it-was? (undated now') (undated (ch/process-changes now' (vec changes) false)))))

(defn to-put-back
  "What an undo sends: everything that is not exactly as it was, also what is only a last decimal away. Marks of date alone do not count."
  [now' changes]
  (let [left (remove (fn [{:keys [type id] :as c}] (and (= :mod-component type) (= (dissoc (get-in now' [:components id]) :modified-at) (dissoc c :type :modified-at)))) changes)]
    (if (there-already? history/exact? now' left) [] left)))

(defn open-changes
  "What of it is still not there once it was sent, but for the last decimals: whether it went back."
  [now' changes]
  (let [left (remove (fn [{:keys [type id operations] :as c}]
                       (case type
                         :mod-obj (let [s (some (fn [p] (get-in p [:objects id])) (vals (:pages-index now')))] (every? #(or (= :position-data (:attr %)) (history/same? (:val %) (get s (:attr %)))) operations))
                         :mod-component (history/same? (dissoc (get-in now' [:components id]) :modified-at) (dissoc c :type :modified-at))
                         false))
                     changes)]
    (if (there-already? (comp history/nothing? history/delta) now' left) [] left)))

(defn- number-of [name default] (let [n (js/parseFloat (unchecked-get (.-env js/process) name))] (if (pos? n) n default)))

(def part-mb
  "Where a save is cut, and never a reason to refuse one: what cannot be cut goes whole, as the page sends it. Penpot takes a body of 350 MiB, but it sends every
  save through its Valkey to each page that has the file open, and Valkey cuts off at once a listener with more than 32 MB waiting (its default, that Penpot does
  not change): this is that with a margin. Its other limit, 8 MB, only counts when they wait for 60 s in a row. PENPOT_CLI_MB changes it."
  (number-of "PENPOT_CLI_MB" 24))

(defn- give-parts [f changes]
  (if (<= (mb (body-of f changes)) part-mb) [changes] (parts/split (:data f) (ch/process-changes (:data f) (vec changes) false) changes (* part-mb 0.95e6))))

(defn- look "How the file is now, and what of the write of `delta` is left to put back in it." [id delta]
  (p/let [f (read-whole id) {:keys [changes conflicts]} (history/back (:data f) delta) todo (vec (to-put-back (:data f) changes))]
    {:f f :revn (:revn f) :todo todo :conflicts conflicts :nothing? (and (empty? todo) (empty? conflicts))}))

(defn- send-back! "Sends what is left. Resolves to how many messages the server took, and the error of the next one." [{:keys [f todo]}]
  (p/loop [l (map-indexed (fn [i l] (body-of (update f :revn + i) l)) (give-parts f todo)) taken 0]
    (if (empty? l) {:taken taken} (p/let [r (save! (:id f) (first l) 3)] (if (:error r) {:taken taken :error (:error r)} (p/recur (next l) (inc taken)))))))

(defn- finish-back!
  "What is left goes back layer by layer and, if the server does not take it, with the version of before. `alone`: every save since that version was ours."
  [{:keys [id version]} delta now alone]
  (if (seq (:conflicts now))
    {:why (str "somebody changed the same after us: " (apply str (interpose "; " (map #(str (:name %) ", " (:what %)) (take 3 (:conflicts now))))))}
    (p/let [{:keys [taken error]} (send-back! now)
            open   (fn [] (p/let [{:keys [f todo] :as l} (look id delta)] (assoc l :left (open-changes (:data f) todo))))
            there? (fn [{:keys [left conflicts]}] (and (empty? left) (empty? conflicts)))
            after  (open)
            alone  (and alone (= (:revn after) (+ (:revn now) taken)))
            whole  (and version (not (there? after)))
            put    (when (and whole alone) (late/put! (:f after) version (:revn after)))
            end    (if put (open) after)
            others (or (> (:revn after) (+ (:revn now) taken)) (boolean (some-> put pos?)))]
      (if (there? end) {:ok true :others others}
          {:why (str (+ (count (:left end)) (count (:conflicts end))) " changes could not go back" (when error (str ": " (ex-message error)))
                     (when (and whole (or others (not alone))) "; there are saves after it that may be of somebody else, so its version of before was not put over them"))}))))

(defn- give-back!
  "Puts one file as it was before the write of `delta`. What somebody else changed after, in other places, stays.
  {:name :ok :was (nothing had been written) :others (it has saves that are not ours) :why}. What went in parts goes back with its version, one small message, whole on
  the server, and so does what the server does not take back. The version of before also takes away what came after it, so it is only for when every save since then
  is ours, one for each message of ours that is there. With one more, or one that nobody can say whose it is, it stays as it is and that is said.
  `answer`: what the server said of its save, \"taken\" or \"refused\". Without it, it may still be on its way, and that way is closed first."
  [{:keys [id name version revn n answer state] :as entry} delta & [lists]]
  (p/let [_      (test-hook! :die-while-return n)
          ours   (fn [{:keys [f]}] (if lists (count (take-while #(history/there? (:data f) delta %) lists)) 1)) ; one message is there whole, or there is nothing to put back
          answer (if (= "saved" state) "taken" answer) ; it was read back, whatever the server said
          first' (look id delta)
          sent   (ours first')
          alone  (= (:revn first') (+ revn sent))
          parted (and lists version alone (seq (:todo first')) (empty? (:conflicts first')))
          _      (when parted (log/log! "back with its version" name))
          put    (when parted (late/put! (:f first') version (:revn first')))
          now    (if parted (look id delta) first')
          saved  (or put 0)
          [sent alone] (if (pos? saved) [(ours now) false] [sent alone])
          over   (or answer put (and (not lists) (not (:nothing? now))))
          closed (if over 0 (late/close! (:f now) entry #(read-whole id)))
          now    (if over now (look id delta))
          [sent alone] (if over [sent alone] [(max sent (ours now)) false])
          came   (+ (max 0 (- (:revn first') revn)) saved closed)
          others (cond (= "taken" answer) (> came (if lists (count lists) 1)) (and (:nothing? now) (not lists)) (pos? came) :else (> came sent))]
    (swap! files/in-memory dissoc id)
    (if (:nothing? now)
      {:name name :ok true :others others :was (not (or (= "taken" answer) (and lists (pos? sent))))}
      (p/let [end (finish-back! entry delta now alone)]
        (merge {:name name} (if (:ok end) {:ok true :others (or others (:others end))} {:ok false :version version :why (:why end)}))))))

(defonce ^:private live (atom {})) ;; the writes that go on now in this program: id -> clock

(defn- live! [id] (history/beat! id) (swap! live assoc id (js/setInterval #(history/beat! id) 3000)))

(defn- ended! [id] (some-> (get @live id) js/clearInterval) (swap! live dissoc id) (history/quiet! id))

(defn- return!
  "All the files of a record that were touched go back, last one first. Resolves to the record, with its last word."
  [record why]
  (p/let [out (p/loop [l (reverse (filter #(contains? #{"sent" "saved"} (:state %)) (:files record))) out []]
                (if-let [{:keys [n] :as e} (first l)]
                  (p/let [r (p/catch (give-back! (assoc e :id (uuid/uuid (:id e)) :version (some-> (:version e) uuid/uuid)) (history/read-delta (:id record) n) (history/read-parts (:id record) n))
                              (fn [e'] {:name (:name e) :ok false :version (:version e) :why (ex-message e')}))]
                    (p/recur (rest l) (conj out (assoc r :n n))))
                  out))]
    (let [ok? (every? :ok out) by-n (into {} (map (juxt :n identity)) out) names (fn [l] (str/join ", " (map :name l))) bad (remove :ok out)
          others (filter :others out) before (remove :others out)]
      (ended! (:id record))
      (history/put-record!
       (-> record
           (assoc :state (cond (not ok?) "ROLLBACK FAILED" (every? :was out) "NOTHING WRITTEN" :else "ROLLED BACK")
                  :why (if ok?
                         (str why
                              (when (seq others) (str ". Without anything of this write, and with what somebody else saved meanwhile: " (names others)))
                              (when (and (seq before) (some (complement :was) out)) (str ". As it was before: " (names before))))
                         (str why ". Could not put back: " (str/join "; " (map #(str (:name %) " (" (:why %) "), version " (:version %)) bad)) ". `penpot-cli undo " (:id record) "` puts back what is left")))
           (cond-> (:marked record) (assoc :back (.toISOString (js/Date.)))) ; Penpot has no way to take a mark back
           (update :files (partial mapv (fn [e] (if-let [r (by-n (:n e))] (assoc e :state (if (:ok r) "as before" "not back")) e)))))))))

(defn- end-with! [{:keys [state why id]}] (stop! state why {:job id}))

(defn- final
  "What is sent: only how each layer ends. The work says the same layer many times, and Penpot gives all of it to every page that has the file open."
  [file data redo delta]
  (let [changes (vec (history/forward (:data file) delta))
        short?  (history/exact? (ch/process-changes (:data file) changes false) data)]
    (log/log! "save" (:name file) (count redo) "changes," (if short? (str (count changes) " are enough") "all are sent") (when log/debug? (str (.toFixed (mb (t/encode-str redo)) 2) " -> " (.toFixed (mb (t/encode-str changes)) 2) " MB")))
    (when-not short? (log/log! "not equal:" (pr-str (take 12 (let [d (history/delta data (ch/process-changes (:data file) changes false))]
                                                              (concat (keys d) (for [[_ p] (:pages d) [id [a b]] (:objects p) :let [ks (filterv #(not= (get a %) (get b %)) (disj (into (set (keys a)) (keys b)) :modified-at))] :when (seq ks)] [(:name a) (:name b) ks])))))))
    (if short? changes redo)))

(defn- send-all!
  "The messages of one file, one after another. Before each one but the first, nobody may have the file open. Without an answer the server is asked what it
  has; nothing is sent twice. Resolves to {:hears :others :answer} or {:stop why :answer}. `:answer`: what it said, \"taken\" or \"refused\", or nil when something may still be on its way. After an error,
  the save that is seen there may be of somebody else."
  [file n bodies mark!]
  (let [total (count bodies) say (fn [i text] (cond->> text (> total 1) (str "part " (inc i) " of " total ": ")))]
    (p/loop [i 0 others nil hears true sizes [] answer "taken"]
      (if (= i total)
        {:hears hears :others (seq others) :sizes sizes :answer answer}
        (p/let [why   (when (pos? i) (if-not hears "after the part before, the server does not say who has a file open any more"
                                             (->> (files/check-free! file) (p/fmap (fn [_] nil)) (p/merr (fn [e] (p/resolved (ex-message e)))))))
                k     (str n "." (inc i)) _ (test-hook! :die-before-part k) t (log/now)
                sent  (when-not why
                        (let [r (save! (:id file) (if (test? :refuse-part k) (body-of (update file :revn + i) [{:type :mod-page :id "no"}]) (nth bodies i)))]
                          (when (or (test? :die-while-write n) (test? :die-while-part k)) (js/setTimeout #(js/process.exit 9) 15))
                          r))
                sent  (if (and (:answer sent) (or (test? :lose-answer n) (test? :lose-part k))) (-> (dissoc sent :answer) (assoc :error (ex-info "the answer was lost" {}))) sent)
                _     (test-hook! :die-after-part k)
                _     (when (test? :wait-after-part k) (p/loop [t 0] (when-not (or (> t 300) (fs/existsSync "go")) (p/let [_ (later 100)] (p/recur (inc t))))))
                row   (when (:error sent) (row-after file (+ i (:revn file)) (:error sent)))
                answer (cond (or why (nil? (:error sent))) answer (answered? (:error sent)) (when answer "refused"))]
          (cond why {:stop (say i why) :answer (when answer "refused")}
                (and (:error sent) (nil? row)) {:stop (say i "the server does not answer")}
                (and (:error sent) (= (:revn row) (+ i (:revn file)))) {:stop (say i (let [m (ex-message (:error sent))] (str "the server did not take it: " (subs m 0 (min 300 (count m)))))) :answer answer}
                :else (p/do (when (> total 1) (mark! {:part (str (inc i) " of " total)}))
                            (p/recur (inc i) (into (vec others) (remove #(= files/my-session (:session-id %))) (:lagged (:answer sent))) (:hears sent)
                                     (conj sizes {:mb (mb (nth bodies i)) :seconds (:saved sent) :hears (:heard sent)}) answer))))))))

(defn- data-of "What a file of the write will have inside: what is given, or what the job has at rest." [{:keys [data now]}] (or data (:data now)))

(defn- write-one!
  "One file: version, write, read back. Resolves to {:revn ...} or to {:failed why}."
  [{:keys [file now redo delta what n bodies mb whole] :as job} mark!]
  (p/let [id    (:id file)
          snap  (server/rpc "create-file-snapshot" {:file-id id :label (str "before penpot-cli " (when what (str what " ")) (subs (.toISOString (js/Date.)) 0 16))})
          _     (mark! {:state "sent" :version (str (:id snap))})
          _     (test-hook! :die-before-write n)
          sent  (send-all! file n (cond-> bodies (test? :refuse n) (assoc 0 (body-of file (conj redo {:type :mod-page :id "no"})))) mark!)
          _     (test-hook! :die-after-write n)
          _     (when (:answer sent) (mark! (select-keys sent [:answer])))
          _     (when (test? :wait-after-write n) (p/loop [k 0] (when-not (or (> k 300) (fs/existsSync "go")) (p/let [_ (later 100)] (p/recur (inc k))))))
          t     (log/now)
          ;; Without an answer the server is asked what it has; nothing is sent twice.
          row   (p/catch (patient #(files/row-of file)) (fn [_] nil))]
    (cond
      (nil? row) {:failed "the server does not answer"}
      (:stop sent) {:failed (:stop sent)}
      :else
      (p/let [others (or (seq (:others sent)) (> (:revn row) (+ (:revn file) (count bodies))))
              ;; What cannot be read is never taken for saved, whoever else saved.
              bad    (p/catch (if others (p/fmap #(together/missing delta (:data %)) (read-whole id)) (read-back id #(data-of job) delta)) (fn [e] [[nil (ex-message e) :unread]]))]
        (log/log! "read back" (:name file) (log/secs t) (pr-str (take 5 bad)))
        (if (seq bad)
          {:failed (str (count bad) " layers are not on the server as they were sent (" (few bad) ")")}
          (do (if (or others (resting/resting? now) (some #(str/includes? % "mtype") bodies)) (swap! files/in-memory dissoc id) ; the server gives its own id to a picture that comes from another file: it is read again
                  (swap! files/in-memory assoc id (assoc file :data (data-of job) :revn (:revn row) :vern (:vern row))))
              {:now (:revn row) :read-back (log/secs t) :mb mb :parts (:sizes sent) :hears (:hears sent) :note (not-empty (str/join "; " (remove nil? [(when whole (str "it could not be cut (" whole ") and went whole, as the page sends it"))
                                                                (when others "somebody else saved the same file at the same time; both changes are there")])))}))))))

(defn finish-history!
  "Writes that did not end (the program was killed, or the PC): their files go back to how they were. Says what it did, or nil."
  []
  (p/loop [l (filterv #(and (= "WRITING" (:state %)) (not (history/alive? (:id %)))) (history/records)) out []]
    (if-let [r (first l)]
      (p/let [r' (return! r "the program was stopped while it wrote")] (p/recur (rest l) (conj out r')))
      (when (seq out) (str "a write of before was cut in the middle: " (apply str (interpose "; " (map #(str (:id %) " " (:state %) ", " (:why %)) out))))))))

(defn- in-parts
  "The messages of a file: one, or as many as the limit asks for. {:bodies :mb :lists (the layers of each part) :whole (why it could not be cut)}"
  [{:keys [file data redo delta] :as job} libs]
  (let [changes (final file data redo delta) body (body-of file changes) say #(str (.toFixed % 1) " MB")]
    (if (<= (mb body) part-mb)
      (assoc job :bodies [body] :mb (mb body))
      (let [t      (log/now)
            cut    (parts/split (:data file) data changes (* part-mb 0.95e6))
            bodies (vec (map-indexed (fn [i l] (body-of (update file :revn + i) l)) cut))
            seen   (parts/check file data cut libs)
            whole  (or (first (:bad seen)) (when-not (history/exact? (:data seen) data) "together the parts do not give the same file") (when (test? :no-cut 1) "asked by a proof"))]
        (log/log! "parts" (:name file) (say (mb body)) (count cut) (pr-str (mapv say (map mb bodies))) (pr-str (:bad seen)) (log/secs t) "s")
        ;; what cannot be cut goes in one message, as the page would send it
        (if whole
          (assoc job :bodies [body] :mb (mb body) :whole whole)
          (assoc job :bodies bodies :mb (reduce + (map mb bodies)) :lists (mapv (fn [l] (into #{} (keep (fn [c] (when (and (:page-id c) (:id c)) [(:page-id c) (:id c)]))) l)) cut)))))))

(defn- now-of [{:keys [file data now]}] (if data (assoc file :data data) now))

(defn- with-libs
  "`mine`, the files as they would be, and every library that the ones of `jobs` use, as the server has them."
  [jobs mine]
  (p/loop [l (map (comp mine :id :file) jobs) libs mine]
    (if-let [f (first l)] (p/let [more (work/libs-of f {:now mine})] (p/recur (next l) (merge more libs))) libs)))

(defn- guarded
  "What the guard finds in a file. In a job each page process has looked at its steps already; this is the last look, at the whole of it, and the only one for a write that
  comes from elsewhere (an undo)."
  [{:keys [file data asked]} libs was]
  (mapv #(assoc % :file (:name file)) (guard/problems file (assoc file :data data) libs asked was)))

(defn- stilled "What only moved by rounding stays as it was. An undo has the values of before to the last decimal already." [{:keys [file redo exact] :as job}]
  (let [data (data-of job) back (when (and (seq redo) (not exact)) (history/still (:data file) data))]
    (cond-> (assoc job :data data) (seq back) (assoc :data (ch/process-changes data back false) :redo (into (vec redo) back)))))

(defn- ready "A file with what the guard finds in it and, if it has something to send, its messages." [{:keys [file data redo exact] :as job} libs was]
  (let [problems (guarded job libs was) delta (when (seq redo) (history/delta (:data file) data))
        nothing? (or (empty? redo) (if exact (history/exact? (:data file) data) (history/nothing? delta)))]
    (cond-> (assoc job :problems problems) nothing? (assoc :nothing true) (not nothing?) (-> (assoc :delta delta) (in-parts libs)))))

(defn ahead
  "A file of a job made ready before the others are done: {:of its changes, :libs the ids of the ones that it uses, :job}. It is of use if it is not changed after, nor any of them."
  [{:keys [file redo] :as job}]
  (p/let [id (:id file) job (stilled job) libs (with-libs [job] {id (now-of job)})]
    {:of redo :libs (disj (into #{} (keys libs)) id) :job (ready job libs {id (:data file)})}))

(defn- prepared
  "What a write would send, looked at by the guard and counted: {:jobs :problems}."
  [jobs allow]
  (p/let [id-of  (comp :id :file) ids (into #{} (map id-of) jobs)
          early? (fn [{:keys [ahead redo]}] (boolean (and ahead (identical? redo (:of ahead)) (not-any? ids (:libs ahead)))))
          early  (into [] (comp (filter early?) (map #(merge % (:job (:ahead %))))) jobs)
          late   (into [] (comp (remove early?) (map stilled)) jobs)
          libs   (with-libs late (into {} (map (juxt id-of now-of)) (into late early)))
          was    (into {} (comp (filter #(contains? libs (id-of %))) (map (juxt id-of (comp :data :file)))) (if (seq late) (into late early) []))
          done   (into {} (map (juxt id-of identity)) (into early (map #(ready % libs was)) late))
          all    (mapv (comp done id-of) jobs)]
    {:jobs     (vec (map-indexed (fn [i job] (assoc job :n (inc i))) (remove :nothing all)))
     :problems (into [] (comp (mapcat :problems) (remove #(guard/allowed? allow %)) (map #(dissoc % :in))) all)}))

(defn- write-each!
  "The files one after the other, and the end of the write: the answer of the command, or an error with its last word."
  [jobs id state after]
  (let [t (log/now) mark (fn [n m] (swap! state update-in [:files (dec n)] merge m) (history/put-record! @state))]
    (p/loop [todo jobs]
      (if-let [{:keys [file n] :as job} (first todo)]
        (p/let [r (->> (p/do (write-one! job #(mark n %))) (p/merr (fn [e] (p/resolved {:failed (ex-message e)}))))]
          (if-let [why (or (:failed r) (when (and (false? (:hears r)) (next todo)) "after its save the server does not say who has a file open any more"))]
            (p/fmap end-with! (return! @state (str (:name file) ": " why)))
            (do (mark n {:state "saved" :now (:now r) :read-back (:read-back r) :mb (:mb r) :parts (:parts r)
                               :note (not-empty (apply str (interpose "; " (remove nil? [(:note r) (when (false? (:hears r)) "after this save the server does not say who has a file open: nothing more can be written until it does")]))))}) (p/recur (rest todo)))))
        (p/let [_   (when after (swap! state assoc :marked true) (history/put-record! @state))
                bad (when after (p/catch (p/fmap (fn [_] nil) (after)) (fn [e] (str "the library could not be marked as taken: " (ex-message e)))))]
          (if bad
            (p/fmap end-with! (return! @state bad))
            (do
              ;; The version of a small change is let go when there is another one of the last half hour; its history stays, and nobody is given its id.
              (let [small? (fn [{:keys [file redo what]}] (and (nil? what) (< (count (into #{} (keep :id) redo)) 9) (< (- (js/Date.now) (get @versioned (:id file) 0)) (* 30 60000))))
                    spare  (into #{} (comp (filter small?) (map :n)) jobs) had (:files @state)]
                (swap! state #(-> % (assoc :state "SAVED" :seconds (log/secs t)) (update :files (partial mapv (fn [e] (cond-> e (spare (:n e)) (dissoc :version)))))))
                (history/put-record! @state) (ended! id) (swap! state assoc :dropped (history/prune!))
                (doseq [{:keys [file n]} jobs :let [fid (:id file)]]
                  (if (spare n)
                    (p/catch (server/rpc "delete-file-snapshot" {:file-id fid :id (uuid/uuid (:version (nth had (dec n))))}) (fn [_] nil))
                    (swap! versioned assoc fid (js/Date.now)))))
              {:state "SAVED" :job id :dropped (not-empty (:dropped @state)) :written (mapv (fn [e] {:id (:id e) :name (:name e) :revn (:now e) :version (:version e) :read-back (:read-back e) :mb (:mb e) :parts (:parts e) :note (:note e)}) (:files @state))})))))))

(defn write-all!
  "Writes one file or several as one thing: all are looked at before the first is written and, if one fails, the ones already written go back.
  `jobs`: [{:file as it was read, :data, or :now, the file that has it, :ahead if there is one, :redo, :asked {id #{kinds}}, :what}]. `allow`: kinds of the guard that may happen anywhere.
  `after`: what is done once everything is saved and read back (the mark of a library). `record`: more to keep in the history."
  [jobs & {:keys [allow after record]}]
  (p/let [{:keys [jobs problems]} (prepared jobs allow)
          _     (when (seq problems) (throw (ex-info (str "it would do " (count problems) " things that nobody asked for") {:state "NOTHING WRITTEN" :problems problems})))]
    (turn/writing!)
    (if (empty? jobs)
      (p/let [_ (when after (after))] {:state "NOTHING TO CHANGE" :written []})
      (p/let [ids   (into #{} (map (comp str :id :file)) jobs)
              cut   (some (fn [r] (and (= "WRITING" (:state r)) (not (history/alive? (:id r))) (some #(ids (:id %)) (:files r)) r)) (history/records))
              _     (when cut (p/let [r (return! cut "the program was stopped while it wrote")] (nothing! "a write of before had been cut in the middle (" (:id r) " " (:state r) "): run it again")))
              _     (p/all (mapv (comp files/check-free! :file) jobs))
              rows  (p/all (mapv (comp files/row-of :file) jobs))
              _     (doseq [[{:keys [file]} row] (map vector jobs rows)]
                      (when-not (files/as-read? file row) (swap! files/in-memory dissoc (:id file)) (nothing! "\"" (:name file) "\" was saved by somebody else meanwhile, run it again")))
              id    (or (:id record) (history/new-id (or (:name record) (:what (first jobs)))))
              state (atom (merge {:id id :name (or (:name record) (:what (first jobs)) "change")} record
                                 {:state "WRITING" :at (.toISOString (js/Date.)) :why nil
                                  :files (mapv (fn [{:keys [file n delta]}] {:n n :id (str (:id file)) :name (:name file) :revn (:revn file) :state "not yet" :layers (reduce + (map (comp count :objects) (vals (:pages delta))))}) jobs)}))
              _     (doseq [{:keys [n delta lists]} jobs] (history/put-delta! id n delta) (when lists (history/put-parts! id n lists)))
              _     (live! id)
              _     (history/put-record! @state)]
        ;; An error without a last word leaves its record as WRITING and here its clock is stopped: the next write, or the next start, puts it back.
        (->> (p/do (write-each! jobs id state after)) (p/merr (fn [e] (ended! id) (p/rejected e))))))))

(defn finish
  "The end of every command that changes files. With `dry` the guard looks and nothing is written."
  [jobs {:keys [dry allow after record]}]
  (let [allow (into #{} (map keyword) allow)]
    (when-let [bad (seq (remove guard/known? allow))] (nothing! "--allow does not know " (pr-str bad) "; it has " (pr-str guard/kinds)))
    (if dry
      (p/let [{:keys [jobs problems]} (prepared jobs allow)]
        {:state (if (or (seq jobs) (seq problems)) "DRY RUN" "NOTHING TO CHANGE") :problems problems :sends (mapv (fn [j] {:id (str (:id (:file j))) :name (:name (:file j)) :mb (:mb j) :parts (count (:bodies j)) :whole (:whole j)}) jobs)})
      (write-all! jobs :allow allow :after after :record record))))

(defn versions [{:keys [file]}]
  (p/fmap (fn [l] {:versions (mapv (fn [v] {:id (str (:id v)) :label (:label v) :at (.toISOString (js/Date. (.valueOf (:created-at v)))) :revn (:revn v)}) l)}) (server/rpc "get-file-snapshots" {:file-id (uuid/uuid file)})))

(defn restore
  "Puts a file back to one of its versions, after a version of how it is now."
  [{:keys [file version]}]
  (p/let [f (files/read-file (uuid/uuid file)) _ (files/check-free! f)
          l (server/rpc "get-file-snapshots" {:file-id (:id f)})
          v (or (first (filter #(or (= version (str (:id %))) (and (= version "last") (.startsWith (or (:label %) "") "before penpot-cli"))) l)) (nothing! "no version " version))
          before (server/rpc "create-file-snapshot" {:file-id (:id f) :label (str "before penpot-cli restore " (subs (.toISOString (js/Date.)) 0 16))})
          asked (server/rpc "get-file-snapshot" {:file-id (:id f) :id (:id v)})
          _ (server/rpc "restore-file-snapshot" {:file-id (:id f) :id (:id v)})
          _ (swap! files/in-memory dissoc (:id f))
          g (files/read-file (:id f))]
    (let [bad (differences (:data (files/plain asked)) (:data g))]
      (if (seq bad) (stop! "ROLLBACK FAILED" (str (count bad) " things are not as in the version (" (few bad) "). The file as it was is the version " (:id before)))
          ;; it is a write as the others: it is in the history, and `undo` puts it back
          (let [delta (history/delta (:data f) (:data g)) id (history/new-id "restore")]
            (when (seq delta)
              (history/put-delta! id 1 delta)
              (history/put-record! {:id id :name (str "restore " (:label v)) :restored true :state "SAVED" :at (.toISOString (js/Date.))
                                    :files [{:n 1 :id (str (:id f)) :name (:name f) :revn (:revn f) :now (:revn g) :version (str (:id before)) :state "saved" :layers (reduce + (map (comp count :objects) (vals (:pages delta))))}]}))
            {:state "SAVED" :id (str (:id f)) :file (:name f) :label (:label v) :revn (:revn g) :version (str (:id before)) :job (when (seq delta) id)})))))

(defn tag
  "Saves a version with that name in several files: in all of them or in none. A name that any of them has already is refused."
  [{:keys [files name dry]}]
  (p/let [_    (when (str/blank? name) (nothing! "a version needs a name"))
          l    (p/all (mapv (fn [id] (p/let [f (files/read-file (uuid/uuid id)) l (server/rpc "get-file-snapshots" {:file-id (:id f)})] (assoc (select-keys f [:id :name :project-id :revn :vern]) :there (boolean (some #(= name (:label %)) l))))) (distinct files)))
          has  (filter :there l)
          _    (when (seq has) (nothing! "there is already a version \"" name "\" in " (str/join ", " (map #(str "\"" (:name %) "\"") has))))]
    (if dry {:state "DRY RUN" :name name :files (mapv (fn [f] {:id (str (:id f)) :name (:name f)}) l)}
        (p/loop [todo l done []]
          (if-let [{:keys [id] :as f} (first todo)]
            (p/let [r (p/catch (p/do (when (test? :refuse-tag (inc (count done))) (throw (ex-info "asked by a proof" {}))) (server/rpc "create-file-snapshot" {:file-id id :label name})) (fn [e] {::error (ex-message e)}))
                    ;; without an answer it may be there all the same: it is looked for by its name, that was of nobody before
                    left (when (::error r)
                           (p/all (mapv (fn [{:keys [id] :as f}]
                                          (->> (p/let [l (patient #(server/rpc "get-file-snapshots" {:file-id id}))]
                                                 (p/all (mapv #(server/rpc "delete-file-snapshot" {:file-id id :id (:id %)}) (filter #(= name (:label %)) l))))
                                               (p/fmap (fn [_] nil)) (p/merr (fn [_] (p/resolved (:name f))))))
                                        (conj done f))))]
              (if-let [why (::error r)]
                (if-let [left (seq (remove nil? left))]
                  (stop! "ROLLBACK FAILED" (str "\"" (:name f) "\": " why ". The version \"" name "\" could not be taken away from " (str/join ", " left)))
                  (stop! (if (seq done) "ROLLED BACK" "NOTHING WRITTEN") (str "\"" (:name f) "\": " why ". No file has the version \"" name "\"")))
                (p/recur (next todo) (conj done (assoc f :version (str (:id r)))))))
            {:state "SAVED" :name name :tagged (mapv (fn [f] {:id (str (:id f)) :name (:name f) :version (:version f)}) done)})))))
