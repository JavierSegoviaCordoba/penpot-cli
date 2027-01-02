;; The fonts of a folder are found from the plain JSON of its files, and are the same as from the whole file.
(ns penpot-cli.font-texts-test
  (:require
   [cljs.test :refer [deftest is]]
   [penpot-cli.design :as design]
   [penpot-cli.engine :as engine]
   [penpot-cli.font-texts :as texts]))

(def ^:private folder "The one of PENPOT_CLI_DESIGN, to look at a real one by hand, or the one of the tests." (or design/folder "test/fixtures/design"))

(defn- json-of "A file with one page and those layers." [layers]
  #js {:data #js {:pagesIndex #js {"p" #js {:objects (clj->js (into {} (map-indexed (fn [i l] [(str i) l])) layers))}}}})
(defn- text [& pieces] {:type "text" :content {:type "root" :children [{:type "paragraph" :children pieces}]}})
(defn- nodes [layers] (set (:children (:content (texts/of-json (json-of layers))))))

(deftest only-the-pieces-of-the-texts-are-read-and-each-one-once
  (is (= #{{:text "Hello" :font-id "gfont-inter" :font-weight "700" :font-style "italic"} {:text "John Doe"}}
         (nodes [(text {:text "Hello" :fontId "gfont-inter" :fontWeight "700" :fontStyle "italic" :fontSize "14"} {:text "John Doe"})
                 (text {:text "John Doe"}) {:type "rect" :name "Hello"} {:type "text"}]))))

(deftest what-is-not-said-has-the-font-of-penpot-and-other-alphabets-and-emojis-bring-theirs
  (let [addresses #(engine/font-addresses [] [(texts/of-json (json-of [(text {:text %})]))])]
    (is (= #{"/fonts/sourcesanspro-regular.ttf"} (addresses "John Doe")))
    (is (< 1 (count (addresses "Hello 😀"))))
    (is (< 1 (count (addresses "こんにちは"))))))

(deftest a-folder-gives-the-same-fonts-as-its-whole-files
  (doseq [{:keys [id file]} (design/listed folder)]
    (is (= (engine/font-addresses [] (mapcat #(vals (:objects %)) (vals (:pages-index (:data (design/read-file folder id))))))
           (engine/font-addresses [] [(texts/of-file (str folder "/" file))])))))
