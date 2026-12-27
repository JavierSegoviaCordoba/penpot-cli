;; The files that were downloaded, on the disk of the user from one run of the program to the next one: what the server said, word by word. Here is only the disk; whether
;; a file is still that one is asked to the server every time, before it is used (files.cljs). Nothing of the account is in it.
(ns penpot-cli.cache
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   ["node:zlib" :as zlib]
   [app.common.transit :as t]
   [penpot-cli.log :as log]))

(def ^:private env (.-env js/process))
(def folder "nil: nothing is kept." (not-empty (.-PENPOT_CLI_CACHE ^js env)))
(def most-bytes "PENPOT_CLI_CACHE_MB, or 1000; 0 keeps nothing." (let [n (js/parseFloat (or (.-PENPOT_CLI_CACHE_MB ^js env) ""))] (* 1e6 (if (js/isNaN n) 1000 n))))
(def most-old "In ms. Penpot also cleans a file by itself, without a new number for it: what was downloaded longer ago is downloaded again." 86400000)
(def ^:private form "Another one when what is written here changes." 1)

(defn on? [] (boolean (and folder (pos? most-bytes))))
(defn- place [id] (path/join folder (str id ".file")))
(defn- remove! [file] (try (fs/rmSync file #js {:force true}) (catch :default _ nil))) ; Windows does not delete what another process reads

(def ^:private checked #js {:params (js-obj (.. zlib -constants -ZSTD_c_checksumFlag) 1 (.. zlib -constants -ZSTD_c_compressionLevel) 1)})

(defn look
  "What there is of a file: {:about what `keep!` was given with it, :text a function that gives it, or nil if it is damaged}. nil if there is nothing, or if it is too old."
  [id]
  (when (on?)
    (let [file (place id)]
      (try
        (let [bytes (fs/readFileSync file) end (.indexOf bytes 10) {:keys [about at size] :as head} (t/decode-str (.toString (.subarray bytes 0 end) "utf8"))]
          (if (and (= form (:form head)) (<= 0 (- (js/Date.now) at) most-old))
            {:about about
             :text  (fn []
                      (try (let [text (.toString (zlib/zstdDecompressSync (.subarray bytes (inc end))) "utf8")]
                             (when (not= size (.-length text)) (throw (js/Error. "it is not whole")))
                             (fs/utimesSync file (js/Date.) (js/Date.)) ; the last one used is the last one that goes
                             text)
                           (catch :default e (log/log! "cache" (str id) (ex-message e)) (remove! file) nil)))}
            (do (remove! file) nil)))
        (catch :default e (when (not= "ENOENT" (.-code e)) (log/log! "cache" (str id) (ex-message e)) (remove! file)) nil)))))

(defn- files-there [] (for [name (fs/readdirSync folder) :let [file (path/join folder name) s (try (fs/statSync file) (catch :default _ nil))] :when s] {:file file :name name :bytes (.-size s) :used (.-mtimeMs s)}))
(defn clean! "Leaves only the last ones used that fit, and none of the ones that are too old or that a program was writing when it ended." []
  (let [now (js/Date.now)]
    (reduce (fn [total {:keys [file name bytes used]}]
              (let [cut? (not (.endsWith name ".file")) total' (if cut? total (+ total bytes))]
                (if (or (> total' most-bytes) (> (- now used) (if cut? 600000 most-old))) (do (remove! file) total) total')))
            0 (sort-by (comp - :used) (files-there)))))

(defn keep!
  "Keeps the text of a file. It is written beside and then takes its name, so that nobody reads a half one, also with several programs at the same time. A disk that
  is full, or a folder that cannot be written, is not an error: it is downloaded again the next time."
  [id about text]
  (when (on?)
    (let [new (str (place id) "." js/process.pid "." (random-uuid))]
      (try
        (fs/mkdirSync folder #js {:recursive true :mode 0700})
        (fs/writeFileSync new (.concat js/Buffer #js [(.from js/Buffer (str (t/encode-str {:form form :about about :at (js/Date.now) :size (.-length text)}) "\n")) (zlib/zstdCompressSync text checked)]) #js {:mode 0600})
        (fs/renameSync new (place id))
        (clean!)
        (catch :default e (log/log! "cache" (str id) (ex-message e)) (remove! new)))))
  nil)
(defn drop! [id] (when (on?) (remove! (place id))))
