;; What a person writes for a board or a layer in `diff`, what is refused, and the components that changed in a library.
(ns penpot-cli.named-test
  (:require
   [app.common.uuid :as uuid]
   [cljs.test :refer [deftest is testing]]
   [penpot-cli.named :as named]
   [penpot-cli.since :as since]
   [penpot-cli.updates :as updates]))

(def ^:private board (uuid/next))
(def ^:private layer (uuid/next))
(def ^:private state {:page "Page 1" :objects {uuid/zero {:id uuid/zero :name "Root"} board {:id board :name "Home" :parent-id uuid/zero} layer {:id layer :name "Photo" :parent-id board}}})

(deftest an-id-a-name-or-the-end-of-the-way
  (is (= "Page 1 > Home > Photo" (named/way state layer)))
  (doseq [called [(str layer) "Photo" "Home > Photo" "Page 1 > Home > Photo"]] (is (named/called? state layer called) called))
  (doseq [called ["Phot" "Other > Photo" "Home"]] (is (not (named/called? state layer called)) called)))

(defn- answer [asked looks] (try (since/answered asked looks []) (catch :default e (ex-message e))))

(deftest a-name-that-several-have-is-said-and-never-guessed
  (let [look (fn [& found] {:boards 1 :changed [] :expect [{:layers (count found) :found (into {} found)}]})
        asked {:from "v" :expect ["layer:Photo"]}]
    (is (= 1 (:layers (first (:expect (answer asked [(look ["a" "Page > Home > Photo"])]))))))
    (is (re-find #"--expect layer:Photo can be 2 of them, say its id: Page > Cart > Photo \(b\); Page > Home > Photo \(a\)"
                 (answer asked [(look ["a" "Page > Home > Photo"]) (look ["b" "Page > Cart > Photo"])])) "in two files too")
    (is (= 0 (:layers (first (:expect (answer asked [(look)]))))) "a layer that is in none is only said")
    (testing "a board"
      (let [looks (fn [found] [{:boards 0 :changed [] :chosen {"Home" found}}])]
        (is (re-find #"--board Home: there is no board" (answer {:board ["Home"]} (looks {}))))
        (is (re-find #"--board Home can be 2" (answer {:board ["Home"]} (looks {"a" "P > Home" "b" "Q > Home"}))))
        (is (= 3 (:others (answer {:board ["Home"]} [{:boards 1 :others 3 :changed [] :chosen {"Home" {"a" "P > Home"}}}]))))))))

(deftest the-components-that-changed-since-a-moment
  (let [c (fn [name at & more] (merge {:name name :path "button" :modified-at (some-> at js/Date.)} (apply hash-map more)))
        library {:id "lib" :name "Library" :data {:components {"a" (c "new" "2027-01-02") "b" (c "old" "2026-01-01") "c" (c "gone" "2027-01-02" :deleted true) "d" (c "silent" nil)}}}
        found (updates/since [library {:name "Lost" :why "no answer"}] "2027-01-01T00:00:00.000Z")]
    (is (= [{:id "a" :file "lib" :library "Library" :name "button / new"}] (:components found)))
    (is (re-find #"\"Lost\" could not be read: no answer" (first (:unknown found))))
    (is (re-find #"1 components do not say when they changed" (second (:unknown found))))
    (is (= ["the file has no library"] (:unknown (updates/since [] "2027-01-01T00:00:00.000Z"))))))
