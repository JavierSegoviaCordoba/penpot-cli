;; Which boards have to be painted to know whether they look different, and which layers are said.
(ns penpot-cli.changed-test
  (:require
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.changed :as changed]
   [penpot-cli.example :as example]
   [penpot-cli.since :as since]))

(defn- sorted "The boards of the invented file against how they are after those changes, by the label of each one." [file & changes]
  (let [names (into {} (map (fn [l] [(example/id l) l])) [:first :second :third :words :main :copy])]
    (update-vals (changed/sorted (changed/boards (:data file)) (changed/boards (apply example/after file changes))) #(into #{} (map names) %))))
(def ^:private all #{:first :second :third :words :main :copy})

(deftest only-what-can-look-different-is-painted
  (let [file (example/file)]
    (testing "nothing changed" (is (= {:new #{} :gone #{} :same all :look #{}} (sorted file))))
    (testing "what is only for the page and for a component is never painted"
      (is (= all (:same (sorted file (example/set-of file :one {:name "Another name" :plugin-data {:notes {"key" "value"}} :applied-tokens {:fill "color.one"} :touched #{:fill-group}}))))))
    (testing "a layer inside a board"
      (is (= {:look #{:first} :same (disj all :first)} (select-keys (sorted file (example/set-of file :one {:opacity 0.5})) [:look :same]))))
    (testing "an attribute that nobody here knows may be seen"
      (is (= #{:second} (:look (sorted file (example/set-of file :two {:something-new 1}))))))
    (testing "hidden is not there"
      (is (= {:gone #{:third} :look #{}} (select-keys (sorted file (example/set-of file :third {:hidden true})) [:gone :look]))))
    (testing "one of only one of them"
      (is (= #{:words} (:gone (sorted file {:type :del-obj :id (example/id :words) :page-id (example/page-id file)})))))))

(deftest the-layers-that-changed-are-said
  (let [file (example/file) id (example/id :first)
        said (fn [& changes] (mapv (juxt :id :what) (changed/layers id (get (changed/boards (:data file)) id) (get (changed/boards (apply example/after file changes)) id))))]
    (is (= [] (said)))
    (is (= [[(str (example/id :one)) ["opacity"]]] (said (example/set-of file :one {:opacity 0.5 :name "Other"}) (example/set-of file :first {:name "Another"}))) "a name is not seen")
    (is (= [[(str (example/id :one)) ["place and size"]]] (said (example/set-of file :one {:x 12 :width 30}))))
    (is (= [] (said (example/set-of file :one {:x (+ 1e-9 (:x (example/layer (:data file) file :one)))}))) "the last decimals are no change")
    (is (some #{[(str (example/id :one)) ["gone"]]} (said {:type :del-obj :id (example/id :one) :page-id (example/page-id file)})))))

(deftest a-version-is-one-or-it-is-refused
  (let [v  (fn [n label] {:id (str "id-" n) :label label :created-at (js/Date. (* n 1000))})
        l  [(v 5 "before penpot-cli edit") (v 4 "twice") (v 3 "twice") (v 2 "one") (v 1 "before penpot-cli edit")]
        of (fn [from] (try (:id (since/version-of "Screens" l from)) (catch :default e (ex-message e))))]
    (is (= ["id-2" "id-4" "id-5"] (mapv of ["one" "id-4" "last"])))
    (is (re-find #"\"Screens\" has no version \"on\"" (of "on")) "a part of a name is not its name")
    (is (re-find #"has 2 versions \"twice\", say the id of one: id-4 \(1970-.*\), id-3 " (of "twice")))
    (is (re-find #"has no version \"last\"" (try (since/version-of "Screens" [(v 1 "one")] "last") (catch :default e (ex-message e)))))))
