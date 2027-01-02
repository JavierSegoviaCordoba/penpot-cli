;; The reasons of the program in Rust name things by their id: here each one also gets its name, for the person who reads it.
(ns penpot-cli.native-reason
  (:require
   [app.common.uuid :as uuid]
   [clojure.string :as str]))

(defn- name-in "What has that id in a file: itself, a page, a layer, a component, a colour or a typography." [id {:keys [data] :as file}]
  (if (= id (:id file)) (:name file)
      (or (get-in data [:pages-index id :name])
          (some (fn [k] (get-in data [k id :name])) [:components :colors :typographies])
          (some (fn [{:keys [name objects]}] (when-let [layer (get objects id)] (str name " > " (:name layer)))) (vals (:pages-index data))))))

(defn named "`why` with the name of each id that `files` know: \"Board > Label\" (id)." [why files]
  (str/replace (str why) #"\"?([0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})\"?"
               (fn [[whole id]] (if-let [found (some #(name-in (uuid/uuid id) %) files)] (str "\"" found "\" (" id ")") whole))))
