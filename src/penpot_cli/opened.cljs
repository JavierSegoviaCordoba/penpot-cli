;; The file that is open in this process: its data as it is now, the changes that came out, the names that the operations give, and the things of it by id.
(ns penpot-cli.opened
  (:require
   [app.common.uuid :as uuid]
   [app.main.store :as st]
   [app.plugins.api :as api]
   [app.plugins.flags :as flags]
   [cuerdas.core :as str]
   [promesa.core :as p]
   [penpot-cli.page :as page]))

(def env (.. js/process -env))
(def t0 (js/performance.now))
(defn secs [a] (/ (js/Math.round (- (js/performance.now) a)) 1000))
(defn say [& xs] (when (.-DEBUG env) (.error js/console (str (.toFixed (/ (- (js/performance.now) t0) 1000) 1) " s " (apply str (interpose " " xs))))))
(defn mem [] (js/Math.round (/ (.-rss (.memoryUsage js/process)) 1e6)))
(defn no [& why] (throw (ex-info (apply str why) {})))
(defn beat! "Says that this process is there, in what, and how much memory it has." [step] (when (and (.-send js/process) (.-connected js/process)) (.send js/process #js {:beat true :step step :memory (.rss (.-memoryUsage js/process))})))
(defonce done (atom {:commits [] :right {}})) ; :right, page -> how many changes there were when it was opened and the page of Penpot had nothing to mend there
(defonce names (atom {}))
(defn take! [r] (swap! done update :commits into (:commits r)) r)
(defn drain! [] (take! (page/drain!)))
(defn data-now [] (get-in (page/state) [:file :data]))
(defn goto! [page-id]
  (when (not= page-id (:page-id (page/state)))
    (p/let [{:keys [commits] :as r} (page/go! page-id)]
      (take! r)
      (swap! done update :right assoc page-id (when (empty? commits) (count (:commits @done))))
      r)))
(defn opened-right?
  "Whether nothing was mended in a page when it was opened, and since then only other pages changed: to open it again would do the same work to say the same."
  [page-id]
  (let [{:keys [commits right]} @done] (when-let [n (get right page-id)] (every? (fn [{:keys [pages]}] (and (seq pages) (not (contains? pages page-id)))) (subvec commits n)))))
(defn back-to! "Forgets the changes that came after the first `n`." [n] (swap! done (fn [d] (-> d (update :commits subvec 0 n) (assoc :right {})))))
(defn file-id [] (get-in (page/state) [:file :id]))
(def me "00000000-0000-0000-0000-000000000000")
(def the-api (delay (api/create-context me)))

(defn set-flags! "Any call that is not right is an error, and the children go in the order that is seen." []
  (st/emit! (flags/initialize me 2)) (unchecked-set (unchecked-get @the-api "flags") "naturalChildOrdering" true))

(defn whole-key [k] (if (keyword? k) (subs (str k) 1) (str k)))

(defn id-of [v]
  (cond (uuid? v) v (nil? v) (no "an id is missing") (not (string? v)) (no "not an id: " (pr-str v))
        (str/starts-with? v "$") (uuid/uuid (or (get @names v) (no "nothing is called " v " yet")))
        (re-matches uuid/regex v) (uuid/uuid v) :else (no "not an id: " v)))

(defn page-with [id] (or (some (fn [[p {:keys [objects]}]] (when (contains? objects id) p)) (:pages-index (data-now))) (no "no layer " id)))
(defn layer [id] (get-in (data-now) [:pages-index (page-with id) :objects id]))

(defn the-page [v]
  (cond (str/starts-with? (str v) "$") (id-of v)
        :else (let [l (keep (fn [[id p]] (when (or (= v (:name p)) (= v (str id))) id)) (:pages-index (data-now)))] (case (count l) 1 (first l) 0 (no "no page " v) (no (count l) " pages are called " v ": use the id")))))

(defn all-files "Every file that is open, with this one as it is now." [] (:files (page/state)))

;; The update of the page brings the value of a gap and forgets its token, and never looks at the tokens of a layer that was swapped or whose size was
;; touched: the old token puts the old value again right after. A piece that was swapped also loses that it fills its place, and gets the fixed width that
;; its component has on its own. With `follow` the tokens of every copy and its plain styles are the ones that its component gives; what
;; the rules of the design call content stays (see verify.cljs).
(defonce the-task (atom nil))

(defn words-of [content] (str/join "\n" (map #(apply str (map :text (:children %))) (filter #(= "paragraph" (:type %)) (tree-seq :children :children content)))))
(defn base-name "Without what comes after an @, that is for other programs." [s] (str/trim (first (str/split (str (:name s)) #" ?@"))))
