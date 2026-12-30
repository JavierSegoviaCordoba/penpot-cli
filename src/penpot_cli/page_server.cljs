;; What the page of Penpot asks to its server, answered from memory. Nothing goes out: a question that has no answer here gets an
;; empty one and is written down in `asked`.
(ns penpot-cli.page-server
  (:require
   [app.main.repo :as rp]
   [beicon.v2.core :as rx]
   [promesa.core :as p]))

(defonce asked (atom []))
(defonce sending (atom 0)) ; how many pictures go to the server now
;; {:file :libs {id file} :project-id :font-variants [...] :bytes (fn [url] promise of bytes or nil)}
(defonce world (atom {}))

(defn- file-of [id]
  (let [{:keys [file libs]} @world] (if (= id (:id file)) file (get libs id))))

(def ^:private answers
  {:get-file (fn [{:keys [id]}] (or (file-of id) (throw (ex-info "the page asked for a file that was not given" {:type :not-found :file-id id}))))
   :get-file-libraries (fn [_] (mapv (fn [[_ lib]] (-> (dissoc lib :data) (update :synced-at #(or % (:modified-at lib))) (update :is-indirect boolean))) (dissoc (:libs @world) (:id (:file @world)))))
   :get-file-object-thumbnails (constantly {})
   :get-font-variants (fn [_] (vec (:font-variants @world)))
   :get-comment-threads (constantly [])
   :get-profiles-for-file-comments (constantly [])
   :get-project (fn [{:keys [id]}] {:id id})})

(defn replace! []
  (doseq [[id f] answers]
    (-add-method rp/cmd! id (fn [_ params] (try (rx/of (f params)) (catch :default e (rx/throw e))))))
  ;; The only thing that goes out, and only for a script that brings a picture: `:upload` of the world (fn [params]) promise of its answer.
  (-add-method rp/cmd! :upload-file-media-object
               (fn [_ params] (if-let [f (:upload @world)] (do (swap! sending inc) (rx/from (p/fnly (fn [_ _] (swap! sending dec)) (f params)))) (rx/throw (ex-info "a dry run does not send pictures" {})))))
  (-remove-method rp/cmd! :default)
  (-add-method rp/cmd! :default (fn [id params] (swap! asked conj [id params]) (rx/empty)))
  ;; The fonts are read by the page itself, with `fetch`.
  (set! (.-fetch js/globalThis)
        (fn [url & _]
          (let [url (if (string? url) url (.-url ^js url))]
            (p/let [bytes (when-let [f (:bytes @world)] (f url)) _ (when (= "events" (.. js/process -env -DEBUG)) (.error js/console (str "fetch " url " " (some-> bytes .-byteLength))))]
              (if bytes (js/Response. bytes) (do (swap! asked conj [:fetch url]) (js/Response. nil #js {:status 404}))))))))
