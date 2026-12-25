;; Files themselves: what the page asks the server for, nothing is worked out here.
(ns penpot-cli.manage
  (:require
   ["node:fs" :as fs]
   [app.common.uuid :as uuid]
   [cuerdas.core :as str]
   [penpot-cli.files :as files]
   [penpot-cli.server :as server]
   [promesa.core :as p]))

(defn listing "The files with that name: the name alone, \"Project/File\", \"Team/Project/File\" or its id; or the ones with those words. Without anything, all of them." [{:keys [name words]}]
  (p/let [l (files/all-files)]
    {:files (into [] (comp (filter (fn [f] (or (nil? words) (str/includes? (str/lower (str (:team f) "/" (:project f) "/" (:name f))) (str/lower words)))))
                           (filter (fn [f] (or (nil? name) (some #(= name %) [(str (:id f)) (:name f) (str (:project f) "/" (:name f)) (str (:team f) "/" (:project f) "/" (:name f))]))))
                           (map (fn [f] {:id (str (:id f)) :name (:name f) :project (:project f) :project-id (str (:project-id f)) :team (:team f) :library (boolean (:is-shared f))})))
                  l)}))

(defn- export-file [id out libraries]
  (p/let [uri   (server/long-rpc "export-binfile" {:file-id id :include-libraries (boolean libraries) :embed-assets false})
          bytes (server/asset (.-pathname (js/URL. (str uri) (server/url))) "the exported file")]
    (fs/writeFileSync out (js/Buffer.from bytes))
    {:state "SAVED" :out out :bytes (.-byteLength bytes)}))

(defn- new-project "In the person's own team, or in another one with \"Team/Project\"." [teams name]
  (let [[team project] (if (str/includes? name "/") (.split name #"/(.*)") [nil name])
        t (if team (first (filter #(= team (:name %)) teams)) (first (filter :is-default teams)))]
    (when-not t (throw (ex-info (str "refused: there is no team \"" team "\"") {})))
    (p/fmap :id (server/rpc "create-project" {:team-id (:id t) :name project}))))

(defn- project-named [name new]
  (p/let [teams (server/rpc "get-teams" {})
          rows  (p/all (mapv (fn [t] (p/fmap (fn [l] (map #(assoc % :team (:name t)) l)) (server/rpc "get-projects" {:team-id (:id t)}))) teams))
          l     (filter (fn [p] (and (not (:deleted-at p)) (some #(= name %) [(str (:id p)) (:name p) (str (:team p) "/" (:name p))]))) (into [] cat rows))]
    (case (count l) 1 (:id (first l)) 0 (if new (new-project teams name) (throw (ex-info (str "refused: there is no project \"" name "\"; with --new-project it is made too") {})))
          (throw (ex-info (str "refused: " (count l) " projects are called \"" name "\"; say the team: " (apply str (interpose ", " (map #(str (:team %) "/" (:name %)) l)))) {})))))

(defn on-server [{:keys [do file library project name out libraries on new]}]
  (let [id (some-> file uuid/uuid) lib (some-> library uuid/uuid) ok (fn [m] (merge {:state "SAVED" :file name} m))]
    (case do
      "new-file" (p/let [id (project-named project new) f (server/rpc "create-file" {:project-id id :name name})] (ok {:id (str (:id f))}))
      "rename-file" (p/do (server/rpc "rename-file" {:id id :name name}) (ok {}))
      "publish" (p/do (server/rpc "set-file-shared" {:id id :is-shared (boolean on)}) (ok {}))
      "link" (p/do (server/rpc "link-file-to-library" {:file-id id :library-id lib}) (ok {}))
      "unlink" (p/do (files/check-free! {:id id :name (or name file)}) (server/rpc "unlink-file-from-library" {:file-id id :library-id lib}) (ok {}))
      "version" (p/let [v (server/rpc "create-file-snapshot" {:file-id id :label name})] (ok {:id (str (:id v))}))
      "export" (export-file id out libraries))))
