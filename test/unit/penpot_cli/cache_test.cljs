(ns penpot-cli.cache-test
  (:require
   ["node:fs" :as fs]
   ["node:os" :as os]
   ["node:path" :as path]
   [app.common.transit :as t]
   [app.common.uuid :as uuid]
   [cljs.test :refer [async deftest is testing]]
   [penpot-cli.cache :as cache]
   [penpot-cli.files :as files]
   [penpot-cli.server :as server]
   [promesa.core :as p]))

(def ^:private id (uuid/uuid "3f1c0000-0000-8000-8000-000000000001"))
(def ^:private project (uuid/uuid "3f1c0000-0000-8000-8000-000000000002"))
(defn- text-of [id] (some-> (cache/look id) :text (apply [])))
(defn- in-a-folder "Runs `f` with an empty cache of `most` bytes, and leaves everything as it was." [most f]
  (let [dir (fs/mkdtempSync (path/join (os/tmpdir) "penpot-cli-cache-")) before [cache/folder cache/most-bytes server/file-text server/rpc server/build]
        put (fn [[a b c d e]] (set! cache/folder a) (set! cache/most-bytes b) (set! server/file-text c) (set! server/rpc d) (set! server/build e))]
    (set! cache/folder dir) (set! cache/most-bytes most)
    (->> (p/do (f dir))
         (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
         (p/fnly (fn [_ _] (put before) (fs/rmSync dir #js {:recursive true :force true}))))))
(defn- there "The files of the folder." [dir] (vec (sort (fs/readdirSync dir))))

(deftest what-is-kept-is-word-by-word-or-is-not-used
  (async done
    (->> (in-a-folder 1e6
           (fn [dir]
             (let [file (path/join dir (str id ".file")) text (str "[\"~:name\",\"Diseño ✓\"]" (.repeat "a" 5000))]
               (is (nil? (cache/look id)))
               (cache/keep! id {:revn 1} text)
               (is (= [{:revn 1} text] [(:about (cache/look id)) (text-of id)]))
               (is (= [(str id ".file")] (there dir)) "nothing is left beside")
               (testing "a half one, or one with another byte, is thrown away"
                 (doseq [spoil [(fn [b] (.subarray b 0 (- (.-length b) 6))) (fn [b] (let [i (- (.-length b) 8)] (aset b i (bit-xor 255 (aget b i))) b)) (fn [_] (.from js/Buffer "no"))]]
                   (cache/keep! id {:revn 1} text)
                   (fs/writeFileSync file (spoil (fs/readFileSync file)))
                   (is (nil? (text-of id)))
                   (is (= [] (there dir)))))
               (testing "an old one too"
                 (cache/keep! id {:revn 1} text)
                 (let [now js/Date.now]
                   (set! js/Date.now (fn [] (+ (now) cache/most-old 1000)))
                   (try (is (nil? (cache/look id))) (finally (set! js/Date.now now))))))))
         (p/fmap (fn [_] (done))))))

(deftest only-the-last-ones-that-fit-stay
  (async done
    (->> (in-a-folder 5000
           (fn [dir]
             (let [noise (fn [] (apply str (repeatedly 300 random-uuid))) ids (mapv #(uuid/uuid (str "3f1c0000-0000-8000-8000-00000000010" %)) (range 3))]
               (set! cache/most-bytes 16000)
               (fs/writeFileSync (path/join dir "x.file.1.cut") "half")
               (fs/utimesSync (path/join dir "x.file.1.cut") (js/Date. 0) (js/Date. 0))
               (doseq [[i id] (map-indexed vector ids)]
                 (cache/keep! id {} (noise))
                 (when (< i 2) (fs/utimesSync (path/join dir (str id ".file")) (js/Date.) (js/Date. (- (js/Date.now) (* 1000 (- 10 i)))))))
               (is (= (mapv #(str % ".file") (rest ids)) (there dir)) "the one used longest ago goes, and what a program left half written"))))
         (p/fmap (fn [_] (done))))))

(deftest a-file-is-downloaded-only-when-it-is-another-one
  (async done
    (->> (in-a-folder 1e6
           (fn [_]
             (let [now   (atom {:id id :project-id project :name "App" :revn 1 :vern 0 :is-shared false :modified-at (js/Date. 1000)}) build (atom "a") got (atom 0) listed? (atom true)
                   other (fn [f] (f) (p/let [{:keys [file]} (files/download id) n @got _ (files/download id)] [(:revn file) (:name file) n @got]))]
               (set! server/build (fn [] (p/resolved @build)))
               (set! server/rpc (fn [cmd _] (if (= "get-project-files" cmd) (p/resolved (if @listed? [(dissoc @now :project-id)] [])) (p/rejected (js/Error. cmd)))))
               (set! server/file-text (fn [_] (swap! got inc) (p/resolved {:text (t/encode-str (assoc @now :data {:pages []})) :file (assoc @now :data {:pages []})})))
               (p/let [first'  (other (fn []))
                       saved   (other #(swap! now assoc :revn 2))
                       named   (other #(swap! now assoc :name "Shop"))
                       newer   (other #(reset! build "b"))
                       gone    (other #(reset! listed? false))]
                 (is (= [1 "App" 1 1] first') "the second time it is not downloaded")
                 (is (= [2 "App" 2 2] saved))
                 (is (= [2 "Shop" 3 3] named))
                 (is (= [2 "Shop" 4 4] newer) "another Penpot")
                 (is (= [2 "Shop" 5 6] gone) "one that the server does not list for this account is always asked for")
                 (testing "a server that does not say which one it is: nothing is taken from the disk"
                   (reset! listed? true) (reset! build nil)
                   (p/let [r (other (fn []))] (is (= [7 8] (drop 2 r)))))))))
         (p/fmap (fn [_] (done))))))
