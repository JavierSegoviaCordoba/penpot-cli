;; What the program does after a save when nobody can be seen, and what it says of a file whose update would be refused.
(ns penpot-cli.write-test
  (:require
   [cljs.test :refer [async deftest is]]
   [penpot-cli.disk :as disk]
   [penpot-cli.files :as files]
   [penpot-cli.libraries :as libraries]
   [penpot-cli.pages :as pages]
   [penpot-cli.server :as server]
   [penpot-cli.work :as work]
   [penpot-cli.write :as write]
   [promesa.core :as p]))

(def ^:private hears? @#'write/hears?)
(def ^:private changes-anything? @#'libraries/changes-anything?)

(deftest with-an-access-token-alone-a-save-is-not-taken-for-a-server-that-does-not-hear
  (async done
    (let [asked (atom 0) deaf (fn [_ _] (swap! asked inc) (p/rejected (ex-info "nobody answers" {})))
          token   (with-redefs [server/session? (fn [] false) files/present deaf] (hears? "a" 1))
          session (with-redefs [server/session? (fn [] true) files/present deaf] (hears? "a" 1))]
      (->> (p/all [token session])
           (p/fmap (fn [r] (is (= [true false] (vec r))) (is (= 1 @asked) "with a token alone nobody is asked")))
           (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
           (p/fnly (fn [_ _] (done)))))))

(deftest a-dry-run-with-nothing-to-write-says-so
  (async done
    (->> (write/finish [] {:dry true})
         (p/fmap (fn [r] (is (= ["NOTHING TO CHANGE" []] [(:state r) (vec (:sends r))]))))
         (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
         (p/fnly (fn [_ _] (done))))))

(deftest a-file-whose-update-would-be-refused-is-behind
  (async done
    (let [run pages/run! path disk/path-of rules work/rules
          back  (fn [] (set! pages/run! run) (set! disk/path-of path) (set! work/rules rules))
          tried (fn [row] (set! pages/run! (fn [_ & _] (p/resolved {:rows [row]}))) (changes-anything? {:id "f" :name "Screens" :data {}} {} {:id "l" :name "Library"}))]
      (set! disk/path-of (fn [_] "x"))
      (set! work/rules (fn [] nil))
      (->> (p/let [refused (tried {:failed "the guard refuses it" :problems [{:kind "texts"}]})
                   nothing (tried {:redo []})
                   broken  (p/merr (fn [e] (p/resolved (ex-message e))) (tried {:failed "the page stopped"}))]
             (is (true? refused))
             (is (not nothing))
             (is (= "refused: it could not be tried whether \"Screens\" is behind \"Library\": the page stopped" broken)))
           (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
           (p/fnly (fn [_ _] (back) (done)))))))
