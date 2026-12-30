;; The door to a Penpot server: who we are, its commands, its files and its notifications. With --design there is no server: the answers come from the
;; folder (design.cljs) and nothing goes out.
(ns penpot-cli.server
  (:require
   ["node:fs" :as fs]
   ["undici" :as undici]
   [app.common.transit :as t]
   ;; these only teach transit to read what a file has inside
   [app.common.types.fills.impl]
   [app.common.types.objects-map]
   [app.common.types.path.impl]
   [app.common.types.shape]
   [cuerdas.core :as str]
   [penpot-cli.design :as design]
   [penpot-cli.log :as log]
   [penpot-cli.turn :as turn]
   [promesa.core :as p]))

(defn- no [& xs] (throw (ex-info (apply str xs) {})))
(defn- said-no "The server answered, and it is an error: its number goes with it." [^js r & xs] (throw (ex-info (apply str xs) {:status (.-status r)})))

;; Node ends by itself a request that has no answer in 300 s, and a big save can take more. How long is waited is said below, by `ask`.
(undici/setGlobalDispatcher (undici/Agent. #js {:headersTimeout 0 :bodyTimeout 0}))

;; `penpot-cli login` writes one file for each server, only for the user of the computer: {url, token, session}. It is read again when it changes.
;; Without that file the account is the one of the environment, and it is only in memory.
(def ^:private env (.-env js/process))
(def ^:private account-file (.-PENPOT_CLI_ACCOUNT ^js env))
;; One that is empty is not there: a build without that secret leaves it so.
(defonce ^:private known (atom {:url (.-PENPOT_CLI_SERVER ^js env) :token (not-empty (.-PENPOT_CLI_TOKEN ^js env)) :session (not-empty (.-PENPOT_CLI_SESSION ^js env))}))
(defn- account []
  (when account-file
    (let [at (try (.-mtimeMs (fs/statSync account-file)) (catch :default _ (no "refused: there is no account; `penpot-cli login <server>` first")))]
      (when (not= at (:at @known)) (reset! known (assoc (js->clj (js/JSON.parse (fs/readFileSync account-file "utf8")) :keywordize-keys true) :at at)))))
  @known)
(defn url [] (:url (account)))

(defn- who "The header that says who asks: the access token or, without one, the session." []
  (let [{:keys [token session]} (account)] (if token {"authorization" (str "Token " token)} {"cookie" session})))

(defn- keep-session! "The server gives a new session from time to time." [^js answer]
  (let [now (first (filter #(str/starts-with? % "auth-token=") (map #(first (.split % ";")) (.getSetCookie (.-headers answer)))))]
    (when (and now (not= now "auth-token=") (:session (account)) (not= now (:session (account))))
      (swap! known assoc :session now)
      ;; at once, as other processes of the program read it
      (when account-file
        (let [new (str account-file "." js/process.pid)] (fs/writeFileSync new (js/JSON.stringify (clj->js (dissoc @known :at)) nil 1) #js {:mode 0600}) (fs/renameSync new account-file))))
    answer))

(def ^:private fetch' "The page process gives another one to the page." js/globalThis.fetch)
(def deaf "How long is waited from the first sign that Penpot may be down, in ms. While it says that it is there, there is no limit." 30000)
(def every "How often it is asked, in ms." 5000)
(defn- there? "Whether Penpot itself answers now, not only the door before it: that one says 502 when there is nobody behind." []
  (->> (fetch' (str (url) "/readyz") #js {:signal (js/AbortSignal.timeout every)}) (p/fmap (fn [^js r] (< (.-status r) 500))) (p/merr (fn [_] (p/resolved false)))))

(defn ask
  "One request, with the account, and its whole answer. A big file may take Penpot minutes, so there is no limit for it: meanwhile Penpot is asked whether it is
  there, and only when it is not, for `deaf` ms, the request is an error."
  [path & [{:keys [method headers body]}]]
  (when design/folder (throw (ex-info "refused: with --design nothing is asked to a server" {})))
  (let [stop (js/AbortController.) begun (js/Date.now) down (volatile! nil) what (last (.split (first (.split path "?")) "/"))
        watch (js/setInterval (fn [] (->> (there?)
                                          (p/fmap (fn [yes]
                                                    (if yes
                                                      (do (vreset! down nil) (turn/step! (str "Penpot works in " what ", " (turn/seconds begun))))
                                                      (let [since (or @down (vreset! down (js/Date.now)))]
                                                        (if (>= (- (js/Date.now) since) deaf)
                                                          (.abort stop (ex-info (str "Penpot is not there: it has not answered for " (turn/seconds since) ", in " what) {}))
                                                          (turn/step! (str "Penpot may be down, it has not answered for " (turn/seconds since) ", in " what)))))))))
                              every)]
    (->> (p/let [^js r (fetch' (str (url) path) #js {:method (or method "GET") :body body :signal (.-signal stop) :headers (clj->js (merge (who) headers))})
                 _     (keep-session! r)
                 bytes (.arrayBuffer r)]
           (js/Response. (when (pos? (.-byteLength bytes)) bytes) #js {:status (.-status r) :headers (.-headers r)}))
         (p/fnly (fn [_ _] (js/clearInterval watch))))))

(def ^:private transit {"content-type" "application/transit+json" "accept" "application/transit+json"})

(defn- changes? "Whether a command leaves something of the user in another way. A version of a file does not." [cmd]
  (not (or (str/starts-with? cmd "get-") (contains? #{"create-file-snapshot" "delete-file-snapshot"} cmd))))

(defn- post-text [cmd body]
  (p/let [was   (when (changes? cmd) (turn/sent! true))
          ^js r (ask (str "/api/rpc/command/" cmd) {:method "POST" :body body :headers transit})
          text  (.text r)]
    ;; It said no, so this one changed nothing. Without an answer, or with an error of its own (5xx), nobody knows.
    (when (and (false? was) (<= 400 (.-status r) 499)) (turn/sent! false))
    (when-not (.-ok r) (said-no r cmd " " (.-status r) " " (subs text 0 (min 400 (count text)))))
    (log/log! "got" cmd (.toFixed (/ (count text) 1e6) 3) "MB")
    text))

(defn post "A command with its body ready to send." [cmd body] (p/fmap (fn [text] (when (seq text) (t/decode-str text))) (post-text cmd body)))

(defn- from-folder [cmd params] (p/do (design/answer cmd params)))
(defn rpc "A command of the server." [cmd params] (log/log! cmd) (if design/folder (from-folder cmd params) (post cmd (t/encode-str params))))

(defn file-text "A file as the server says it: {:text :file}, so that the page processes are given the same text." [id]
  (if design/folder (p/fmap (fn [f] {:text (t/encode-str f) :file f}) (from-folder "get-file" {:id id}))
      (p/fmap (fn [text] {:text text :file (t/decode-str text)}) (post-text "get-file" (t/encode-str {:id id})))))

(defn build "Which Penpot is there now, or nil if it does not say: a newer one may give the same file in another way." []
  (p/let [^js r (ask "/" {:method "HEAD"}) of (fn [k] (.get (.-headers r) k))] (when (.-ok r) (or (of "etag") (of "last-modified")))))

(defn asset "The bytes of something that the server keeps, by its address there." [path what]
  (p/let [bytes (when design/folder (design/asset path)) ^js r (if bytes (js/Response. bytes) (ask path))] (if (.-ok r) (.arrayBuffer r) (said-no r what " " (.-status r)))))

(defn upload "Sends a form to a command." [cmd form what]
  (p/let [^js r (ask (str "/api/rpc/command/" cmd) {:method "POST" :body form :headers {"accept" "application/transit+json"}}) text (.text r)]
    (when-not (.-ok r) (said-no r "refused: Penpot does not take " what ": " (.-status r) " " (subs text 0 200)))
    (t/decode-str text)))

(defn- event-stream "The value of the event `end` of a long answer of the server." [text]
  (let [events (for [block (.split text #"\r?\n\r?\n") :let [m (into {} (keep #(when-let [[_ k v] (re-matches #"([a-z]+): ?(.*)" %)] [k v])) (.split block #"\r?\n"))] :when (get m "data")] m)
        of     (fn [k] (get (first (filter #(= k (get % "event")) events)) "data"))]
    (cond (of "error") (no "the server could not do it: " (subs (of "error") 0 300))
          (of "end") (t/decode-str (of "end"))
          :else (no "the server ended without an answer"))))

(defn long-rpc "A command that answers with events until it ends." [cmd params]
  (p/let [^js r (ask (str "/api/rpc/command/" cmd) {:method "POST" :body (t/encode-str params) :headers (assoc transit "accept" "application/transit+json, text/event-stream")})
          text  (.text r)]
    (when-not (.-ok r) (said-no r cmd " " (.-status r) " " (subs text 0 300)))
    (event-stream text)))

(defn session? "The notifications take the session of a person, not an access token." [] (and (not design/folder) (some? (:session (account)))))
(defn notifications "A socket with the notifications of the server." [session-id]
  (undici/WebSocket. (str (.replace (url) #"^http" "ws") "/ws/notifications?session-id=" session-id) #js {:headers #js {"cookie" (:session (account))}}))
