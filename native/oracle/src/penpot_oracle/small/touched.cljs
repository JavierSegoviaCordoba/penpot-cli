;; What a copy says by itself stays.
(ns penpot-oracle.small.touched
  (:require
   [penpot-oracle.small.base :as b]
   [penpot-oracle.small.layers :as layers]
   [penpot-oracle.world :as w]))

(defn- text-main "Changes the words and the letters of the main." [w] (-> w (w/words :kit :title "Hello Jane Doe") (w/style :kit :title {:font-size "20" :fills (b/fill "#ff0000")})))

(def cases
  [["touched-fill" "the colour of a copy is its own, and the main changes that and more" #(-> (b/with-copies) (w/put :app [:one "Back"] {:fills (b/fill "#123456")}) (w/put :kit :back {:fills (b/fill "#654321") :opacity 0.5}))]
   ["touched-place" "a layer of the copy was moved, and the main moves and resizes it" #(-> (b/with-copies) (w/place :app [:one "Back"] 7 9) (w/size :kit :back 100 20) (w/place :kit :back 3 3))]
   ["touched-place-parent" "a layer of the copy was moved, and the board of the main has another size"
    #(-> (b/with-copies) (w/put :kit :back {:constraints-h :right :constraints-v :bottom}) (w/put :app [:one "Back"] {:constraints-h :leftright :constraints-v :scale}) (w/place :app [:one "Back"] 7 9) (w/size :kit :card 300 200))]
   ["touched-size-of-the-root" "the copy has another size" #(-> (b/with-copies) (w/size :app :one 320 140) (w/place :kit :back 3 3) (w/put :kit :card {:opacity 0.5}))]
   ["touched-children" "the main adds, takes away and reorders, and the copy has a layer hidden" #(-> (b/with-copies) (w/delete :app [:one "Title"]) (w/draw :kit :card 1 layers/more) (w/delete :kit :back) (w/put :kit :title {:opacity 0.5}))]
   ["touched-name-and-hidden" "the name of a copy does not change by itself" #(-> (b/with-copies) (w/put :app :one {:name "My card"}) (w/put :app [:one "Arrow"] {:hidden true}) (w/rename :kit :Card :card "Other") (w/put :kit :arrow {:hidden true :name "Sign"}))]
   ["text-words" "the words of the main" #(-> (b/with-copies) (w/words :kit :title "Hello Jane Doe"))]
   ["text-style" "the letters of the main" #(-> (b/with-copies) (w/style :kit :title {:font-size "20" :font-weight "700"}))]
   ["text-words-touched" "the copy has its words: it takes the letters of the main and not its words" #(-> (b/with-copies) (w/words :app [:one "Title"] "My own words") text-main)]
   ["text-style-touched" "the copy has its letters: it takes the words of the main" #(-> (b/with-copies) (w/style :app [:one "Title"] {:font-size "9"}) text-main)]
   ["text-both-touched" "the copy has its words and its letters" #(-> (b/with-copies) (w/words :app [:one "Title"] "My own words") (w/style :app [:one "Title"] {:font-size "9"}) text-main)]
   ["text-paragraphs-touched" "the copy has more paragraphs" #(-> (b/with-copies) (w/words :app [:one "Title"] "One\nTwo\nThree") text-main)]
   ["text-paragraphs-of-the-main" "the main has more paragraphs, and each copy touched another thing" #(-> (b/with-copies) (w/words :app [:one "Title"] "My own words") (w/style :app [:two "Title"] {:font-size "9"})
                                                                                                           (w/words :kit :title "One\nTwo") (w/style :kit :title {:line-height "1.5"}))]
   ["text-grows" "texts that grow, with words of their own: their size is theirs"
    #(-> (b/kit) (w/put :kit :title {:grow-type :auto-width}) (w/copy :app :kit :Card :one :x 50 :y 50) (w/copy :app :kit :Card :two :x 50 :y 500)
         (w/words :app [:one "Title"] "My own words") (w/put :app [:two "Title"] {:grow-type :auto-height}) (w/words :app [:two "Title"] "My own words")
         (w/size :kit :title 180 33) (w/place :kit :title 4 4))]
   ["text-position-data" "where the letters are painted, of a text with its own words and of one without"
    #(let [at (fn [x] [{:x x :y 10 :width 50 :height 12 :x1 0 :x2 50 :y1 0 :y2 12 :fills (b/fill "#000000") :text "Hello" :direction "ltr" :font-family "sourcesanspro" :font-size "14px" :font-weight "400" :font-style "normal" :text-decoration "none" :letter-spacing "0px" :text-transform "none"}])]
       (-> (b/kit) (w/put :kit :title {:position-data (at 1)}) (w/copy :app :kit :Card :one :x 50 :y 50) (w/copy :app :kit :Card :two :x 50 :y 500) (w/copy :app :kit :Card :three :x 50 :y 900)
           (w/words :app [:one "Title"] "My own words") (w/put :app [:one "Title"] {:position-data (at 60)}) (w/place :app [:two "Title"] 3 3) (w/place :kit :title 10 0) (w/put :kit :title {:position-data (at 22)})))]])
