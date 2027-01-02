;; When the program in Rust cannot do a file, a page process does it, and why is said.
(ns penpot-cli.native-test
  (:require
   [cljs.test :refer [async deftest is]]
   [penpot-cli.native :as native]
   [penpot-cli.native-fonts :as fonts]
   [penpot-cli.pages :as pages]
   [promesa.core :as p]))

(def ^:private env (.-env js/process))
(defn- asked-for
  "The answer with PENPOT_CLI_ENGINE being `program`, and a page process that only says how it was called."
  [program task & [f]]
  (let [run pages/run! before (.-PENPOT_CLI_ENGINE env)]
    (if program (set! (.-PENPOT_CLI_ENGINE env) program) (js-delete env "PENPOT_CLI_ENGINE"))
    (set! pages/run! (fn [task & _] (p/resolved {:rows [] :task (if (fn? task) (task) task)})))
    (->> (native/run! (fn [] task) {:file "a" :size 1 :there (fn [id] (merge {:id id :data {}} f))})
         (p/fnly (fn [_ _] (set! pages/run! run) (if before (set! (.-PENPOT_CLI_ENGINE env) before) (js-delete env "PENPOT_CLI_ENGINE")))))))

(def ^:private node (.-execPath js/process)) ; a program that cannot do anything with a job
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

(deftest what-it-cannot-do-the-page-does
  (async done
    (p/let [missing (asked-for "not-there" task)
            keeps   (asked-for node (assoc-in task [:steps 0 :keep] ["text"]))
            library (asked-for node (assoc task :verify {}) {:is-shared true})
            dies    (asked-for node task)]
      (is (every? #(= [] (:rows %)) [missing keeps library dies]))
      (is (:missing (:engine missing)))
      (is (re-find #"is not in .*not-there.*npm run build:native" (:why (:engine missing))))
      (is (every? #(= "page" (:name (:engine %))) [missing keeps library dies]))
      (is (re-find #"`keep`" (:why (:engine keeps))))
      (is (re-find #"a library too" (:why (:engine library))))
      (is (re-find #"ended in the middle \(1\): " (:why (:engine dies))))
      (done))))

(deftest the-fonts-of-the-team
  (is (= [{:fontId "a" :fontFamily "Acme Sans" :fontWeight 400 :fontStyle "normal" :ttfFileId "b"}]
         (fonts/team [{:font-id "a" :font-family "Acme Sans" :font-weight 400 :font-style "normal" :ttf-file-id "b"} {:font-id "c" :font-weight 400}]))))

(deftest the-fonts-that-it-does-not-take
  (is (nil? (fonts/why-not ["/fonts/a.ttf" "/internal/gfonts/font/a/v1/b.ttf"])))
  (is (re-find #"not of Penpot, nor of Google, nor of the team" (fonts/why-not ["/fonts/a.ttf" {:font-id "custom-a"}]))))

