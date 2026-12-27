;; Seven changes, the third one fails and three need it: nothing is written or, if it is asked for, only what does not need it.
(ns penpot-cli.seven-test
  (:require
   [cljs.test :refer [async deftest is testing]]
   [penpot-cli.fake-job :as fake :refer [id layer]]
   [promesa.core :as p]))

(def ^:private a (id 1))
(def ^:private b (id 2))
(def ^:private c (id 3))
(def ^:private files [{:id a :name "A"} {:id b :name "B"} {:id c :name "C"}])
(defn- change [piece file & ops] {:piece piece :file file :do "ops" :ops (vec ops)})
(defn- set' [n & [more]] (merge {:op "set" :id (layer n) :opacity 1} more))
(def ^:private seven
  [(change "first" a (set' 11))
   (change "second" b (set' 11))
   (change "third" a (set' 12) {:op "board" :to (id 12) :as "$row"})
   (change "uses its name" a {:op "text" :to "$row" :as "$text"})
   (change "same layer" a (set' 12))
   (change "needs the one before" b {:op "set" :id "$text" :opacity 1})
   (change "alone" c (set' 11))])
(defn- third? [named _] (= "third" named))
(defn- check [done f files pieces opts] (->> (fake/run files pieces opts) (p/fmap f) (p/merr (fn [e] (is (nil? e)) (p/resolved nil))) (p/fnly (fn [_ _] (done)))))

(deftest one-that-fails-writes-nothing-and-the-ones-that-need-it-are-not-tried
  (async done
    (check done
           (fn [{:keys [error data states why saved tried records]}]
             (is (= "1 of 7 pieces cannot be done: third; 3 were not tried because of that: uses its name, same layer, needs the one before" error))
             (is (= "NOTHING WRITTEN" (:state data)))
             (is (nil? saved) "nothing goes to the server")
             (is (= ["good" "good" "bad" "waits" "waits" "waits" "good"] (map second states)))
             (is (= #{"first" "second" "third" "alone"} (set tried)))
             (is (= ["not tried: it needs \"third\"" "not tried: it needs \"uses its name\""] (map why ["same layer" "needs the one before"])))
             (is (= ["NOTHING WRITTEN"] (map :state records))))
           files seven {:fails? third?})))

(deftest all-seven-are-saved-when-none-fails
  (async done
    (check done
           (fn [{:keys [answer states saved]}]
             (is (= "SAVED" (:state answer)))
             (is (nil? (:left-out answer)))
             (is (= #{"good"} (set (map second states))))
             (is (= {"A" ["first" "third" "uses its name" "same layer"] "B" ["second" "needs the one before"] "C" ["alone"]} saved) "in their order"))
           files seven {:fails? (constantly false) :independent true})))

(deftest independent-saves-what-does-not-need-the-one-that-fails
  (async done
    (check done
           (fn [{:keys [answer states why saved]}]
             (is (= "SAVED" (:state answer)))
             (is (= {"A" ["first"] "B" ["second"] "C" ["alone"]} saved))
             (is (= "1 of 7 pieces cannot be done: third; 3 were left out because of that: uses its name, same layer, needs the one before" (:left-out answer)))
             (is (= ["good" "good" "bad" "waits" "waits" "waits" "good"] (map second states)))
             (is (= "not tried: it needs \"third\"" (why "same layer"))))
           files seven {:fails? third? :independent true})))

(deftest what-cannot-be-proved-needs-the-one-that-fails
  (async done
    (let [pieces (fn [& [op]] [(change "bad" a (or op (set' 11))) (change "other board" a (set' 12)) (change "same board" a {:op "set" :id (id 11) :opacity 1})])
          left   (fn [opts files pieces] (p/fmap (fn [r] [(:saved r) (into {} (filter val) (:why r))]) (fake/run files pieces (merge {:independent true :fails? (fn [n _] (= "bad" n))} opts))))
          text   "not written: it goes after \"bad\" in the same file, and nothing proves that it does not need it"]
      (->> (p/let [[saved why] (left {} files (pieces))
                   _ (is (= {"A" ["other board"]} saved) "two boards that nobody else uses are independent")
                   _ (is (= text (why "same board")))
                   [saved why] (left {} files (pieces {:op "token" :set "Colors" :name "red" :value "#f00"}))
                   _ (is (nil? saved) "what changes the whole file may be needed by any other")
                   _ (is (= text (why "other board")))
                   [saved] (left {} files (pieces {:op "text" :to (id 11)}))
                   _ (is (= {"A" ["other board"]} saved) "a new layer inside one board")
                   [saved why] (left {} [{:id a :name "A" :mains [12]}] (pieces))]
             (is (nil? saved) "the main of a component changes its copies")
             (is (= text (why "other board"))))
           (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
           (p/fnly (fn [_ _] (done)))))))

(deftest a-group-and-a-library-go-whole
  (async done
    (let [files [{:id a :name "Library"} {:id b :name "Screens" :libraries [a]} {:id c :name "Other"}]
          screen (change "screen" b (set' 11))]
      (check done
             (fn [_]
               (testing "a library whose piece fails leaves out the pieces of the files that use it"
                 (p/let [{:keys [saved why]} (fake/run files [(change "button" a (set' 11)) screen (change "other" c (set' 11))] {:independent true :fails? (fn [n _] (= "button" n))})]
                   (is (= {"Other" ["other"]} saved))
                   (is (= "not tried: it needs \"button\"" (why "screen")))
                   (testing "and so does one whose change its files cannot take"
                     (p/let [{:keys [saved why states]} (fake/run files [(change "button" a (set' 11)) screen (change "other" c (set' 11))] {:independent true :fails? (fn [n _] (= "update" n))})]
                       (is (= {"Other" ["other"]} saved))
                       (is (= "not written: \"Screens: update\" cannot be done" (why "button")))
                       (is (some #{["Screens: update" "bad"]} states))
                       (testing "a group is saved whole or not at all"
                         (p/let [{:keys [saved why]} (fake/run files [{:piece "both" :pieces [(change "one" b (set' 11)) (change "two" c (set' 11))]} (change "other" a (set' 11))]
                                                               {:independent true :fails? (fn [n _] (= "two" n))})]
                           (is (= {"Library" ["other"] "Screens" ["update"]} saved))
                           (is (= "not written: it is in the same group as \"both/two\"" (why "both/one"))))))))))
             files [] {:fails? (constantly false)}))))

(deftest nothing-is-written-if-all-need-the-one-that-fails
  (async done
    (check done
           (fn [{:keys [error data saved]}]
             (is (= "NOTHING WRITTEN" (:state data)))
             (is (= "1 of 2 pieces cannot be done: third; 1 was left out because of that: uses its name" error))
             (is (nil? saved)))
           files (subvec seven 2 4) {:fails? third? :independent true})))
