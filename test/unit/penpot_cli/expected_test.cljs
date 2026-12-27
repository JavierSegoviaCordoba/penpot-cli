;; What `--expect` says is expected, and what of a change is a surprise.
(ns penpot-cli.expected-test
  (:require
   [app.common.uuid :as uuid]
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.changed :as changed]
   [penpot-cli.example :as example]
   [penpot-cli.expected :as expected]))

(def ^:private picture {:fills [{:fill-image {:id (uuid/next) :width 4 :height 4 :mtype "image/png"} :fill-opacity 1}]})

(defn- states
  "A board of `file` before and after those changes. In both the layer `:one` shows a picture."
  [file board & changes]
  (let [data (example/after file (example/set-of file :one picture))
        with (assoc file :data data)
        of (fn [data] (assoc (get (changed/boards data) (example/id board)) :libs {(:id file) (assoc file :data data)}))]
    {:id (example/id board) :was (of data) :now (of (apply example/after with changes))}))

(defn- surprises
  "[id what] of each surprise of a board after those changes, with those rules."
  [file rules board & changes]
  (let [{:keys [id was now]} (apply states file board changes)]
    (mapv (juxt :id :what) (expected/surprises (mapv expected/rule rules) was now (changed/layers id was now)))))

(defn- said [label & what] [(str (example/id label)) (vec what)])

(deftest a-rule-that-is-not-clear-is-refused
  (is (= {:text "layer:Total+box" :kind :layer :called "Total" :box true} (expected/rule " layer:Total+box ")))
  (is (= {:text "images" :kind :images :called nil :box false} (expected/rule "images")))
  (doseq [text ["pictures" "layer" "images:one" "board:" ""]]
    (is (thrown-with-msg? js/Error #"--expect" (expected/rule text)) text)))

(deftest a-picture-may-be-painted-in-another-way-and-nothing-else
  (let [file (example/file)
        of (fn [rules attrs] (surprises file rules :first (example/set-of file :one attrs)))
        fills [{:fill-image {:id (uuid/next) :width 8 :height 8 :mtype "image/png"} :fill-opacity 1}]
        red [{:fill-color "#ff0000" :fill-opacity 1}]]
    (is (= [] (of ["images"] {:fills fills :r1 8 :shadow []})))
    (testing "without the rule it is a surprise" (is (= [(said :one "fills")] (of [] {:fills fills}))))
    (testing "moved or resized" (is (= [(said :one "place and size")] (of ["images"] {:fills fills :width 99}))))
    (testing "that may also move with +box" (is (= [] (of ["images+box"] {:width 99}))))
    (testing "a layer that no longer shows a picture" (is (= [(said :one "fills")] (of ["images"] {:fills red}))))
    (testing "hidden" (is (= [(said :one "hidden")] (of ["images"] {:hidden true}))))))

(deftest another-layer-that-was-pushed-is-never-hidden
  (let [file (example/file)]
    (is (= [(said :one "place and size")] (surprises file ["images" "layer:second"] :first (example/set-of file :one {:y 40}))))
    (is (= [(said :two "place and size")] (surprises file ["images"] :second (example/set-of file :two {:y 40}))))))

(deftest a-board-or-a-layer-with-all-that-is-inside
  (let [file (example/file)
        board (:name (example/layer (:data file) file :first))
        one (:name (example/layer (:data file) file :one))
        of (fn [rules attrs] (surprises file rules :first (example/set-of file :one attrs)))
        gone (fn [rules] (surprises file rules :first {:type :del-obj :id (example/id :one) :page-id (example/page-id file)}))]
    (testing "inside anything may change"
      (is (= [] (of [(str "board:" board)] {:width 5 :opacity 0.2})))
      (is (= [] (gone [(str "layer:" (example/id :first))]))))
    (testing "the layer itself may be painted in another way, not moved"
      (is (= [] (of [(str "layer:" one)] {:opacity 0.5})))
      (is (= [(said :one "place and size")] (of [(str "layer:" one)] {:x 50})))
      (is (= [] (of [(str "layer:" board " > " one "+box")] {:x 50}))))
    (testing "one that goes is a surprise of its parent too, unless it may"
      (is (= #{(str (example/id :one)) (str (example/id :first))} (into #{} (map first) (gone [(str "layer:" one)]))))
      (is (= [] (gone [(str "layer:" one "+box")]))))))

(deftest a-component-and-its-copies
  (let [file (example/file)
        copy (example/layer (:data file) file :copy)
        called (:name (get (:components (:data file)) (:component-id copy)))
        of (fn [rules board label] (surprises file rules board (example/set-of file label {:opacity 0.5})))]
    (is (= [] (of [(str "component:" called)] :copy :copy)))
    (is (= [] (of [(str "component:" (:component-id copy))] :main :main)))
    (is (= 1 (count (of [(str "component:" called)] :first :one))))))

(deftest a-layer-by-its-id-covers-it-and-all-inside
  (let [file (example/file)
        of (fn [rules label attrs] (surprises file rules :first (example/set-of file label attrs)))]
    (is (= [] (of [(str "layer:" (example/id :first))] :one {:width 5 :opacity 0.5})))
    (is (= [] (of [(str "layer:" (example/id :one)) (str "layer:" (example/id :two))] :one {:opacity 0.5})) "a list of them")
    (is (= [(said :one "opacity")] (of [(str "layer:" (example/id :two))] :one {:opacity 0.5})) "out of the list")))

(deftest the-copies-of-what-changed-in-a-library
  (let [file (example/file)
        copy (example/layer (:data file) file :copy)
        rule (assoc (expected/rule "library") :components #{[(:component-file copy) (:component-id copy)]})
        {:keys [id was now]} (states file :copy (example/set-of file :copy {:opacity 0.5}))
        changes (changed/layers id was now)]
    (is (= [] (expected/surprises [rule] was now changes)))
    (is (= 1 (count (expected/surprises [(expected/rule "library")] was now changes))) "of a component that did not change")))

(deftest how-many-layers-each-rule-is-about
  (let [file (example/file)
        {:keys [id was]} (states file :first)
        one (str (example/id :one))
        [images none named] (expected/matched (mapv expected/rule ["images" "layer:no such name" (str "layer:" one)]) {id was} {id was})]
    (is (= [1 0 1] (mapv :layers [images none named])))
    (is (= [one] (keys (:found named))))
    (is (re-find #" > .* > " (get (:found named) one)) "said with the way to it")))
