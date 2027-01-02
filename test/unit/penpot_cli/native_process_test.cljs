;; One process for all the files of a library, and what happens when it dies.
(ns penpot-cli.native-process-test
  (:require
   ["node:fs" :as fs]
   ["node:os" :as os]
   ["node:path" :as path]
   [cljs.test :refer [async deftest is]]
   [clojure.string :as str]
   [penpot-cli.native-process :as process]
   [promesa.core :as p]))

(def ^:private program "Answers each file with the number of its process. It dies with \"dies\", and the first time with \"dies once\"."
  "const fs = require('node:fs'), log = require('node:path').join(__dirname, 'log.txt');
   require('node:readline').createInterface({ input: process.stdin }).on('line', line => {
     const { file } = JSON.parse(line); fs.appendFileSync(log, file + '\\n');
     const times = fs.readFileSync(log, 'utf8').split('\\n').filter(x => x === file).length;
     if (file === 'dies' || (file === 'dies once' && times === 1)) { fs.writeSync(2, 'a fault'); process.exit(3); }
     setTimeout(() => console.log(JSON.stringify(['^ ', '~:file', file, '~:pid', process.pid])), 50);
   }).on('close', () => process.exit(0));")

;; Node takes the path of the job as its program, so the job is that program
(defn- with-program [run]
  (let [dir (fs/mkdtempSync (path/join (os/tmpdir) "penpot-cli-native-")) code (path/join dir "program.cjs") write process/write-json!]
    (fs/writeFileSync code program)
    (set! process/write-json! (fn [_ _] (let [job (str code "." (random-uuid) ".cjs")] (fs/copyFileSync code job) job)))
    (->> (p/do (run (fn [job file] (process/ask! (.-execPath js/process) {:library job} {:file file} file))))
         (p/merr (fn [e] (is (nil? e)) (p/resolved nil)))
         (p/fnly (fn [_ _] (set! process/write-json! write) (fs/rmSync dir #js {:recursive true :force true}))))))

(deftest the-files-of-a-library-share-a-process
  (async done
    (->> (with-program (fn [ask] (p/let [[a b c] (p/all [(ask "one" "a") (ask "one" "b") (ask "another" "c")])]
                                     (is (= ["a" "b" "c"] (map :file [a b c])))
                                     (is (= (:pid a) (:pid b)))
                                     (is (not= (:pid a) (:pid c))))))
         (p/fmap (fn [_] (done))))))

(deftest the-same-file-asked-for-twice-at-once-has-two-answers
  (async done
    (->> (with-program (fn [ask] (p/let [l (p/all [(ask "five" "same") (ask "five" "same") (ask "five" "same")])] (is (= ["same" "same" "same"] (map :file l))))))
         (p/fmap (fn [_] (done))))))

(deftest what-a-dead-process-had-is-asked-once-more
  (async done
    (->> (with-program (fn [ask] (p/let [[a b] (p/all [(ask "three" "dies once") (ask "three" "beside")])] (is (= ["dies once" "beside"] (map :file [a b]))))))
         (p/fmap (fn [_] (done))))))

(deftest a-process-that-dies-says-why
  (async done
    (->> (with-program (fn [ask] (p/let [{:keys [why]} (ask "two" "dies")] (is (str/starts-with? why "it ended in the middle (3): a fault")))))
         (p/fmap (fn [_] (done))))))
