;; The files of the fonts that the program in Rust measures the texts with. It asks nothing to a server, so they are left in a folder before it starts, each one
;; once while this program lives, with its address as its name.
(ns penpot-cli.native-fonts
  (:require
   ["node:fs" :as fs]
   ["node:path" :as path]
   [app.common.fonts :as cfnt]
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
  (when (some (complement string?) addresses) "a text has a font that is not of Penpot, nor of Google, nor of the team"))

(defn- there! "A promise of the file of an address, that is brought only once." [address]
  (or (get @there address) (let [file (bring! address)] (swap! there assoc address file) file)))

(defn bring-missing!
  "A token can give a text a font that it did not have. The program says its address when it lacks it: then it is brought and this is true, or nil if it was there or there is none."
  [why]
  (let [said (second (re-find #"there is no file for the font (\S+)" (str why)))
        address (cond (nil? said) nil
                      (re-find #"^https?:" said) (cfnt/gstatic->proxy-url said "/internal/gfonts/font")
                      (re-find #"\." said) (str "/fonts/" said) ; the one that Penpot brings
                      :else (str "/assets/by-id/" said))]
    (when (and address (not (contains? @there address))) (->> (there! address) (p/fmap (fn [_] true)) (p/merr (fn [_] (p/resolved nil)))))))

(defn team "The fonts of the team as the program takes them, from what `get-font-variants` of the server says." [variants]
  (into [] (comp (filter :ttf-file-id) (map (fn [{:keys [font-id font-family font-weight font-style ttf-file-id]}]
                                              {:fontId (str font-id) :fontFamily font-family :fontWeight font-weight :fontStyle (name (or font-style "normal")) :ttfFileId (str ttf-file-id)})))
        variants))

(defn folder-for
  "The folder with the fonts of the texts of `files`, once all of them are there: {:folder} or {:why}. `variants`: the fonts of the team, as the server says them."
  [files variants]
  (let [all (into #{} (mapcat (fn [f] (engine/font-addresses variants (mapcat #(vals (:objects %)) (vals (:pages-index (:data f))))))) files)]
    (if-let [why (why-not all)] (p/resolved {:why why})
            (->> (p/all (mapv there! all))
                 (p/fmap (fn [_] {:folder @folder}))))))
