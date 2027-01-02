;; Who reads why something failed sees names.
(ns penpot-cli.native-reason-test
  (:require
   [cljs.test :refer [deftest is]]
   [penpot-cli.example :as example :refer [file layer]]
   [penpot-cli.native-reason :as reason]))

(deftest each-id-with-its-name
  (let [f (file) one (example/id :one) page (example/page-id f) nobody "00000000-0000-8000-8000-000000000001" in-page (str (get-in f [:data :pages-index page :name]) " > " (:name (layer (:data f) f :one)))]
    (is (= (str "the layer \"" in-page "\" (" one ") has a mask") (reason/named (str "the layer " one " has a mask") [f])))
    (is (= (str "the layer " nobody " of \"" (:name f) "\" (" (:id f) ")") (reason/named (str "the layer " nobody " of " (:id f)) [f])))))
