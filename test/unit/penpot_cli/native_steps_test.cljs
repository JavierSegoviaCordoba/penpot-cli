;; A file that takes a library and is edited too: each part is done by its own, and it is one answer.
(ns penpot-cli.native-steps-test
  (:require
   [cljs.test :refer [async deftest is]]
   [penpot-cli.example :as example :refer [file layer set-of]]
   [penpot-cli.native-steps :as steps]
   [promesa.core :as p]))

(def ^:private update' {:do "update" :libraries ["library"] :after []})
(defn- ops [after] {:do "ops" :ops [] :after after})

(deftest each-update-goes-alone
  (is (= [[0 ["u"]] [1 ["a" "b"]] [3 ["u"]]] (map (fn [[from l]] [from (mapv #(if (steps/update? %) "u" (:n %)) l)]) (steps/parts [update' {:n "a"} {:n "b"} update']))))
  (is (= [[0 [update']]] (steps/parts [update']))))

(defn- run "The answer, and what each part was given." [steps answers]
  (let [f (file) tasks (atom []) id (str (:id f)) left (atom (answers f))]
    (p/let [answer (steps/run! {:file id :given {id "first"} :was {} :names {} :verify {:declared {}} :steps steps} f
                               (fn [task now] (swap! tasks conj (assoc task :now now)) (let [r (first @left)] (swap! left rest) (p/resolved r))))]
      {:f f :id id :answer answer :tasks @tasks})))

(deftest the-second-part-has-what-the-first-one-did
  (async done
    (->> (p/let [{:keys [f id answer tasks]} (run [update' (ops [0]) (ops [0 1])]
                                                  (fn [f] [{:rows [{:step 0 :redo [(set-of f :one {:name "New"})]}] :seconds 1} {:rows [{:step 0 :redo []} {:step 1 :skipped 0}] :names {"$x" "y"} :faults [] :seconds 2}]))
                 [one two] tasks]
           (is (= [0 1 2] (map :step (:rows answer))))
           (is (= 1 (:skipped (last (:rows answer)))) "the numbers are the ones of the whole task")
           (is (= [[] [0]] (map :after (:steps two))))
           (is (= "New" (:name (layer (:data (:now two)) f :one))))
           (is (nil? (:verify one)) "the faults are looked for at the end")
           (is (some? (:verify two)))
           (is (not= "first" (get-in two [:given id])))
           (is (= "first" (get-in two [:was id])) "what was wrong before is what was wrong before all")
           (is (= [3 {"$x" "y"} []] ((juxt :seconds :names :faults) answer))))
         (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
         (p/fmap (fn [_] (done))))))

(deftest after-a-part-that-fails-nothing-is-tried
  (async done
    (->> (p/let [{:keys [answer tasks]} (run [update' (ops [0]) (ops [0])] (fn [_] [{:rows [{:step 0 :failed "it does not know how"}]}]))]
           (is (= 1 (count tasks)))
           (is (= [nil 0 0] (map :skipped (:rows answer)))))
         (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
         (p/fmap (fn [_] (done))))))
