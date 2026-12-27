(ns penpot-cli.queue-test
  (:require
   [cljs.test :refer [async deftest is testing]]
   [penpot-cli.queue :as queue]
   [promesa.core :as p]))

(defn- job [id need] {:id id :need need})
(defn- next-id [waiting running free] (:id (queue/next-one waiting running {:free free :used (into {} (map (juxt key (comp :used val))) running) :cores 3 :spare 10})))

(deftest as-many-as-fit-start
  (testing "alone, however big it is" (is (= "big" (next-id [(job "big" 1000)] {} 50))))
  (testing "beside others, with room left for the other programs"
    (is (= "a" (next-id [(job "a" 40)] {"r" {:need 30 :used 30}} 50)))
    (is (nil? (next-id [(job "a" 41)] {"r" {:need 30 :used 30}} 50))))
  (testing "what a running one has not taken yet is not free"
    (is (nil? (next-id [(job "a" 40)] {"r" {:need 30 :used 10}} 60)))
    (is (= "a" (next-id [(job "a" 40)] {"r" {:need 30 :used 10}} 70))))
  (testing "a small one does not wait for a big one"
    (is (= "small" (next-id [(job "big" 1000) (job "small" 5)] {"r" {:need 1 :used 1}} 100))))
  (testing "under pressure nothing starts beside others"
    (is (nil? (next-id [(job "a" 0)] {"r" {:need 30 :used 30}} 9))))
  (testing "one that died beside others waits until there are fewer, and lets no more in"
    (is (= "b" (next-id [(assoc (job "a" 1) :most 1) (job "b" 1)] {"r" {:need 1 :used 1}} 1000)))
    (is (nil? (next-id [(job "b" 1)] {"a" {:need 1 :used 1 :most 1}} 1000)))
    (is (= "b" (next-id [(job "b" 1)] {"a" {:need 1 :used 1 :most 2}} 1000))))
  (testing "not more than the cores" (is (nil? (next-id [(job "a" 1)] {"r" {} "s" {} "t" {}} 1000)))))

(defn- with-budget "Runs `f` with a computer of `free` bytes and eight cores, and leaves the queue as it was." [free f done]
  (let [before [queue/memory queue/spare queue/cores] put (fn [[memory spare cores]] (set! queue/memory memory) (set! queue/spare spare) (set! queue/cores cores))]
    (put [(fn [] (p/resolved {:free free :used {}})) 0 8])
    (->> (p/do (f))
         (p/fmap (fn [_] (is (= {:waiting [] :running {}} @queue/state) "nothing is left in the queue")))
         (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
         (p/fnly (fn [_ _] (put before) (done))))))

(deftest they-run-at-the-same-time-inside-the-memory-and-one-that-fails-is-alone-in-it
  (async done
    (let [now (atom 0) sums (atom []) order (atom [])
          work (fn [id need ms & [fails?]]
                 (->> (queue/add! need (fn [_] (swap! order conj id) (swap! sums conj (swap! now + need))
                                         (p/do (p/delay ms) (swap! now - need) (when fails? (throw (ex-info "it failed" {}))) id)))
                      (p/fmap :value)
                      (p/merr (fn [e] (p/resolved (ex-message e))))))]
      (with-budget 100
        (fn [] (p/let [r (p/all [(work "a" 40 90) (work "b" 40 30 true) (work "c" 40 30) (work "big" 500 10) (work "d" 20 30)])]
                 (is (= ["a" "it failed" "c" "big" "d"] (vec r)) "one that fails does not take the others with it")
                 (is (= ["a" "b" "d" "c" "big"] @order) "what fits goes before what does not, and the one that is too big goes alone")
                 (is (= [40 80 100 100 500] @sums) "never more than the memory that there is")))
        done))))

;; A computer with 100 bytes: a process that takes more than what is left dies, as the real ones do.
(deftest one-that-dies-for-lack-of-memory-is-run-again-by-itself
  (async done
    (let [now (atom 0) tries (atom {})
          work (fn [id says takes ms & [opts]]
                 (queue/until-it-fits says (fn [_] (swap! tries update id (fnil conj []) (count (:running @queue/state)))
                                             (if (> (+ @now takes) 100) {:failed "no memory" :memory? true :took (- 100 @now)}
                                                 (do (swap! now + takes) (p/do (p/delay ms) (swap! now - takes) {:id id}))))
                                      (assoc opts :name id)))]
      (with-budget 100
        (fn []
          (p/let [r (p/all [(work "a" 20 20 60) (work "b" 20 20 60) (work "c" 20 20 60) (work "liar" 20 60 30) (work "sends" 20 60 30 {:again? false}) (work "giant" 20 150 30)])]
            (is (= [{:id "a"} {:id "b"} {:id "c"} {:id "liar"}] (take 4 r)) "all of them end well, and nobody had to do anything")
            (is (= [1 1 1] (map (comp count @tries) ["a" "b" "c"])) "the ones beside it are not touched")
            (is (< 1 (count (@tries "liar"))))
            (is (> (first (@tries "liar")) (peek (@tries "liar"))) "with fewer beside it each time")
            (is (= 1 (count (@tries "sends"))) "what may have sent something is not repeated")
            (is (re-find #"^no memory\. It is not run again" (:failed (nth r 4))))
            (is (= 1 (peek (@tries "giant"))) "at last alone")
            (is (re-find #"^there is no memory for giant even alone: it needs more than [\d.]+ GB, and [\d.]+ GB are free of the [\d.]+ GB of this computer" (:failed (nth r 5))))))
        done))))
