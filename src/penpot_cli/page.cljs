;; A page of Penpot open without a browser: its own store, its own events and its own renderer. This namespace opens a page of a
;; file, emits events of the page and gives back the changes that came out. It decides nothing about the file.
;;
;; There is ONE store and ONE renderer in a process, so one page open at a time; close it to open another.
;; `start!` has to end before any file is decoded: the shapes are created in the form that the renderer follows.
(ns penpot-cli.page
  (:require
   [app.common.render-wasm.helpers :as h]
   [app.common.render-wasm.wasm :as rw]
   [app.common.uuid :as uuid]
   [app.main.data.changes :as dch]
   [app.main.data.notifications :as-alias ntf]
   [app.main.data.persistence :as dps]
   [app.main.data.workspace :as dw]
   [app.main.data.workspace.layout :as layout]
   [app.main.data.workspace.libraries :as dwl]
   [app.main.data.workspace.reflow :as wrf]
   [app.main.data.workspace.undo :as dwu]
   [app.main.data.workspace.wasm-text :as dwwt]
   [app.main.features :as features]
   [app.main.store :as st]
   [app.render-wasm :as render-wasm]
   [app.render-wasm.api :as wasm.api]
   [app.wasm :as wasm]
   [beicon.v2.core :as rx]
   [penpot-cli.page-screen :as screen]
   [penpot-cli.page-server :as server]
   [potok.v2.core :as ptk]
   [promesa.core :as p]))

(def quiet "How long nothing has to happen, in ms, once the page says that nothing is pending." 120)
(def limit "When the page has something pending and nothing at all happens in this time, it is an error, in ms. A big file may work for minutes, and things happen all the time." 30000)
(def most "One operation whose events never end is an error too, in ms." 120000)

;; What came out since the last `collect!`.
(defonce ^:private out (atom {:commits [] :said [] :errors []}))
(defonce ^:private last-event (atom 0))
(defn last-sign "When something happened in the page for the last time." [] @last-event)
(defonce ^:private open-page (atom nil))
;; Texts that the page has said that it has to measure. See `measure!`.
(defonce ^:private to-measure (atom #{}))

(defn- shapes-now [] (let [{:keys [file-id page-id]} @open-page] (get-in @st/state [:files file-id :data :pages-index page-id :objects])))
(defn- load-shapes!
  "What the viewport does when a page opens."
  []
  (when-let [objects (shapes-now)]
    (h/call rw/internal-module "_init_shapes_pool" (+ 5000 (* 2 (count objects))))
    (wasm.api/set-objects objects nil nil true)))

(def ^:private tell? (= "events" (.. js/process -env -DEBUG)))
(defn- hear [event]
  (when tell? (.error js/console (str (.toFixed (js/performance.now) 0) " " (ptk/type event))))
  (reset! last-event (js/performance.now))
  (when (= :text/reflow (ptk/type event)) (swap! to-measure into (:ids @event)))
  (when (dch/commit? event)
    (let [{:keys [file-id redo-changes undo-changes origin tags undo-group]} (deref event)]
      (swap! out update :commits conj {:file-id file-id :pages (into #{} (keep :page-id) redo-changes) :redo redo-changes :undo undo-changes :origin origin :tags tags :undo-group undo-group})))
  (when (= ::ntf/show (ptk/type event))
    (let [{:keys [content level]} (:notification @st/state)] (swap! out update :said conj {:level level :text content}))))

(defonce ^:private started
  (delay
    (p/do (set! wasm/artifact-dir (.. js/process -env -PENPOT_CLI_RENDERER))
          (wasm/init!)
          (screen/replace! load-shapes!)
          (server/replace!)
          (render-wasm/initialize true)
          (reset! st/on-error (fn [cause] (when cause (swap! out update :errors conj cause))))
          (rx/subs! hear st/stream))))
(defn start! "Starts the renderer and the store, once." [] @started)

(defn- failed "The first error of the page, or nil." [] (first (:errors @out)))

(defn- measure!
  "The page counts a text as pending when its content changes, until somebody measures it. A colour, with a token or without it, changes the content
  and nobody measures it afterwards: it would be pending for ever. When the page is quiet and still pending, it is asked for that measure."
  [now]
  (when (and (seq @to-measure) (> (- now @last-event) 100))
    (let [objects (shapes-now) ids (filterv #(contains? objects %) @to-measure)]
      (reset! to-measure #{})
      (when (seq ids) (st/emit! (dwwt/resize-wasm-text-all ids))))))

(defn settle!
  "Between two operations: the page has no work pending and nothing came for `ms`. `event!` and `go!` wait more, for the places of the texts."
  ([] (settle! 15))
  ([ms]
   (let [t0 (js/performance.now) pending (atom true) sub (rx/subs! (fn [_] (reset! pending false)) (wrf/settled nil)) since (atom t0)]
     (p/create
      (fn [resolve reject]
        ((fn again []
           (let [now (js/performance.now) end (fn [f x] (rx/dispose! sub) (f x))]
             (cond (failed) (end reject (failed))
                   (> (- now t0) most) (end reject (ex-info "the page never stops changing after the operation" {:type :timeout}))
                   @pending (if (> (- now (max t0 @last-event)) limit) (end reject (ex-info "the page did not end the operation" {:type :timeout})) (do (reset! since now) (measure! now) (js/setTimeout again 2)))
                   (> (- now (max @since @last-event)) ms) (end resolve nil)
                   :else (js/setTimeout again 2))))))))))

(defn- settled
  "Ends when the page has no work pending (its own account of it, `reflow`) and no event came for `quiet` ms."
  []
  (let [t0 (js/performance.now) pending (atom true) sub (rx/subs! (fn [_] (reset! pending false)) (wrf/settled nil))]
    (reset! last-event t0)
    (p/create
     (fn [resolve reject]
       ((fn again []
          (let [now (js/performance.now)]
            (cond (seq (:errors @out)) (do (rx/dispose! sub) (reject (first (:errors @out))))
                  (and (not @pending) (> (- now @last-event) quiet)) (do (rx/dispose! sub) (resolve nil))
                  (> (- now t0) most) (do (rx/dispose! sub) (reject (ex-info "the page never stops changing after the event" {:type :timeout :pending @pending})))
                  (> (- now (max t0 @last-event)) limit) (do (rx/dispose! sub) (reject (ex-info "the page did not end the event" {:type :timeout :pending @pending})))
                  :else (do (when @pending (measure! now))
                            (when (and tell? (zero? (rem (js/Math.floor (- now t0)) 500))) (.error js/console (str "waiting " @pending " " (.toFixed (- now @last-event) 0)))) (js/setTimeout again 5))))))))))

(defn- ended
  "`settled`, and then the places of the texts, which the page writes a second later or when it is asked to save."
  []
  (p/do (settled) (st/emit! ::dps/force-persist) (settled)))

(defn- collect! []
  (let [{:keys [commits said errors]} @out bad (or (first errors) (some (fn [s] (when (= :error (:level s)) (ex-info (str (:text s)) {:type :notification}))) said))]
    (reset! out {:commits [] :said [] :errors []})
    (if bad
      (throw bad)
      {:commits (filterv (comp seq :redo) commits)
       :pages (into #{} (comp (filter #(= (:file-id %) (:file-id @open-page))) (mapcat :pages)) commits)
       :said said
       :file (some-> (get-in @st/state [:files (:file-id @open-page)]) (dissoc :library-of))})))

(defn drain! "The changes that came since the last time, without waiting for the places of the texts." [] (collect!))
(defn end! "Waits for everything, also the places of the texts, and gives the changes." [] (p/do (ended) (collect!)))

(defn- until-event [type]
  (p/create (fn [resolve _] (->> st/stream (rx/filter (ptk/type? type)) (rx/take 1) (rx/subs! resolve)))))

(defn- in-time "Never waits without end: after `limit` it is an error, with the one of the page if there is any and what it asked for and nobody answered." [promise what]
  (p/race [promise (p/let [_ (p/delay limit)] (throw (or (failed) (ex-info (str what " in " (quot limit 1000) " s; without an answer: " (pr-str (vec (take 8 (map #(if (vector? %) (first %) %) @server/asked))))) {:type :timeout}))))]))

(defn- show-page! [page-id]
  (p/do (swap! open-page assoc :page-id page-id)
        (st/emit! (dw/initialize-page (:file-id @open-page) page-id))
        (load-shapes!)
        (st/emit! (dw/update-page-position-data))
        (ended)))

(defn open!
  "Opens a page of a file, as a person does. `file` and `libs` {id file} are whole and decoded after `start!`. `font-variants` are the ones of the team
  as the server gives them, and `bytes` (fn [url]) reads a font: promise of its bytes, nil when there is none.
  The answer is as the one of `event!`: opening mends texts whose measure is old, and those are changes too."
  [{:keys [file libs page-id team-id profile team-features font-variants bytes upload]}]
  (when @open-page (throw (ex-info "a page is open already in this process" @open-page)))
  (p/let [_ (start!)
          file (update file :project-id #(or % uuid/zero)) team-id (or team-id uuid/zero) id (:id file) page-id (or page-id (first (get-in file [:data :pages])))
          _ (reset! server/world {:file file :libs libs :font-variants font-variants :bytes bytes :upload upload}) _ (reset! server/asked [])
          _ (reset! out {:commits [] :said [] :errors []})
          _ (reset! open-page {:file-id id :page-id page-id :team-id team-id})
          _ (st/emit! (fn [_] {:profile (assoc-in profile [:props] (merge (:props profile) {:renderer :wasm :workspace-visited true}))
                               :profile-id (:id profile) :session-id (uuid/next) :current-team-id team-id :teams {team-id {:id team-id :features (into #{"components/v2"} team-features) :permissions {:can-edit true}}}
                               :permissions {:can-edit true} :workspace-layout layout/default-layout :workspace-global layout/default-global})
                      (features/initialize (into #{"components/v2"} team-features)))
          ;; in a vector: they are listened to from now, and waited for only after the event that brings them
          waiting [(until-event ::dw/all-libraries-resolved) (until-event ::dw/workspace-initialized)]
          _ (st/emit! (dw/initialize-workspace team-id id))
          _ (in-time (p/all waiting) "the page did not open the file")
          _ (show-page! page-id)]
    (collect!)))

(defn go!
  "Goes to another page of the open file. The answer is as the one of `event!`: what the page mends when a person goes there."
  [page-id]
  (p/do (st/emit! (dw/finalize-page (:file-id @open-page) (:page-id @open-page)))
        (show-page! page-id)
        (collect!)))

(defn event!
  "Emits events of the page and waits until all that they set off has ended. Several at once are emitted one after another without waiting.
  {:commits [{:file-id :pages :redo :undo :origin :tags :undo-group}] in their order :pages #{of the open file that changed} :said [{:level :text}] :file after}.
  An error of the page, a notification of error or the limit of time is a rejected promise; the page has to be closed then."
  [& events]
  (when-not @open-page (throw (ex-info "no page is open" {})))
  (p/do (apply st/emit! events) (ended) (collect!)))

(defn together
  "One event with several, in one step of the history and with ONE layout at the end, as `variants-switch` does. For `component-swap` with
  `{:skip-select? true :skip-layout? true}`."
  [events]
  (ptk/reify ::together
    ptk/WatchEvent
    (watch [_ _ stream]
      (let [undo-id (js/Symbol)]
        (rx/concat (rx/of (dwu/start-undo-transaction undo-id))
                   (dwl/coalesce-skipped-layout stream (rx/from events))
                   (rx/of (dwu/commit-undo-transaction undo-id)))))))

(defn state "What the events need to be made: {:file :page-id :objects :libs}." []
  (let [{:keys [file-id page-id]} @open-page] {:file (get-in @st/state [:files file-id]) :page-id page-id :objects (shapes-now) :files (:files @st/state)}))

(defn close! "Leaves the page. The renderer keeps its shapes: who uses it for something else has to load its own." []
  (when-let [{:keys [team-id file-id page-id]} @open-page]
    (st/emit! (dw/finalize-page file-id page-id) (dw/finalize-workspace team-id file-id))
    (reset! open-page nil)
    (st/emit! (fn [_] {}))
    (wrf/reset-pending!)
    (reset! to-measure #{})
    (reset! out {:commits [] :said [] :errors []}))
  nil)
