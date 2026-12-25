;; An invented file, made with the helpers of Penpot's own tests.
(ns penpot-cli.example
  (:require
   [app.common.files.changes :as ch]
   [app.common.test-helpers.compositions :as tho]
   [app.common.test-helpers.files :as thf]
   [app.common.test-helpers.ids-map :as thi]))

(defn file "Three boards with a rectangle inside, a text on the page, and a component with a copy." []
  (thi/reset-idmap!)
  (-> (thf/sample-file :file)
      (tho/add-frame-with-child :first :one)
      (tho/add-frame-with-child :second :two)
      (tho/add-frame-with-child :third :three)
      (tho/add-text :words "Hello Jane Doe")
      (tho/add-simple-component-with-copy :component :main :main-child :copy)))

(def id thi/id)
(defn page-id [file] (thf/current-page-id file))
(defn layer [data file label] (get-in data [:pages-index (page-id file) :objects (id label)]))
(defn set-of "A change of some attributes of a layer." [file label attrs]
  {:type :mod-obj :id (id label) :page-id (page-id file) :operations (mapv (fn [[k v]] {:type :set :attr k :val v}) attrs)})
(defn after [file & changes] (ch/process-changes (:data file) (vec changes) false))
