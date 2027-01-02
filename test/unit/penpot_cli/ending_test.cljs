;; How a write ends when something goes wrong around it: with somebody else in the same file, without an answer, or with an error once all is saved.
(ns penpot-cli.ending-test
  (:require
   ["node:fs" :as fs]
   ["node:os" :as os]
   ["node:path" :as path]
   [app.common.files.changes :as ch]
   [app.common.uuid :as uuid]
   [cljs.test :refer [async deftest is testing]]
   [penpot-cli.example :as example :refer [after file layer set-of]]
   [penpot-cli.fake-job :as fake-job]
   [penpot-cli.fake-server :as fake]
   [penpot-cli.guard :as guard]
   [penpot-cli.history :as history]
   [penpot-cli.patience :as patience]
   [penpot-cli.server :as server]
   [penpot-cli.turn :as turn]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

(def ^:private give-back! @#'write/give-back!)

(defn- colour [] {:type :add-color :color {:id (uuid/next) :name "Ours" :color "#2255cc" :opacity 1}})
(defn- write! "Writes these changes. Resolves to its answer, or to how it failed." [there changes]
  (let [f (:file @there)]
    (->> (write/finish [{:file f :data (ch/process-changes (:data f) (vec changes) false) :redo (vec changes) :what "proof"}] {:allow guard/kinds})
         (p/merr (fn [e] (p/resolved (turn/last-word e)))))))

(defn- in-turn "A command alone, as main.cljs runs it, with a history of its own." [done work]
  (let [dir history/dir own (fs/mkdtempSync (path/join (os/tmpdir) "penpot-cli-ending-"))]
    (set! history/dir own)
    (turn/begin! "proof")
    (->> (p/do (work))
         (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
         (p/fnly (fn [_ _] (turn/end!) (set! history/dir dir) (fs/rmSync own #js {:recursive true :force true}) (done))))))

(defn- both "A file, its server and a change of somebody else in another layer." []
  (let [f (file) there (fake/start f)] {:f f :there there :theirs! #(fake/save! there [(set-of f :two {:name "Theirs"})]) :name-of (fn [label] (:name (layer (fake/data-of there) f label)))}))

(deftest a-save-that-was-not-taken-is-not-saved-though-somebody-else-saved
  (async done
    (in-turn done
      (fn []
        (let [{:keys [there theirs! name-of]} (both)]
          ;; the server says no to ours just when it takes two of somebody else, so its count of saves goes up all the same
          (p/let [r (fake/with there {["update-file" 1] :refuse ["create-file-snapshot" 1] #(do (theirs!) (theirs!))} #(write! there [(colour)]))]
            (is (= "NOTHING WRITTEN" (:state r)))
            (is (re-find #"not on the server as they were sent \(Ours :colors\)" (str (:error r))))
            (is (re-find #"with what somebody else saved meanwhile" (str (:error r))))
            (is (not (re-find #"As it was before" (str (:error r)))))
            (is (= "Theirs" (name-of :two)))))))))

(deftest two-saves-at-the-same-time-are-both-there
  (async done
    (in-turn done
      (fn []
        (let [{:keys [there theirs! name-of]} (both)]
          (p/let [r (fake/with there {["create-file-snapshot" 1] theirs!} #(write! there [(colour)]))]
            (is (= "SAVED" (:state r)))
            (is (re-find #"both changes are there" (str (:note (first (:written r))))))
            (is (= ["Ours"] (map :name (vals (:colors (fake/data-of there))))))
            (is (= "Theirs" (name-of :two)))))))))

(deftest what-cannot-be-read-back-is-not-saved
  (async done
    (in-turn done
      (fn []
        (let [{:keys [f there theirs! name-of]} (both)]
          (p/let [r (fake/with there {["create-file-snapshot" 1] theirs! ["get-file" 1] :refuse} #(write! there [(set-of f :one {:name "Ours"})]))]
            (is (= "ROLLED BACK" (:state r)))
            (is (= ["Rect1" "Theirs"] [(name-of :one) (name-of :two)]))))))))

(deftest what-went-back-is-not-called-a-failure
  (async done
    (in-turn done
      (fn []
        (let [old (assoc-in (colour) [:color :name] "Old") id (:id (:color old)) new (-> (assoc-in old [:color :name] "New") (assoc :type :mod-color))
              back (fn [changes sent?]
                     (let [start (file) f (assoc start :data (after start old)) there (fake/start f) end (ch/process-changes (:data f) changes false)]
                       (when sent? (fake/save! there changes))
                       (p/let [r (fake/with there {} #(give-back! {:id (:id f) :name "Shop" :revn 1 :n 0} (history/delta (:data f) end)))]
                         (is (:ok r) (str (:why r)))
                         (is (= (not sent?) (boolean (:was r))) "whether there was something to put back")
                         (is (history/exact? (write/undated (:data f)) (write/undated (fake/data-of there)))))))]
          (p/do (back [{:type :add-page :id (uuid/next) :name "Another"}] true)
                (back [{:type :add-page :id (uuid/next) :name "Another"}] false)
                (back [new] true)
                (back [new] false)
                (back [{:type :del-color :id id}] true)))))))

(deftest a-version-does-not-take-away-what-somebody-else-saved
  (async done
    (in-turn done
      (fn []
        (let [back (fn [theirs?]
                     (let [{:keys [f there theirs! name-of]} (both) version (fake/version! there) ours [(set-of f :one {:name "Ours"})]
                           delta (history/delta (:data f) (ch/process-changes (:data f) ours false))]
                       (fake/save! there ours)
                       (when theirs? (theirs!))
                       (p/let [r (fake/with there {["update-file" 1] :refuse} #(give-back! {:id (:id f) :name "File" :version version :revn 1 :n 1} delta))]
                         {:ok (:ok r) :why (str (:why r)) :one (name-of :one) :two (name-of :two) :version? (boolean (some #{"restore-file-snapshot"} (:asked @there)))})))]
          (p/let [alone (back false) shared (back true)]
            (testing "all the saves are ours: its version of before does it"
              (is (= {:ok true :why "" :one "Rect1" :two "Rect1" :version? true} alone)))
            (testing "one is of somebody else: it stays, and it is said that ours could not go back"
              (is (= {:ok false :one "Ours" :two "Theirs" :version? false} (dissoc shared :why)))
              (is (re-find #"1 changes could not go back: .*may be of somebody else" (:why shared))))))))))

(deftest an-error-without-a-last-word-says-what-is-known
  (async done
    (in-turn done
      (fn []
        (let [{:keys [f there]} (both) state (fn [] (:state (turn/last-word (ex-info "something broke" {}))))
              asked (fn [cmd plan] (fake/with there plan #(p/catch (server/rpc cmd {:file-id (:id f)}) (fn [_] nil))))]
          (p/let [_ (asked "get-file" {}) _ (asked "create-file-snapshot" {}) reading (state)
                  _ (asked "rename-file" {["rename-file" 1] :refuse}) refused (state)
                  _ (asked "rename-file" {["rename-file" 2] :lose}) lost (state)
                  _ (asked "rename-file" {["rename-file" 3] :refuse}) after (state)]
            (is (= ["NOTHING WRITTEN" "NOTHING WRITTEN" "NOT KNOWN" "NOT KNOWN"] [reading refused lost after]))
            (is (= "ROLLED BACK" (:state (turn/last-word (ex-info "a write" {:state "ROLLED BACK"})))) "a write says it itself")))))))

(deftest what-cannot-be-tidied-does-not-spoil-a-save
  (async done
    (in-turn done
      (fn []
        (let [{:keys [there]} (both) old "0101-000000-old"]
          (doseq [i (range (inc history/most))] (history/put-record! {:id (if (zero? i) old (str "0102-" i)) :at (str "2026-01-01T00:" (.padStart (str i) 2 "0")) :state "SAVED" :files [{:id "f"}]}))
          ;; a folder cannot be taken away as a file, as one that another program has open
          (doseq [n [1 2]] (fs/mkdirSync (path/join history/dir (str old "." n ".delta"))))
          (p/let [r (fake/with there {} #(write! there [(colour)]))]
            (is (= "SAVED" (:state r)))
            (is (nil? (:dropped r)) "what is still there can still be undone")
            (is (= "SAVED" (:state (history/record (:job r)))))))))))

(deftest a-write-whose-end-could-not-be-kept-goes-back-later
  (async done
    (in-turn done
      (fn []
        (let [{:keys [f there name-of]} (both) put history/put-record!]
          (set! history/put-record! (fn [r] (if (= "SAVED" (:state r)) (throw (ex-info "the disk is full" {})) (put r))))
          (->> (p/let [r (fake/with there {} #(write! there [(set-of f :one {:name "Ours"})]))
                       left (first (history/records))]
                 (is (= "NOT KNOWN" (:state r)))
                 (is (= ["WRITING" false] [(:state left) (history/alive? (:id left))]) "nobody takes it for a write that goes on")
                 (set! history/put-record! put)
                 (p/let [said (fake/with there {} write/finish-history!)]
                   (is (re-find #"ROLLED BACK" (str said)))
                   (is (= "Rect1" (name-of :one)))))
               (p/fnly (fn [_ _] (set! history/put-record! put)))))))))

(deftest a-job-does-not-write-over-what-puts-it-back
  (async done
    (in-turn done
      (fn []
        (let [run (fn [ends] (fake-job/run [{:id (fake-job/id 1) :name "Library"}] [{:piece "a" :file (fake-job/id 1) :do "ops" :ops [{:op "set"}]}] {:fails? (constantly false) :ends ends}))
              broken (fn [] (throw (ex-info "something broke" {})))]
          (p/let [before (run broken) after (run (fn [] (turn/sent! true) (broken)))]
            (is (= ["NOTHING WRITTEN"] (map :state (:records before))))
            (is (= [] (:records after)))))))))

(deftest a-save-whose-answer-is-lost-is-waited-for
  (async done
    (in-turn done
      (fn []
        (let [{:keys [f there name-of]} (both) was patience/most ours [(set-of f :one {:name "Ours"})]]
          (set! patience/most 600)
          ;; nobody hears it, and the server ends it a while after it was looked at for the first time
          (->> (p/let [r (fake/with there {["update-file" 1] :lose-later} #(write! there ours))]
                 (is (= "SAVED" (:state r)))
                 (is (= "Ours" (name-of :one))))
               (p/fnly (fn [_ _] (set! patience/most was)))))))))

(deftest what-the-server-says-is-not-asked-again
  (async done
    (in-turn done
      (fn []
        (let [{:keys [there theirs!]} (both)]
          (p/let [_ (fake/with there {["create-file-snapshot" 1] theirs! ["get-file" 1] :break} #(write! there [(colour)]))]
            (is (= 3 (count (filter #{"get-file"} (:asked @there)))) "one to read it back, that said 500, and two to put it back")))))))

(deftest a-restore-is-looked-at-whole-and-can-be-undone
  (async done
    (in-turn done
      (fn []
        (let [{:keys [f there]} (both) version (fake/version! there)]
          (fake/save! there [(colour)])
          (p/let [r (fake/with there {} #(write/restore {:file (str (:id f)) :version (str version)}))]
            (is (= "SAVED" (:state r)))
            (is (empty? (:colors (fake/data-of there))))
            (is (history/can-undo? (history/record (:job r))))))))))

(defn- soon "With little patience for a server that does not answer." [work]
  (let [was patience/most] (set! patience/most 200) (p/fnly (fn [_ _] (set! patience/most was)) (p/do (work)))))

(defn- asked [there cmd] (count (filter #{cmd} (:asked @there))))

(deftest a-save-that-arrives-after-its-end-is-refused
  (async done
    (in-turn done
      (fn []
        (let [{:keys [f there name-of]} (both)]
          (p/let [r (soon #(fake/with there {["update-file" 1] :on-its-way} (fn [] (write! there [(set-of f :one {:name "Ours"})]))))]
            (is (= "NOTHING WRITTEN" (:state r)))
            (is (not (fake/arrive! there)) "the way to it is closed")
            (is (= "Rect1" (name-of :one)))))))))

(deftest nothing-is-put-over-a-file-whose-save-was-refused
  (async done
    (in-turn done
      (fn []
        (let [{:keys [f there]} (both)]
          (p/let [r (fake/with there {["update-file" 1] :break} #(write! there [(set-of f :one {:name "Ours"})]))]
            (is (= "NOTHING WRITTEN" (:state r)))
            (is (zero? (asked there "restore-file-snapshot")) "the server said no: nothing is on its way")))))))

(deftest a-save-just-before-a-version-goes-back-is-not-lost
  (async done
    (in-turn done
      (fn []
        (let [{:keys [f there theirs! name-of]} (both)]
          (p/let [r (soon #(fake/with there {["update-file" 1] :on-its-way ["restore-file-snapshot" 1] theirs!} (fn [] (write! there [(set-of f :one {:name "Ours"})]))))]
            (is (= "NOTHING WRITTEN" (:state r)))
            (is (re-find #"with what somebody else saved meanwhile" (str (:error r))))
            (is (not (re-find #"As it was before" (str (:error r)))))
            (is (= ["Rect1" "Theirs"] [(name-of :one) (name-of :two)]))
            (is (not (fake/arrive! there)))
            (is (= "Rect1" (name-of :one)))))))))

(deftest a-save-of-somebody-is-not-taken-for-ours-that-is-on-its-way
  (async done
    (in-turn done
      (fn []
        (let [{:keys [f there theirs! name-of]} (both)]
          ;; the one that is seen there is theirs, and ours has no answer
          (p/let [r (soon #(fake/with there {["update-file" 1] :on-its-way ["get-project-files" 2] theirs!} (fn [] (write! there [(set-of f :one {:name "Ours"})]))))]
            (is (= "NOTHING WRITTEN" (:state r)))
            (is (not (fake/arrive! there)))
            (is (= ["Rect1" "Theirs"] [(name-of :one) (name-of :two)]))))))))

(deftest a-write-that-goes-back-after-its-marks-says-when
  (async done
    (in-turn done
      (fn []
        (let [{:keys [f there name-of]} (both) changes [(set-of f :one {:name "Ours"})]]
          (p/let [r (fake/with there {} (fn [] (p/catch (write/finish [{:file (:file @there) :data (ch/process-changes (:data f) changes false) :redo changes :what "proof"}]
                                                                      {:allow guard/kinds :after (fn [] (p/rejected (ex-info "no mark" {})))})
                                                       turn/last-word)))]
            (is (= "ROLLED BACK" (:state r)))
            (is (= "Rect1" (name-of :one)))
            (is (string? (:back (first (history/records)))))))))))

(deftest a-save-just-before-the-parts-go-back-is-not-lost
  (async done
    (in-turn done
      (fn []
        (let [{:keys [f there theirs! name-of]} (both) version (fake/version! there) ours [(set-of f :one {:name "Ours"})]
              delta (history/delta (:data f) (ch/process-changes (:data f) ours false)) lists [#{[(example/page-id f) (example/id :one)]}]]
          (fake/save! there ours)
          (p/let [r (fake/with there {["restore-file-snapshot" 1] theirs!} #(give-back! {:id (:id f) :name "File" :version version :revn 1 :n 1 :answer "taken"} delta lists))]
            (is (= [true true false] [(:ok r) (:others r) (boolean (:was r))]) (str (:why r)))
            (is (= ["Rect1" "Theirs"] [(name-of :one) (name-of :two)]))))))))
