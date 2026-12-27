(ns penpot-cli.design-test
  (:require
   ["node:fs" :as fs]
   ["node:os" :as os]
   ["node:path" :as path]
   [app.common.uuid :as uuid]
   [cljs.test :refer [deftest is]]
   [penpot-cli.design :as design]))

(def ^:private ids (mapv #(str "3f1c0000-0000-8000-8000-00000000000" %) (range 5)))
(defn- write! [folder id name] (fs/writeFileSync (path/join folder (str id ".json")) (js/JSON.stringify (clj->js {:id id :name name :data {:id id :pages [] :pagesIndex {}}}))))

(deftest a-design-of-many-files-does-not-stay-whole-in-memory
  (let [folder (fs/mkdtempSync (path/join (os/tmpdir) "penpot-cli-design-")) read #(:name (design/read-file folder (uuid/uuid %)))]
    (fs/writeFileSync (path/join folder "files.json") (js/JSON.stringify (clj->js (mapv (fn [id] {:id id :name id :file (str id ".json")}) ids))))
    (doseq [id ids] (write! folder id "Before"))
    (is (= (repeat 5 "Before") (doall (map read ids))))
    (is (= (count (design/in-memory)) design/most-known))
    (read (nth ids 2)) (read (nth ids 0))
    (is (= (mapv #(str % ".json") [(nth ids 4) (nth ids 2) (nth ids 0)]) (mapv path/basename (design/in-memory))) "the last ones used stay")
    (write! folder (nth ids 0) "After") (fs/utimesSync (path/join folder (str (nth ids 0) ".json")) 2000000000 2000000000)
    (is (= "After" (read (nth ids 0))) "a file that changed is read again")
    (is (= (count (design/in-memory)) design/most-known))
    (fs/rmSync folder #js {:recursive true})))
