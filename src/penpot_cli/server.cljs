;; The door to a Penpot server: who we are, its commands, its files and its notifications.
(ns penpot-cli.server
  (:require
   ["node:fs" :as fs]
   ["undici" :as undici]
   [app.common.transit :as t]
   ;; these two only teach transit to read what a file has inside
   [app.common.types.fills.impl]
   [app.common.types.objects-map]
   [cuerdas.core :as str]
   [penpot-cli.log :as log]
   [promesa.core :as p]))

(defn- no [& xs] (throw (ex-info (apply str xs) {})))

;; `penpot-cli login` writes one file for each server, only for the user of the computer: {url, token, session}. It is read again when it changes.
;; Without that file the account is the one of the environment, and it is only in memory.
(def ^:private env (.-env js/process))
(def ^:private account-file (.-PENPOT_CLI_ACCOUNT ^js env))
(defonce ^:private known (atom {:url (.-PENPOT_CLI_SERVER ^js env) :token (.-PENPOT_CLI_TOKEN ^js env) :session (.-PENPOT_CLI_SESSION ^js env)}))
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
      (when account-file (fs/writeFileSync account-file (js/JSON.stringify (clj->js (dissoc @known :at)) nil 1) #js {:mode 0600})))
    answer))

(defn ask "One request, with the account." [path & [{:keys [method headers body]}]]
  (->> (js/fetch (str (url) path) #js {:method (or method "GET") :body body :headers (clj->js (merge (who) headers))})
       (p/fmap keep-session!)))

(def ^:private transit {"content-type" "application/transit+json" "accept" "application/transit+json"})

(defn post "A command with its body ready to send." [cmd body]
  (p/let [^js r (ask (str "/api/rpc/command/" cmd) {:method "POST" :body body :headers transit})
          text  (.text r)]
    (when-not (.-ok r) (no cmd " " (.-status r) " " (subs text 0 400)))
    (when (seq text) (t/decode-str text))))

(defn rpc "A command of the server." [cmd params] (log/log! cmd) (post cmd (t/encode-str params)))

(defn asset "The bytes of something that the server keeps." [path what]
  (p/let [^js r (ask path)] (if (.-ok r) (.arrayBuffer r) (no what " " (.-status r)))))

(defn upload "Sends a form to a command." [cmd form what]
  (p/let [^js r (ask (str "/api/rpc/command/" cmd) {:method "POST" :body form :headers {"accept" "application/transit+json"}}) text (.text r)]
    (when-not (.-ok r) (no "refused: Penpot does not take " what ": " (.-status r) " " (subs text 0 200)))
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
    (when-not (.-ok r) (no cmd " " (.-status r) " " (subs text 0 300)))
    (event-stream text)))

(defn session? "The notifications take the session of a person, not an access token." [] (some? (:session (account))))
(defn notifications "A socket with the notifications of the server." [session-id]
  (undici/WebSocket. (str (.replace (url) #"^http" "ws") "/ws/notifications?session-id=" session-id) #js {:headers #js {"cookie" (:session (account))}}))
