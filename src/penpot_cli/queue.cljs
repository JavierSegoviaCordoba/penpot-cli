;; The one queue for what takes much memory: each job is a process of its own. As many at once as fit in the free memory of this computer and in its cores,
;; and the rest wait. A job starts when nothing else runs, however big it is, so there is always one and a big one goes alone. One that ends for lack of memory
;; beside others is run again with half of them and at last alone (`until-it-fits`): nobody has to do anything.
(ns penpot-cli.queue
  (:require
   ["node:child_process" :as cp]
   ["node:os" :as os]
   [promesa.core :as p]))

(def cores "PENPOT_CLI_PAGES, or half of the ones of this computer." (let [n (js/parseInt (or (.. js/process -env -PENPOT_CLI_PAGES) ""))] (if (pos? n) n (max 1 (quot (.-length (os/cpus)) 2)))))
(def spare "What is left for the other programs, in bytes." (min 3e9 (* 0.08 (os/totalmem))))

;; {:waiting [{:id :need :most :run :end}] :running {id {:need bytes :most jobs at the same time, with it :used bytes that its process has now :beside the most that ran at the same time, with it}}}
(defonce state (atom {:waiting [] :running {}}))
(defn used "What all the jobs of now have." [] (reduce + (keep :used (vals (:running @state)))))
(defn has! "What a job has now, in bytes." [id bytes] (swap! state (fn [s] (cond-> s (get-in s [:running id]) (assoc-in [:running id :used] bytes)))))

(defn next-one
  "The job to start now, or nil: nothing starts while what is free is not more than `spare`. `free` was measured when the running ones had `used`, {id bytes}: what is
  left of their need is theirs already."
  [waiting running {:keys [free used cores spare]}]
  (cond (empty? running) (first waiting)
        (>= (count running) (reduce min cores (keep :most (vals running)))) nil
        :else (let [theirs (reduce + (map (fn [[id {:keys [need]}]] (max 0 (- need (get used id 0)))) running))]
                (first (filter #(and (<= (+ (:need %) theirs spare) free) (< (count running) (or (:most %) cores))) waiting)))))

(defn- promised
  "Windows also ends a program when the memory that it has promised to all of them is over, long before the real one is."
  []
  (p/create (fn [ok _]
              (if (not= "win32" (.-platform js/process)) (ok js/Infinity)
                  (cp/execFile "powershell" #js ["-NoProfile" "-Command" "(Get-CimInstance Win32_OperatingSystem).FreeVirtualMemory"] #js {:windowsHide true :timeout 8000}
                               (fn [e out] (let [kb (js/parseFloat out)] (ok (if (or e (js/isNaN kb)) js/Infinity (* 1024 kb))))))))))
(defn memory "The smaller of what is free and what is not promised, and what the jobs had then." []
  (let [used (into {} (map (fn [[id r]] [id (:used r 0)])) (:running @state))] (p/fmap (fn [n] {:free (min n (os/freemem) (js/process.availableMemory)) :used used}) (promised))))

(declare start!)
(defn- begin! [{:keys [id need most run end]}]
  (swap! state (fn [s] (let [s (-> s (update :waiting (fn [l] (filterv #(not= id (:id %)) l))) (assoc-in [:running id] {:need need :most most :used 0}))]
                         (update s :running update-vals #(update % :beside (fnil max 1) (count (:running s)))))))
  (->> (p/do (run #(has! id %)))
       (p/fnly (fn [value e]
                 (let [beside (get-in @state [:running id :beside])]
                   (swap! state update :running dissoc id)
                   (if e (p/reject! end e) (p/resolve! end {:value value :beside beside}))
                   (start!))))))

(defonce ^:private looking (atom nil)) ; :now, or :again when something changed meanwhile
(defonce ^:private later (atom nil))
(defn- start! "Starts all that fits. What does not is looked at again when a job ends, and every few seconds, as the memory of the other programs changes too." []
  (if @looking (reset! looking :again)
      (do (reset! looking :now)
          (->> (p/loop []
                 (let [{:keys [waiting running]} @state]
                   (when (seq waiting)
                     (p/let [now (if (or (empty? running) (>= (count running) cores)) {} (memory))
                             job (next-one (:waiting @state) (:running @state) (assoc now :cores cores :spare spare))]
                       (when job (begin! job) (p/recur))))))
               (p/fnly (fn [_ _]
                         (let [again? (= :again @looking)]
                           (reset! looking nil)
                           (cond again? (start!)
                                 (and (seq (:waiting @state)) (nil? @later)) (reset! later (js/setTimeout (fn [] (reset! later nil) (start!)) 3000))))))))))

(defn add!
  "`run` takes a function to say how much memory its process has, and gives a promise. Resolves to {:value what it gave :beside how many ran at the same time, at
  most, with it}. `need`: bytes; `most`: it does not run with more than those at the same time, counting it."
  [need run & [{:keys [most]}]]
  (let [end (p/deferred)] (swap! state update :waiting conj {:id (random-uuid) :need need :most most :run run :end end}) (start!) end))

(defn- gb [n] (str (.toFixed (/ n 1073741824) 1) " GB"))
(defn until-it-fits
  "The same as `add!` for a job that can be repeated, whose value has :memory? when it ended because there was no memory for it, and :took, the bytes that it had. It is
  run again with half of the others beside it, and at last alone. When it has no memory even so, its value has :failed, with how much it needs and how much there is."
  [need run & [{:keys [name again?] :or {again? true}}]]
  (p/loop [need need most nil]
    (p/let [{:keys [value beside]} (add! need run {:most most})]
      (cond (not (:memory? value)) value
            (not again?) (update value :failed str ". It is not run again by itself, as a part of it may be done")
            (> beside 1) (p/recur (max (* 1.5 need) (* 1.5 (:took value 0))) (quot beside 2))
            :else (p/let [{:keys [free]} (memory)]
                    (assoc value :failed (str "there is no memory for " (or name "it") " even alone: it needs more than " (gb (max (:took value 0) 1e8)) ", and " (gb free) " are free of the "
                                              (gb (os/totalmem)) " of this computer. Close other programs and run it again")))))))
