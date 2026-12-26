;; A slow Penpot is waited for as long as it says that it is there, and one that is not there is an error at once.
(ns penpot-cli.server-test
  (:require
   ["node:http" :as http]
   [cljs.test :refer [async deftest is]]
   [penpot-cli.server :as server]
   [promesa.core :as p]))

(def ^:private known @#'server/known)
(defn- with-server!
  "A server whose `/readyz` says `ready` and that answers the rest after `ms`, or never."
  [ready ms work]
  (let [was @known deaf server/deaf every server/every
        ^js s (http/createServer (fn [^js q ^js r] (if (= "/readyz" (.-url q)) (do (.writeHead r ready) (.end r)) (when ms (js/setTimeout #(.end r "done") ms)))))]
    (->> (p/create (fn [ok _] (.listen s 0 "127.0.0.1" #(ok nil))))
         (p/mcat (fn [_] (reset! known {:url (str "http://127.0.0.1:" (.-port (.address s))) :token "x"}) (set! server/deaf 400) (set! server/every 100) (work)))
         (p/fnly (fn [_ _] (reset! known was) (set! server/deaf deaf) (set! server/every every) (.closeAllConnections s) (.close s))))))

(deftest a-slow-penpot-that-is-there-is-waited-for
  (async done
    (->> (with-server! 200 1500 #(p/let [^js r (server/ask "/api/rpc/command/get-file") text (.text r)] (is (= "done" text))))
         (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
         (p/fnly (fn [_ _] (done))))))

(deftest a-penpot-that-is-not-there-is-an-error
  (async done
    (->> (with-server! 502 nil #(->> (server/ask "/api/rpc/command/get-file") (p/fmap (fn [_] "answered")) (p/merr (fn [e] (p/resolved (ex-message e))))
                                     (p/fmap (fn [said] (is (re-find #"Penpot is not there: .* in get-file" said)) nil))))
         (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
         (p/fnly (fn [_ _] (done))))))
