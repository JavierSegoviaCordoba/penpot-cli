;; A case on the disk: see FORMAT.md.
(ns penpot-oracle.disk
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [app.common.files.changes]
   [app.common.transit :as t]
   [app.common.types.objects-map]
   [app.common.types.tokens-lib]
   [app.common.types.tokens-status]
   [app.common.uuid :as uuid]))

(def format-number 1)

(defn- write! [folder name data] (fs/writeFileSync (path/join folder name) (t/encode-str data)))
(defn read-transit [file] (t/decode-str (fs/readFileSync file "utf8")))
(defn there? [folder name] (fs/existsSync (path/join folder name)))

(defn plain "A file with its layers in plain maps, as the program has it when it syncs." [file]
  (let [objects (fn [c] (cond-> c (:objects c) (update :objects #(into {} %))))]
    (update file :data (fn [d] (cond-> (update d :pages-index update-vals objects)
                                 (:components d) (update :components update-vals objects))))))

(defn write-input!
  "`task`: {:file :library :asset-type :asset-id :now :about}; `files`: {id file}, the one that takes the update included."
  [folder {:keys [file library asset-type asset-id now about]} files]
  (fs/rmSync folder #js {:recursive true :force true})
  (fs/mkdirSync (path/join folder "libs") #js {:recursive true})
  (fs/writeFileSync (path/join folder "task.json")
                    (str (js/JSON.stringify #js {:format format-number :file (str file) :library (str library) :assetType (some-> asset-type name)
                                                 :assetId (some-> asset-id str) :now now :about about} nil 2) "\n"))
  (write! folder "file.transit" (get files file))
  (doseq [[id f] files :when (not= id file)] (write! (path/join folder "libs") (str id ".transit") f)))

(defn write-answer! [folder {:keys [redo undo after frames]}]
  (write! folder "expected.transit" {:redo-changes redo :undo-changes undo})
  (write! folder "after.transit" after)
  (write! folder "frames.transit" frames))

(defn read-task [folder]
  (let [{:keys [format file library assetType assetId now about]} (js->clj (js/JSON.parse (fs/readFileSync (path/join folder "task.json") "utf8")) :keywordize-keys true)]
    (when (not= format format-number) (throw (ex-info (str folder ": a case of another format: " format) {})))
    {:file (uuid/uuid file) :library (uuid/uuid library) :asset-type (some-> assetType keyword) :asset-id (some-> assetId uuid/uuid) :now now :about about}))

(defn read-files "{id file}" [folder]
  (let [file (plain (read-transit (path/join folder "file.transit"))) libs (path/join folder "libs")]
    (into {(:id file) file} (map (fn [name] (let [f (plain (read-transit (path/join libs name)))] [(:id f) f]))) (fs/readdirSync libs))))

(defn cases "Every folder inside of `folder`, itself included, that is a case." [folder]
  (if (there? folder "task.json")
    [folder]
    (into [] (comp (filter #(.isDirectory ^js %)) (mapcat #(cases (path/join folder (.-name ^js %)))))
          (sort-by #(.-name ^js %) (fs/readdirSync folder #js {:withFileTypes true})))))
