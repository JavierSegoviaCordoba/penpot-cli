;; The order of the work of a job, and that none of it is done twice.
(ns penpot-cli.tree-test
  (:require [cljs.test :refer [async deftest is]] [penpot-cli.fake-job :as job] [promesa.core :as p]))

(def library {:id (job/id 1) :name "Library" :libraries []})
(def screens {:id (job/id 2) :name "Screens" :libraries [(job/id 1)]})
(defn- asked-with "Runs the pieces; the options with which it was asked which libraries a file has not taken yet, by file." [pieces]
  (let [asked (atom [])]
    (p/let [r (job/run [library screens] pieces {:fails? (constantly false) :behind (fn [f _ opts] (swap! asked conj [(:name f) (update opts :but #(into #{} (map str) %))]) [])})]
      (assoc r :asked @asked))))

(deftest an-update-that-comes-from-a-library-is-not-tried-before
  (async done
         (p/let [alone (asked-with [{:piece "button" :file (job/id 1) :do "ops" :ops [{}]}])
                 both  (asked-with [{:piece "button" :file (job/id 1) :do "ops" :ops [{}]} {:piece "home" :file (job/id 2) :do "ops" :ops [{}]}])]
           (is (= ["button" "update"] (:tried alone)))
           (is (= ["Library"] (map first (:asked alone))) "the other file is only updated: nobody has to ask whether it is behind")
           (is (= [["Library" {:try? true :but #{}}] ["Screens" {:try? true :but #{(job/id 1)}}]] (:asked both)) "its own piece asks it only of the other libraries")
           (done))))
