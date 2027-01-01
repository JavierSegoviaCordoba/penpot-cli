# What a case of the oracle is

A case is one call of Penpot's own library sync, with what went in and what came out. Another engine is right when, for the same input, its answer is the
same by the rules of [Comparing](#comparing). Source: Penpot 2.20.0.

## The function that is recorded

`app.common.logic.libraries/generate-sync-file-changes`, as the event `app.main.data.workspace.libraries/sync-file` calls it:

```clojure
(cll/generate-sync-file-changes (pcb/empty-changes) undo-group asset-type file-id asset-id library-id libraries current-file-id)
```

| Argument | In a case |
|---|---|
| `file-id`, `current-file-id` | both `task.json` `file`: the file that takes the update is the one that is open |
| `library-id` | `task.json` `library`. It may be the file itself: a file also syncs the copies of its own components |
| `asset-type` | `task.json` `assetType`: `null` (all three, in the order components, colors, typographies), `"components"`, `"colors"` or `"typographies"` |
| `asset-id` | `task.json` `assetId`: `null`, or the only asset to look at. `null` is what an update of a library gives |
| `libraries` | a map id -> file of **every** file in the case, the one that is updated included. A copy can have a main in any of them, not only in `library` |
| `undo-group` | not recorded: it is a new id that does not go in the changes |

An update of several libraries is several calls, and the layout runs between them, so each call is a case of its own. Nothing of the libraries as they were
before is read: the sync compares the copy with the main of now. There is no `before/`.

## On disk

```text
<case>/task.json         what is asked
<case>/file.transit      the file before, whole
<case>/libs/<id>.transit every other file that is open with it, whole, as it is now. May be empty
<case>/expected.transit  {:redo-changes [...] :undo-changes [...]}
<case>/after.transit     the :data of the file with the redo changes applied
<case>/frames.transit    [[page-id frame-id] ...]: the boards that the layout is asked for afterwards
```

```json
{"format": 1, "file": "<id>", "library": "<id>", "assetType": null, "assetId": null, "now": 1577836800000, "about": "a layer is added to the main"}
```

An engine writes `expected.transit` (as `actual.transit`) and, if it applies them, `after.transit`. The comparer applies the changes by itself with Penpot's
code, so `after.transit` is there for the engine's own tests.

- A file has the shape the server gives: `{:id :name :features :data {:pages [ids] :pages-index {id page} :components {} :colors {} :typographies {} ...}}`.
  Unknown keys must be kept and never be an error.
- A component has `:objects` of its own only when it is `:deleted`. The main of a live one is in its page (`:main-instance-page`, `:main-instance-id`).

### Encoding

JSON transit, as `app.common.transit/encode-str` writes it, with its cache codes (`^0`...). Maps are `["^ ", k, v, ...]` or `~#cmap`. Tags:

| Tag | What |
|---|---|
| `~#shape`, `~#point`, `~#matrix`, `~#rect` | records, written as a map. A field that is nil may be written as nil or not be there: in a record it is the same |
| `~#penpot/fills` | the fills of a layer, as a list of maps. In memory it is a binary form: a colour is 8 bits a channel, and a number in it is a float32 |
| `~#penpot/path-data` | the lines of a path, bytes (base64, `~b`): 28 bytes a segment, little endian, int16 command, float32 at 4, 8, 12, 16, 20 and 24 |
| `~#penpot/objects-map/v2` | only in files of a server; the recorder turns it into a plain map |
| `~#penpot/tokens-lib`, `~#penpot/token-set`, `~#penpot/token-theme`, `~#penpot/tokens-status` | the tokens. The sync does not read them |
| `~#ordered-map`, `~#ordered-set`, `~#set`, `~#list`, `~#uri`, `~m` | as in transit. An ordered one is equal to the plain one with the same things |

Numbers are JavaScript numbers: every one is a double, written in its shortest form, and a whole one without `.0`.

## What is random, and how it is made the same

| What | In a case |
|---|---|
| ids of the layers that are added (`ctst/clone-shape`) | the n-th new id, in the order in which `:add-obj` changes appear in `:redo-changes`, is `ffffffff-ffff-8fff-8fff-` and n in 12 hexadecimal digits, from 1. An engine may use any id: the comparer pairs them |
| `:modified-at` of a component (`ctkl/set-component-modified`, on applying a change that touches a main) | `task.json` `now`, in ms |
| the id of the scratch file of `pcb/with-objects` and the undo group | never in the answer |

Two recordings of the same case are the same bytes.

## Order

- **Steps:** for components, colors and typographies, in this order: first `generate-sync-library`, which walks every component that is *not* deleted (they
  have no `:objects`, so it gives nothing unless an old file has them), and then `generate-sync-file` for each of the three: the pages in the order of the
  `:pages-index` map (not the one of `:pages`), and then the *deleted* components. The order of a map is said below.
- **Each of the six steps and each container starts from the file as it was before the whole sync**, not as the step before left it. Only inside one container
  are the changes seen by the next copy.
- **In a container** the layers that use the library go deepest first. The sort is stable, and layers of the same depth go in the order of the `objects`
  map. Here that is the order of a ClojureScript map: up to 8 entries, the order in the file; over 8, the order of its hash trie. The same for the
  components map. An engine does not need that order: see [Comparing](#comparing).
- **The attributes of one layer** go in the order of `keys` of `ctk/sync-attrs`, also a hash map. Not needed either.

## What the events add

`sync-file` sends the redo and the undo changes to `commit-changes` as they are. It adds nothing to them, and the touched groups are already part of applying
them: `app.common.types.container/set-shape-attr` marks a copy when an operation has no `:ignore-touched`. That happens **inside** the sync too, as the
changes are applied to a working copy after each layer. Colours are synced without `:ignore-touched`, so they can touch a copy.

After that commit come other things, in other commits, that are **not** in a case and stay in the existing program:

1. Texts that grow with their content are measured again, only in the page that is open.
2. Layout (flex, grid, sizes that follow the content) of the boards of `frames.transit`, in the wasm renderer.
3. The values of the tokens (`propagate-workspace-tokens`), and what `updating.cljs` and `following.cljs` put right.

`frames.transit` is what (2) is asked for: `app.common.files.changes/frames-changed` of every redo change, against the file **before** the sync, without
repeated ones.

A swap of a variant or of a component (`component-swap`, `variant-switch`) is another event, not part of this. What the sync does with them is: a swapped
piece (`swap-slot-<id>` in `:touched`) keeps its component and follows its place, and a copy whose main was swapped takes the new `:component-id`.
Of the tokens the sync copies only `:applied-tokens`.

## Comparing

The comparer says `equal` only if all of this is true. Anything else is a difference, with its component, layer and attribute.

1. **The result.** The file with the actual changes applied by Penpot's own code is the file with the expected ones applied, number by number.
2. **The changes of each layer.** For each container and layer, the list of changes of that layer is the same and in the same order, and for each parent the
   list of changes of its children (`:add-obj`, `:mov-objects`, `:del-obj`) too. Changes of different layers can go in another order, as they touch
   different things; where that is not true (a group is measured from its children) point 1 sees it.
3. **The operations of one change** are compared by attribute, as each one sets a different one. An operation that is not `:set` stays in its place.
4. **`:reg-objects`** are compared as the set of parents asked for in each container. How often and when is not: point 1 sees if it mattered.
5. **New ids** are paired by their place: the parent, the layer that they copy (`:shape-ref`) and which one of those it is.
6. **The undo** is compared as the file that comes back when it is applied after the redo, and reported apart: the program does not use it today.

In a record (a layer, a point, a matrix, a rectangle) nil and absent are the same, as it always has its fields. In a plain map they are **not**: Penpot
checks the files with closed maps and refuses some keys with nil. A list and a vector are the same.
What the sync leaves is compared even where Penpot itself would refuse the file: see `assets/colour-to-gradient`, a shadow with a gradient.
A set is not a list. Numbers must be exactly the same; a difference under 1e-6 is still a difference, of the kind `float`, so that it can be counted apart.
