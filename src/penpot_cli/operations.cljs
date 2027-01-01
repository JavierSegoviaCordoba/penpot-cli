;; The operations of `do` and the scripts, one after another, and what each one changed on purpose.
(ns penpot-cli.operations
  (:require
   ["./ops.js" :as ops]
   [app.common.files.helpers :as cfh]
   [app.main.data.workspace.shapes :as dwsh]
   [app.main.data.workspace.tokens.propagation :as dwtp]
   [app.main.store :as st]
   [app.plugins.tokens :as tokens]
   [promesa.core :as p]
   [penpot-cli.asked :as asked]
   [penpot-cli.context :refer [ctx]]
   [penpot-cli.copies :refer [token!]]
   [penpot-cli.kept :as kept]
   [penpot-cli.laying-out :refer [keep-own-places!]]
   [penpot-cli.opened :refer [no beat! done names drain! data-now goto! file-id the-api whole-key id-of page-with layer the-page]]
   [penpot-cli.page :as page]
   [penpot-cli.page-server :as server]
   [penpot-cli.waiting :as waiting]))

(defn- give-back! "The tokens of the sizes that Penpot took off for a change in the last decimals (kept.cljs)." [op named before n]
  (let [ids     (into #{} (comp (filter #(= (file-id) (:file-id %))) (mapcat :redo) (filter #(= :mod-obj (:type %))) (map :id)) (subvec (:commits @done) n))
        find-in (fn [data] (let [pages (map :objects (vals (:pages-index data)))] (fn [id] (some #(get % id) pages))))
        back    (kept/slipped op named ids (find-in before) (find-in (data-now)))]
    (p/loop [l (seq (group-by page-with (keys back)))]
      (when-let [[page-id ids] (first l)]
        (p/do (goto! page-id)
              (st/emit! (dwsh/update-shapes ids (fn [s] (update s :applied-tokens merge (get back (:id s)))) {:ignore-touched true}))
              (page/settle!)
              (drain!)
              (p/recur (next l)))))))

(def AsyncFunction (.-constructor (js/eval "(async function(){})")))
(def operations (delay (ops/using @the-api ctx)))

(defn- run-op!
  "One operation, and what it changed on purpose."
  [acc e]
  (p/let [f      (unchecked-get @operations (or (:op e) "")) _ (when-not f (no "unknown operation " (pr-str (:op e))))
          before (data-now) n (count (:commits @done))
          _      (f (clj->js e :keyword-fn whole-key))
          _      (page/settle!)
          _      (when (#{"token" "token-set" "theme" "rename-tokens"} (:op e)) (st/emit! (dwtp/propagate-workspace-tokens)) (page/settle!))
          _      (drain!)
          named  (into #{} (keep #(try (id-of %) (catch :default _ nil))) (concat [(:id e) (:as e)] (:ids e)))
          _      (give-back! (:op e) named before n)
          redo   (into [] (comp (filter #(= (file-id) (:file-id %))) (mapcat :redo)) (subvec (:commits @done) n))
          s      {:names @names :ids (into #{} (keep #(try (id-of %) (catch :default _ nil))) (cons (:id e) (:ids e)))}]
    (-> acc (update :asked #(merge-with into % (asked/asked-of before (data-now) e redo s))) (update :declared #(merge-with into % (asked/declared-of s before redo))))))

(defn- place-of "The objects of the page of a layer, or nil without it." [id] (some (fn [{:keys [objects]}] (when (contains? objects id) objects)) (vals (:pages-index (data-now)))))
(defn- tokens-of "nil if the layer is not there." [id] (when-let [objects (place-of id)] (or (:applied-tokens (get objects id)) {})))

(defn- still-asked [asked {:keys [tokens] :as e}]
  (let [named   (into #{} (keep #(try (id-of %) (catch :default _ nil))) (concat [(:id e) (:as e)] (:ids e)))
        inside? (fn [id] (boolean (some named (when-let [objects (place-of id)] (cfh/get-parent-ids objects id)))))
        given   (into {} (for [[n attrs] tokens a (tokens/expand-token-attrs (if (coll? attrs) attrs [attrs]))] [a (whole-key n)]))]
    (kept/after asked e {:named named :inside? inside? :tokens-of tokens-of :given given})))

(defn- keep-tokens! "Puts back the ones that Penpot took off without being asked, and it is an error if they do not stay." [asked]
  (p/loop [l (seq (kept/lost asked tokens-of))]
    (if l
      (let [[[id attr] token] (first l)] (p/do (goto! (page-with id)) (token! id token [(name attr)]) (page/settle!) (p/recur (next l))))
      (when-let [[[id attr] token] (first (kept/lost asked tokens-of))]
        (no "the token " token " does not stay in the " (name attr) " of " (:name (layer id)) ": another operation takes it off")))))

(defn run-ops! [ops]
  (p/loop [acc {:asked {} :declared {} :before (data-now)} i 1 l (seq ops) wanted {}]
    ;; the copies of the file have followed their components while these changed
    (if-not l (p/do (keep-tokens! wanted) (keep-own-places! (:before acc) (:asked acc)) (page/settle!) (drain!) (dissoc acc :before))
            (p/let [_ (beat! (str "operation " i " of " (count ops) " (" (:op (first l)) ")"))
                    acc (p/catch (p/do (run-op! acc (first l))) (fn [e] (throw (ex-info (str "operation " i " (" (:op (first l)) "): " (or (ex-message e) e)) {} e))))] (p/recur acc (inc i) (next l) (still-asked wanted (first l)))))))

(defn run-script! "A script as the ones of the plugins: `penpot`, `storage`, `wait(ms)`, `layer(id)`, `open(page)`." [{:keys [code]}]
  (p/let [before (data-now) n (count (:commits @done)) a @the-api
          clock  (waiting/clock {:sign page/last-sign :asked #(deref server/asked) :sending #(deref server/sending)})
          open   (fn [p] (goto! (the-page (if (string? p) p (.-id ^js p)))))
          penpot (js/Proxy. a #js {:get (fn [o k] (case k "openPage" open ("waitForLayoutUpdate" "waitForSave") page/settle! (js/Reflect.get o k))) :set (fn [o k v] (js/Reflect.set o k v))})
          f      (AsyncFunction. "penpot" "storage" "wait" "layer" "open" code)
          wait   (fn [ms] (waiting/during clock (p/do (p/delay (or ms 0)) (page/settle!))))
          r      (waiting/in-time clock (p/do (f penpot #js {} wait (.-shape ctx) (fn [p] (waiting/during clock (p/do (open p)))))))
          _      (page/settle!) _ (drain!)
          redo   (into [] (comp (filter #(= (file-id) (:file-id %))) (mapcat :redo)) (subvec (:commits @done) n)) s {:names {} :ids (into #{} (keep :id) redo)}]
    {:asked (asked/asked-of before (data-now) {:op "script"} redo s) :declared (asked/declared-of s before redo) :returned (when (some? r) (js->clj (js/JSON.parse (or (js/JSON.stringify r) "null"))))}))
