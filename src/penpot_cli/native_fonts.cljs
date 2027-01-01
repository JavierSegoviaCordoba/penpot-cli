;; The files of the fonts that the program in Rust measures the texts with. It asks nothing to a server, so they are left in a folder before it starts, each one
;; once while this program lives, with its address as its name.
(ns penpot-cli.native-fonts
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [penpot-cli.disk :as disk]
   [penpot-cli.engine :as engine]
   [penpot-cli.server :as server]
   [promesa.core :as p]))

(def ^:private folder (delay (disk/folder "fonts")))
(defonce ^:private there (atom {})) ; address -> a promise of its file

(defn- bring! [address]
  (let [file (path/join @folder (.replaceAll address "/" "_"))]
    (->> (server/asset address (str "the font " address))
         (p/fmap (fn [bytes] (fs/writeFileSync file (js/Buffer.from bytes)) file))
         ;; the next one asks for it again
         (p/merr (fn [e] (swap! there dissoc address) (p/rejected e))))))

(defn why-not "Why these fonts are not for the program in Rust, or nil." [addresses]
  (when (some (complement string?) addresses) "a text has a font that is neither of Penpot nor of Google"))

(defn folder-for
  "The folder with the fonts of the texts of `files`, once all of them are there: {:folder} or {:why}."
  [files]
  (let [all (into #{} (mapcat (fn [f] (engine/font-addresses [] (mapcat #(vals (:objects %)) (vals (:pages-index (:data f))))))) files)]
    (if-let [why (why-not all)] (p/resolved {:why why})
            (->> (p/all (mapv (fn [address] (or (get @there address) (let [file (bring! address)] (swap! there assoc address file) file))) all))
                 (p/fmap (fn [_] {:folder @folder}))))))
