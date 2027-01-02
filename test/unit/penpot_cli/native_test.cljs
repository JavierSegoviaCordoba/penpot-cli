;; Who does each task, and that what the program in Rust cannot do fails and is not given to a page.
(ns penpot-cli.native-test
  (:require
   [cljs.test :refer [async deftest is]]
   [penpot-cli.native :as native]
   [penpot-cli.native-fonts :as fonts]
   [penpot-cli.native-version :as version]
   [penpot-cli.pages :as pages]
   [promesa.core :as p]))

(def ^:private env (.-env js/process))
(def ^:private node (.-execPath js/process)) ; a program that cannot do anything with a job
(defn- asked-for
  "The answer with PENPOT_CLI_ENGINE being `program`, and a page process that only says how it was called."
  [program task & [f]]
  (let [run pages/run! wrong version/wrong before (.-PENPOT_CLI_ENGINE env)]
    (if program (set! (.-PENPOT_CLI_ENGINE env) program) (js-delete env "PENPOT_CLI_ENGINE"))
    (set! pages/run! (fn [task & _] (p/resolved {:rows [] :task (if (fn? task) (task) task)})))
    (when (= node program) (set! version/wrong (fn [_] (p/resolved nil))))
    (->> (native/run! (fn [] task) {:file "a" :size 1 :updates? (boolean (some #(= "update" (:do %)) (:steps task))) :there (fn [id] (merge {:id id :data {}} f))})
         (p/fnly (fn [_ _] (set! pages/run! run) (set! version/wrong wrong) (if before (set! (.-PENPOT_CLI_ENGINE env) before) (js-delete env "PENPOT_CLI_ENGINE")))))))

(def ^:private task {:file "a" :given {"a" "a.transit" "b" "b.transit"} :was {} :steps [{:do "update" :libraries ["b"]}]})

(deftest the-way-of-before-when-it-is-asked-for
  (async done (p/let [r (asked-for "page" task)] (is (= {:rows [] :task task} r) "nobody has to be told why") (done))))

(deftest rust-when-nothing-is-said
  (let [asked (.-PENPOT_CLI_ENGINE env) where (fn [said] (if said (set! (.-PENPOT_CLI_ENGINE env) said) (js-delete env "PENPOT_CLI_ENGINE")) (native/program))]
    (try
      (doseq [said [nil "" "rust"]] (is (re-find #"native.penpot-update(\.exe)?$" (where said))))
      (is (nil? (where "page")))
      (is (re-find #"other.program$" (where "other/program")))
      (finally (if asked (set! (.-PENPOT_CLI_ENGINE env) asked) (js-delete env "PENPOT_CLI_ENGINE"))))))

(deftest what-it-cannot-do-fails-and-no-page-does-it
  (async done
    (->> (p/let [missing (asked-for "not-there" task)
                 keeps   (asked-for node (assoc-in task [:steps 0 :keep] ["text"]))
                 library (asked-for node (assoc task :verify {}) {:is-shared true})
                 dies    (asked-for node task)]
           (doseq [[answer why lacks] [[missing #"not-there: it is not there" "build"] [keeps #"`keep`" "learn"] [library #"a library too" "learn"] [dies #"ended in the middle \(1\): " "learn"]]]
             (is (nil? (:task answer)) "no page was asked")
             (let [{:keys [failed engine]} (first (:rows answer))]
               (is (re-find why failed))
               (is (= {:name "rust" :lacks lacks} engine)))))
         (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
         (p/fmap (fn [_] (done))))))

(deftest what-takes-no-library-is-for-a-page
  (async done
    (let [edits (assoc task :steps [{:do "ops" :ops []}])]
      (p/let [r (asked-for "not-there" edits)] (is (= {:rows [] :task edits} r)) (done)))))

(deftest the-fonts-of-the-team
  (is (= [{:fontId "a" :fontFamily "Acme Sans" :fontWeight 400 :fontStyle "normal" :ttfFileId "b"}]
         (fonts/team [{:font-id "a" :font-family "Acme Sans" :font-weight 400 :font-style "normal" :ttf-file-id "b"} {:font-id "c" :font-weight 400}]))))

(deftest the-fonts-that-it-does-not-take
  (is (nil? (fonts/why-not ["/fonts/a.ttf" "/internal/gfonts/font/a/v1/b.ttf"])))
  (is (re-find #"not of Penpot, nor of Google, nor of the team" (fonts/why-not ["/fonts/a.ttf" {:font-id "custom-a"}]))))

